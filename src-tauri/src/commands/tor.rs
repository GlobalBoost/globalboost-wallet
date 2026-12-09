use crate::error::{AppError, AppResult};
use crate::state::{AppState, TorRuntime};
use bsty_tor::{TorMode, TorStatus};
use tauri::{AppHandle, Emitter, Manager, State};

#[tauri::command]
pub fn tor_status(state: State<'_, AppState>) -> TorStatus {
    state.tor_status.read().unwrap().clone()
}

fn publish(app: &AppHandle, status: TorStatus) {
    if let Some(state) = app.try_state::<AppState>() {
        *state.tor_status.write().unwrap() = status.clone();
    }
    let _ = app.emit("tor-status", status);
}

/// Apply the Tor mode from Settings: start the built-in client, check an external
/// proxy, or turn Tor off. Afterwards the node connection is rebuilt by the UI.
#[tauri::command]
pub async fn tor_apply(app: AppHandle, state: State<'_, AppState>) -> AppResult<TorStatus> {
    let s = state.settings();
    let mut rt = state.tor.lock().await;
    // Stop whatever was running.
    let old = std::mem::replace(&mut *rt, TorRuntime::Off);
    #[cfg(feature = "tor-embedded")]
    if let TorRuntime::Builtin(t) = old {
        t.stop();
    }
    #[cfg(not(feature = "tor-embedded"))]
    drop(old);
    *state.rpc.write().unwrap() = None; // force reconnect through the new route

    match s.tor.mode {
        TorMode::Off => {
            publish(&app, TorStatus::default());
        }
        TorMode::External => {
            let addr: std::net::SocketAddr = s.tor.external_proxy.trim().parse().map_err(|_| {
                AppError::new("tor_proxy", "Enter the Tor proxy as host:port, for example 127.0.0.1:9150")
            })?;
            let proxy_url = format!("socks5h://{addr}");
            let (ok, error) = match bsty_tor::probe_socks(addr).await {
                Ok(()) => (true, None),
                Err(e) => (
                    false,
                    Some(format!("No Tor proxy answered at {addr} ({e}). Is Tor Browser or the tor service running?")),
                ),
            };
            *rt = TorRuntime::External { proxy_url, ok, error };
            publish(&app, rt.status());
        }
        TorMode::Builtin => {
            #[cfg(feature = "tor-embedded")]
            {
                let t = bsty_tor::embedded::EmbeddedTor::start(&state.paths.tor_dir)
                    .await
                    .map_err(|e| AppError::new("tor_start", format!("Tor could not start: {e}")))?;
                let mut rx = t.subscribe();
                publish(&app, t.status());
                let app2 = app.clone();
                tauri::async_runtime::spawn(async move {
                    while rx.changed().await.is_ok() {
                        let st = rx.borrow().clone();
                        publish(&app2, st);
                    }
                });
                *rt = TorRuntime::Builtin(t);
            }
            #[cfg(not(feature = "tor-embedded"))]
            {
                return Err(AppError::new(
                    "tor_unavailable",
                    "This build has no built-in Tor. Use an external Tor proxy.",
                ));
            }
        }
    }
    Ok(state.tor_status.read().unwrap().clone())
}
