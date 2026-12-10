use crate::error::{AppError, AppResult};
use crate::settings::{Backend, Settings};
use crate::state::AppState;
use bsty_chain::Network;
use bsty_node::{NodeConfig, NodeState};
use bsty_rpc::{Auth, RpcClient, RpcConfig};
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::time::Duration;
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
    /// The built-in node is starting up: what it is doing now (for example
    /// "Loading block index"). The wallet connects as soon as it is ready.
    pub starting: Option<String>,
}

fn is_loopback_url(url: &str) -> bool {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h == "localhost" || h.starts_with("127.") || h == "[::1]" || h == "::1"))
        .unwrap_or(false)
}

/// How the built-in node should run with the current settings.
pub fn bundled_config(state: &AppState, s: &Settings) -> AppResult<NodeConfig> {
    // With Tor on, the node waits for it: no connection ever goes around Tor.
    let proxy = state.proxy()?.map(|p| p.trim_start_matches("socks5h://").trim_start_matches("socks5://").to_string());
    Ok(NodeConfig {
        binary: state.sidecar("globalboostd"),
        datadir: state.paths.node_datadir.clone(),
        network: s.node.network,
        prune_mib: s.node.prune_mib,
        proxy,
        reindex: state.node_reindex_next.load(Ordering::SeqCst),
    })
}

/// Build the RPC client the settings describe. Remote nodes go through Tor when it is on;
/// a node on this computer is reached directly (Tor cannot reach localhost anyway).
pub fn build_client(state: &AppState, s: &Settings) -> AppResult<(RpcClient, bool)> {
    let params = s.node.network.params();
    let (url, auth) = match s.node.backend {
        Backend::BundledNode => (
            format!("http://127.0.0.1:{}", bsty_node::bundled_rpc_port(s.node.network)),
            Auth::Cookie { path: state.paths.node_datadir.join(params.cookie_relative_path()) },
        ),
        Backend::LocalNode => {
            let datadir = s
                .node_datadir(state.paths.home.clone())
                .ok_or_else(|| AppError::new("no_datadir", "Choose the GlobalBoost data folder in Settings."))?;
            let auth = if !s.node.rpc_user.is_empty() {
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

/// Make sure the built-in node runs. Some(message) while it is still starting.
async fn ensure_bundled(state: &AppState, s: &Settings) -> AppResult<Option<String>> {
    let cfg = match bundled_config(state, s) {
        Ok(c) => c,
        Err(e) if e.code == "tor_not_ready" => return Ok(Some("Waiting for Tor before starting the node".into())),
        Err(e) => return Err(e),
    };
    let reindex = cfg.reindex;
    state.node_manager.start(cfg).await?;
    if reindex {
        state.node_reindex_next.store(false, Ordering::SeqCst);
    }
    match state.node_manager.refresh().await {
        NodeState::Running => Ok(None),
        NodeState::Starting { message } => Ok(Some(message)),
        NodeState::Failed { message } => Err(AppError::new("node_failed", message)),
        NodeState::Stopped | NodeState::Stopping => Ok(Some("Starting the node".into())),
    }
}

#[tauri::command]
pub async fn connect_node(state: State<'_, AppState>) -> AppResult<NodeStatus> {
    let s = state.settings();
    if s.node.backend == Backend::BundledNode {
        if let Some(message) = ensure_bundled(&state, &s).await? {
            // Not ready yet: the UI keeps asking until it is.
            *state.rpc.write().unwrap() = None;
            return Ok(NodeStatus {
                backend: Some(Backend::BundledNode),
                network: s.node.network.to_string(),
                starting: Some(message),
                ..Default::default()
            });
        }
    }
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
    if !s.node.wallet.is_empty() && state.wallet_name().is_none() {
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
    if s.node.backend == Backend::BundledNode {
        match state.node_manager.refresh().await {
            NodeState::Starting { message } => {
                st.starting = Some(message);
                return Ok(st);
            }
            NodeState::Failed { message } => {
                st.error = Some(AppError::new("node_failed", message));
                return Ok(st);
            }
            NodeState::Stopped | NodeState::Stopping if state.rpc.read().unwrap().is_none() => {
                st.error = Some(AppError::new(
                    "node_stopped",
                    "The built-in node is not running. Start it on the Node screen.",
                ));
                return Ok(st);
            }
            _ => {}
        }
    }
    let client = match state.node() {
        Ok(c) => c,
        Err(e) => {
            st.error = Some(e);
            return Ok(st);
        }
    };
    st.via_tor = s.tor.mode != bsty_tor::TorMode::Off && s.node.backend != Backend::LocalNode;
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

/// Help the first-run choice: is GlobalBoost Core installed and running here?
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

/// Everything the Node screen shows about the built-in node.
#[derive(Serialize, Default)]
pub struct NodeDetails {
    /// globalboostd is included with this copy of the wallet.
    pub included: bool,
    /// The wallet is set to use the built-in node.
    pub in_use: bool,
    /// stopped, starting, running, stopping or failed
    pub state: String,
    /// Progress text while starting, or the reason it failed.
    pub message: Option<String>,
    pub network: String,
    pub datadir: String,
    pub rpc_port: u16,
    /// MiB of old blocks kept; 0 keeps every block.
    pub prune_mib: u32,
    /// Everything in the node's data folder.
    pub disk_bytes: u64,
    /// Block and undo files (what pruning limits).
    pub blocks_bytes: u64,
    pub pruned: bool,
    pub prune_height: Option<u64>,
    pub blocks: u64,
    pub headers: u64,
    pub progress: f64,
    pub syncing: bool,
    pub peers: u32,
    pub peers_out: u32,
    pub tor: bool,
    pub version: String,
    pub uptime_secs: u64,
    /// The node was already running when the wallet started and was taken over.
    pub adopted: bool,
    /// Last lines of the node's log.
    pub log_tail: Vec<String>,
}

#[tauri::command]
pub async fn node_details(state: State<'_, AppState>) -> AppResult<NodeDetails> {
    let s = state.settings();
    let node = &state.node_manager;
    let st = node.refresh().await;
    let cfg = node.config().or_else(|| bundled_config(&state, &s).ok());
    let mut d = NodeDetails {
        included: state.sidecar("globalboostd").is_file(),
        in_use: s.node.backend == Backend::BundledNode,
        network: s.node.network.to_string(),
        datadir: state.paths.node_datadir.display().to_string(),
        rpc_port: bsty_node::bundled_rpc_port(s.node.network),
        prune_mib: s.node.prune_mib,
        uptime_secs: node.uptime().map(|u| u.as_secs()).unwrap_or(0),
        adopted: node.adopted(),
        tor: cfg.as_ref().is_some_and(|c| c.proxy.is_some()),
        ..Default::default()
    };
    (d.state, d.message) = match &st {
        NodeState::Stopped => ("stopped".into(), None),
        NodeState::Starting { message } => ("starting".into(), Some(message.clone())),
        NodeState::Running => ("running".into(), None),
        NodeState::Stopping => ("stopping".into(), None),
        NodeState::Failed { message } => ("failed".into(), Some(message.clone())),
    };
    if let Some(cfg) = &cfg {
        d.disk_bytes = bsty_node::folder_size(&cfg.network_dir());
        d.log_tail = bsty_node::read_log_tail(&cfg.debug_log(), 40);
    }
    if st == NodeState::Running {
        if let Some(rpc) = cfg.as_ref().and_then(|c| c.rpc_client().ok()) {
            if let Ok(info) = rpc.call::<serde_json::Value>("getblockchaininfo", serde_json::json!([])).await {
                d.blocks = info["blocks"].as_u64().unwrap_or(0);
                d.headers = info["headers"].as_u64().unwrap_or(0);
                d.progress = info["verificationprogress"].as_f64().unwrap_or(0.0);
                d.syncing = info["initialblockdownload"].as_bool().unwrap_or(false) || d.headers > d.blocks + 1;
                d.blocks_bytes = info["size_on_disk"].as_u64().unwrap_or(0);
                d.pruned = info["pruned"].as_bool().unwrap_or(false);
                d.prune_height = info["pruneheight"].as_u64();
            }
            if let Ok(net) = rpc.get_network_info().await {
                d.peers = net.connections;
                d.peers_out = net.connections_out;
                d.version = net.subversion.trim_matches('/').to_string();
            }
        }
    }
    Ok(d)
}

/// Start the built-in node and use it for the wallet. Starting it is the easy path,
/// so it also switches the wallet's connection to it.
#[tauri::command]
pub async fn start_bundled_node(state: State<'_, AppState>) -> AppResult<NodeStatus> {
    {
        let mut s = state.settings.write().unwrap();
        if s.node.backend != Backend::BundledNode {
            s.node.backend = Backend::BundledNode;
            let _ = s.save(&state.paths.settings_file);
            *state.rpc.write().unwrap() = None;
            *state.wallet.write().unwrap() = None;
        }
    }
    connect_node(state).await
}

/// Shut the built-in node down cleanly. The wallet stays set to use it; it starts again
/// the next time the wallet opens, or with Start on the Node screen.
#[tauri::command]
pub async fn stop_bundled_node(state: State<'_, AppState>) -> AppResult<()> {
    if state.settings().node.backend == Backend::BundledNode {
        *state.rpc.write().unwrap() = None;
        *state.wallet.write().unwrap() = None;
    }
    state.node_manager.stop(Duration::from_secs(120)).await;
    Ok(())
}

/// Restart with the current settings (for example after turning Tor on or off).
/// `rebuild` re-checks every block and downloads old ones again (repairs a damaged
/// database, and is needed to go back to keeping all blocks).
#[tauri::command]
pub async fn restart_bundled_node(state: State<'_, AppState>, rebuild: Option<bool>) -> AppResult<NodeStatus> {
    stop_bundled_node(state.clone()).await?;
    if rebuild.unwrap_or(false) {
        state.node_reindex_next.store(true, Ordering::SeqCst);
    }
    start_bundled_node(state).await
}

/// How many old blocks the built-in node keeps. Going from pruned back to keeping
/// every block rebuilds the database on the next start.
#[tauri::command]
pub async fn set_node_storage(state: State<'_, AppState>, prune_mib: u32) -> AppResult<()> {
    let prune_mib = if prune_mib == 0 { 0 } else { prune_mib.max(bsty_node::MIN_PRUNE_MIB) };
    let was = {
        let mut s = state.settings.write().unwrap();
        let was = s.node.prune_mib;
        s.node.prune_mib = prune_mib;
        s.save(&state.paths.settings_file)?;
        was
    };
    if was > 0 && prune_mib == 0 {
        state.node_reindex_next.store(true, Ordering::SeqCst);
    }
    if state.node_manager.state().is_active() && state.settings().node.backend == Backend::BundledNode {
        restart_bundled_node(state, None).await?;
    }
    Ok(())
}
