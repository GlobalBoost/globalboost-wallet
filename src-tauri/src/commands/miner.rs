//! Mining from the wallet: solo with the node's built-in yescrypt miner
//! (GlobalBoost Core 25.1+), or pool mining with the bundled bsty-miner.

use crate::error::{AppError, AppResult};
use crate::state::AppState;
use bsty_miner::{PoolConfig, PoolSnapshot};
use bsty_rpc::types::InternalMiner;
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub struct MinerStatus {
    pub cpus: usize,
    pub solo_supported: bool,
    pub solo: Option<InternalMiner>,
    pub network_hashrate: Option<f64>,
    pub difficulty: Option<f64>,
    pub height: Option<u64>,
    /// Average seconds to find a block solo at the current hashrate.
    pub expected_block_secs: Option<f64>,
    pub pool: PoolSnapshot,
    pub pool_binary_found: bool,
}

#[tauri::command]
pub async fn miner_status(state: State<'_, AppState>) -> AppResult<MinerStatus> {
    let pool = state.pool_miner.poll().await;
    let mut st = MinerStatus {
        cpus: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        solo_supported: false,
        solo: None,
        network_hashrate: None,
        difficulty: None,
        height: None,
        expected_block_secs: None,
        pool,
        pool_binary_found: state.sidecar("bsty-miner").exists(),
    };
    if let Ok(node) = state.node() {
        if let Ok(info) = node.get_mining_info().await {
            st.solo_supported = info.internalminer.is_some();
            st.network_hashrate = Some(info.networkhashps);
            st.difficulty = Some(info.difficulty);
            st.height = Some(info.blocks);
            if let Some(im) = &info.internalminer {
                if im.hashespersec > 0.0 && info.networkhashps > 0.0 {
                    // Network target spacing is 600 s.
                    st.expected_block_secs = Some(600.0 * info.networkhashps / im.hashespersec);
                }
            }
            st.solo = info.internalminer;
        }
    }
    Ok(st)
}

/// Start solo mining. Without an address, a new one labelled "Mining" is created.
#[tauri::command]
pub async fn solo_start(state: State<'_, AppState>, threads: i32, address: Option<String>) -> AppResult<()> {
    let node = state.node()?;
    let cpus = std::thread::available_parallelism().map(|n| n.get() as i32).unwrap_or(1);
    if threads < 1 || threads > cpus {
        return Err(AppError::new("threads", format!("Choose between 1 and {cpus} threads.")));
    }
    let address = match address.filter(|a| !a.trim().is_empty()) {
        Some(a) => {
            bsty_chain::Address::parse(&a, state.network())?;
            a
        }
        None => state.wallet_rpc()?.get_new_address("Mining", "bech32").await?,
    };
    node.set_generate(true, threads, Some(&address)).await?;
    let mut s = state.settings.write().unwrap();
    s.miner.threads = threads as u32;
    let _ = s.save(&state.paths.settings_file);
    Ok(())
}

#[tauri::command]
pub async fn solo_stop(state: State<'_, AppState>) -> AppResult<()> {
    state.node()?.set_generate(false, 0, None).await?;
    Ok(())
}

#[tauri::command]
pub async fn pool_start(state: State<'_, AppState>, config: PoolConfig) -> AppResult<PoolSnapshot> {
    config.validate()?;
    state.pool_miner.start(&config).await?;
    {
        let mut s = state.settings.write().unwrap();
        s.miner.pool_url = config.url.clone();
        s.miner.pool_user = config.user.clone();
        s.miner.pool_password = config.password.clone();
        s.miner.threads = config.threads;
        s.miner.cpu_priority = config.cpu_priority;
        let _ = s.save(&state.paths.settings_file);
    }
    Ok(state.pool_miner.snapshot())
}

#[tauri::command]
pub async fn pool_stop(state: State<'_, AppState>) -> AppResult<PoolSnapshot> {
    state.pool_miner.stop().await;
    Ok(state.pool_miner.snapshot())
}
