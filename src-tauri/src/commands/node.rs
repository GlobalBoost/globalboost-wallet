use crate::error::{AppError, AppResult};
use crate::settings::{Backend, Settings};
use crate::state::AppState;
use bsty_chain::Network;
use bsty_rpc::{Auth, RpcClient, RpcConfig};
use serde::Serialize;
use tauri::State;

#[derive(Debug, Serialize, Default)]
pub struct NodeStatus {
    pub connected: bool,
    pub backend: Option<Backend>,
    pub network: String,
    pub blocks: u64,
    pub headers: u64,
    /// 0.0 to 1.0
    pub progress: f64,
    pub syncing: bool,
    pub peers: u32,
    pub version: String,
    pub onion_peers: bool,
    pub pruned: bool,
    pub via_tor: bool,
    pub warnings: Vec<String>,
    pub error: Option<AppError>,
    pub wallet: Option<String>,
}

fn is_loopback_url(url: &str) -> bool {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h == "localhost" || h.starts_with("127.") || h == "[::1]" || h == "::1"))
        .unwrap_or(false)
}

/// Build the RPC client the settings describe. Remote nodes go through Tor when it is on;
/// a node on this computer is reached directly (Tor cannot reach localhost anyway).
pub fn build_client(state: &AppState, s: &Settings) -> AppResult<(RpcClient, bool)> {
    let params = s.node.network.params();
    let (url, auth) = match s.node.backend {
        Backend::LocalNode | Backend::BundledNode => {
            let datadir = if s.node.backend == Backend::BundledNode {
                state.paths.node_datadir.clone()
            } else {
                s.node_datadir(state.paths.home.clone())
                    .ok_or_else(|| AppError::new("no_datadir", "Choose the GlobalBoost data folder in Settings."))?
            };
            let auth = if !s.node.rpc_user.is_empty() && s.node.backend == Backend::LocalNode {
                Auth::UserPass { user: s.node.rpc_user.clone(), password: s.node.rpc_password.clone() }
            } else {
                Auth::Cookie { path: datadir.join(params.cookie_relative_path()) }
            };
            (format!("http://127.0.0.1:{}", params.rpc_port), auth)
        }
        Backend::RemoteNode => {
            if s.node.url.trim().is_empty() {
                return Err(AppError::new(
                    "no_url",
                    "Enter the address of your node, for example http://192.168.1.10:8225",
                ));
            }
            (
                s.node.url.trim().to_string(),
                Auth::UserPass { user: s.node.rpc_user.clone(), password: s.node.rpc_password.clone() },
            )
        }
    };
    let proxy = if is_loopback_url(&url) { None } else { state.proxy()? };
    let via_tor = proxy.is_some();
    let client = RpcClient::new(&RpcConfig { url, auth, proxy, timeout_secs: if via_tor { 90 } else { 30 } })?;
    Ok((client, via_tor))
}

#[tauri::command]
pub async fn connect_node(state: State<'_, AppState>) -> AppResult<NodeStatus> {
    let s = state.settings();
    let (client, _) = build_client(&state, &s)?;
    let info = client.get_blockchain_info().await?;
    let chain = Network::from_core_chain_name(&info.chain);
    if chain != Some(s.node.network) {
        return Err(AppError::new(
            "wrong_chain",
            format!(
                "The node is running {} but the wallet is set to {}. Change one of them in Settings.",
                info.chain, s.node.network
            ),
        ));
    }
    *state.rpc.write().unwrap() = Some(client.clone());
    *state.network.write().unwrap() = s.node.network;
    // Re-open the last wallet, if any.
    if !s.node.wallet.is_empty() {
        if let Err(e) = crate::commands::wallet::open_wallet_inner(&state, &s.node.wallet).await {
            tracing::warn!("could not reopen wallet {}: {}", s.node.wallet, e.message);
        }
    }
    node_status(state).await
}

#[tauri::command]
pub async fn node_status(state: State<'_, AppState>) -> Result<NodeStatus, AppError> {
    let s = state.settings();
    let mut st = NodeStatus {
        backend: Some(s.node.backend.clone()),
        network: s.node.network.to_string(),
        wallet: state.wallet_name(),
        ..Default::default()
    };
    let client = match state.node() {
        Ok(c) => c,
        Err(e) => {
            st.error = Some(e);
            return Ok(st);
        }
    };
    st.via_tor = s.tor.mode != bsty_tor::TorMode::Off && s.node.backend == Backend::RemoteNode;
    match client.get_blockchain_info().await {
        Ok(info) => {
            st.connected = true;
            st.blocks = info.blocks;
            st.headers = info.headers;
            st.progress = info.verificationprogress;
            st.syncing = info.initialblockdownload || info.headers > info.blocks + 1;
            st.pruned = info.pruned;
            if let Some(w) = info.warnings.as_str().filter(|w| !w.is_empty()) {
                st.warnings.push(w.to_string());
            }
        }
        Err(e) => {
            st.error = Some(e.into());
            return Ok(st);
        }
    }
    if let Ok(net) = client.get_network_info().await {
        st.peers = net.connections;
        st.version = net.subversion.trim_matches('/').to_string();
        st.onion_peers = net.onion_reachable();
        if !net.networkactive {
            st.warnings.push("Networking is turned off in the node.".into());
        }
    }
    Ok(st)
}

#[derive(Serialize)]
pub struct LocalNodeProbe {
    pub datadir: Option<String>,
    pub datadir_exists: bool,
    pub cookie_found: bool,
    pub conf_found: bool,
    pub rpc_port: u16,
}

/// Help the first-run wizard: is GlobalBoost Core installed and running here?
#[tauri::command]
pub fn detect_local_node(state: State<'_, AppState>) -> LocalNodeProbe {
    let s = state.settings();
    let p = s.node.network.params();
    let dir = s.node_datadir(state.paths.home.clone());
    LocalNodeProbe {
        datadir_exists: dir.as_ref().is_some_and(|d| d.exists()),
        cookie_found: dir.as_ref().is_some_and(|d| d.join(p.cookie_relative_path()).exists()),
        conf_found: dir.as_ref().is_some_and(|d| d.join("globalboost.conf").exists()),
        datadir: dir.map(|d| d.display().to_string()),
        rpc_port: p.rpc_port,
    }
}

/// Start the globalboostd bundled with the wallet (lightweight mode: prune optional,
/// RPC only on localhost, peers over Tor when Tor is on).
#[tauri::command]
pub async fn start_bundled_node(state: State<'_, AppState>) -> AppResult<()> {
    let s = state.settings();
    let bin = state.sidecar("globalboostd");
    if !bin.exists() {
        return Err(AppError::new(
            "no_node_binary",
            "This build does not include globalboostd. Install GlobalBoost Core and use 'Node on this computer'.",
        ));
    }
    let mut guard = state.bundled_node.lock().await;
    if let Some(child) = guard.as_mut() {
        if child.try_wait().ok().flatten().is_none() {
            return Ok(());
        }
    }
    std::fs::create_dir_all(&state.paths.node_datadir)?;
    let mut args = vec![
        format!("-datadir={}", state.paths.node_datadir.display()),
        "-server=1".into(),
        "-rpcbind=127.0.0.1".into(),
        "-rpcallowip=127.0.0.1".into(),
        "-disablewallet=0".into(),
        "-txindex=0".into(),
    ];
    match s.node.network {
        Network::Testnet => args.push("-testnet".into()),
        Network::Signet => args.push("-signet".into()),
        Network::Regtest => args.push("-regtest".into()),
        Network::Mainnet => {}
    }
    if s.node.prune_mib > 0 {
        args.push(format!("-prune={}", s.node.prune_mib.max(550)));
    }
    if let Some(proxy) = state.proxy()? {
        let hostport = proxy.trim_start_matches("socks5h://").to_string();
        args.push(format!("-proxy={hostport}"));
        args.push("-listen=0".into());
    }
    let mut cmd = tokio::process::Command::new(bin);
    cmd.args(&args).kill_on_drop(false).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    let child = cmd.spawn().map_err(|e| AppError::new("node_start", format!("Could not start globalboostd: {e}")))?;
    *guard = Some(child);
    Ok(())
}

/// Ask the bundled node to shut down cleanly (RPC `stop`), then wait for it.
#[tauri::command]
pub async fn stop_bundled_node(state: State<'_, AppState>) -> AppResult<()> {
    if let Ok(c) = state.node() {
        let _ = c.call::<serde_json::Value>("stop", serde_json::json!([])).await;
    }
    let mut guard = state.bundled_node.lock().await;
    if let Some(mut child) = guard.take() {
        let waited = tokio::time::timeout(std::time::Duration::from_secs(120), child.wait()).await;
        if waited.is_err() {
            let _ = child.start_kill();
        }
    }
    Ok(())
}
