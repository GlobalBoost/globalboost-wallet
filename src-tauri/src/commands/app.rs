use crate::error::{AppError, AppResult};
use crate::settings::Settings;
use crate::state::AppState;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::Serialize;
use tauri::State;

const PASSWORD_MASK: &str = "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}";

#[derive(Serialize)]
pub struct AppInfo {
    pub version: &'static str,
    pub tor_embedded: bool,
    pub platform: &'static str,
    pub cpus: usize,
    pub miner_bundled: bool,
    pub node_bundled: bool,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        tor_embedded: cfg!(feature = "tor-embedded"),
        platform: std::env::consts::OS,
        cpus: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        miner_bundled: state.sidecar("bsty-miner").exists(),
        node_bundled: state.sidecar("globalboostd").exists(),
    }
}

/// Settings for the UI. The RPC password is never sent back; a mask shows that one is set.
#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    let mut s = state.settings();
    if !s.node.rpc_password.is_empty() {
        s.node.rpc_password = PASSWORD_MASK.into();
    }
    if !s.miner.pool_password.is_empty() && s.miner.pool_password != "x" {
        s.miner.pool_password = PASSWORD_MASK.into();
    }
    s
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> AppResult<Settings> {
    let mut new = settings.clamp();
    {
        let old = state.settings.read().unwrap();
        if new.node.rpc_password == PASSWORD_MASK {
            new.node.rpc_password = old.node.rpc_password.clone();
        }
        if new.miner.pool_password == PASSWORD_MASK {
            new.miner.pool_password = old.miner.pool_password.clone();
        }
    }
    new.save(&state.paths.settings_file)?;
    *state.network.write().unwrap() = new.node.network;
    *state.settings.write().unwrap() = new;
    Ok(get_settings(state))
}

/// Read a small text file the user picked in a file dialog (PSBT, labels, descriptors).
#[tauri::command]
pub fn read_text_file(path: String) -> AppResult<String> {
    let meta = std::fs::metadata(&path)?;
    if meta.len() > 10 * 1024 * 1024 {
        return Err(AppError::new("too_large", "That file is larger than 10 MB."));
    }
    let bytes = std::fs::read(&path)?;
    // Binary PSBT files (from SD cards) are returned as base64.
    if bytes.starts_with(b"psbt\xff") {
        return Ok(format!("base64:{}", B64.encode(&bytes)));
    }
    String::from_utf8(bytes).map_err(|_| AppError::new("not_text", "That file is not a text file."))
}

/// Write a file the user chose a location for in a save dialog.
#[tauri::command]
pub fn write_text_file(path: String, contents: String, binary_base64: Option<bool>) -> AppResult<()> {
    if binary_base64.unwrap_or(false) {
        let bytes = B64.decode(contents.trim()).map_err(|_| AppError::new("bad_data", "Invalid data."))?;
        std::fs::write(path, bytes)?;
    } else {
        std::fs::write(path, contents)?;
    }
    Ok(())
}

/// Open GlobalBoost Studio (the full private AI studio) in its own window. That window
/// is served from the `studio://` scheme with a policy that allows connections to
/// this computer only, and it has no access to any wallet command.
#[tauri::command]
pub async fn open_studio_window(app: tauri::AppHandle) -> AppResult<()> {
    use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
    if let Some(w) = app.get_webview_window("studio") {
        let _ = w.set_focus();
        return Ok(());
    }
    let url = if cfg!(windows) { "http://studio.localhost/" } else { "studio://localhost/" };
    let url = url::Url::parse(url).map_err(|e| AppError::new("studio", e.to_string()))?;
    WebviewWindowBuilder::new(&app, "studio", WebviewUrl::CustomProtocol(url))
        .title("GlobalBoost Private AI Studio")
        .inner_size(1200.0, 820.0)
        .min_inner_size(800.0, 560.0)
        .build()
        .map_err(|e| AppError::new("studio", e.to_string()))?;
    Ok(())
}

/// Last lines of the wallet log for Help > Diagnostics.
#[tauri::command]
pub fn log_tail(state: State<'_, AppState>, lines: Option<usize>) -> String {
    let path = state.paths.log_dir.join("wallet.log");
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let n = lines.unwrap_or(200).min(2000);
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(n)..].join("\n")
}
