//! The Arti Tor client running inside the wallet process.

use crate::socks::{BoxFuture, Connector, SocksBridge};
use crate::status::{TorMode, TorState, TorStatus};
use arti_client::config::{BoolOrAuto, TorClientConfigBuilder};
use arti_client::{DataStream, StreamPrefs, TorClient};
use futures_util::StreamExt;
use std::io;
use std::path::Path;
use tokio::sync::watch;

pub struct ArtiConnector {
    client: std::sync::Arc<TorClient<tor_rtcompat::PreferredRuntime>>,
    prefs: StreamPrefs,
}

impl Connector for ArtiConnector {
    type Stream = DataStream;
    fn connect(&self, host: String, port: u16) -> BoxFuture<'_, io::Result<DataStream>> {
        Box::pin(async move {
            self.client
                .connect_with_prefs((host.as_str(), port), &self.prefs)
                .await
                .map_err(|e| io::Error::other(e.to_string()))
        })
    }
}

/// A running built-in Tor client and its loopback SOCKS port.
pub struct EmbeddedTor {
    bridge: SocksBridge,
    status: watch::Receiver<TorStatus>,
}

impl EmbeddedTor {
    /// Start Arti with its state and cache under `data_dir` (inside the app's data folder).
    /// Returns immediately; watch `status()` for bootstrap progress.
    pub async fn start(data_dir: &Path) -> Result<EmbeddedTor, String> {
        let cfg = TorClientConfigBuilder::from_directories(data_dir.join("state"), data_dir.join("cache"))
            .build()
            .map_err(|e| e.to_string())?;
        let client = TorClient::builder().config(cfg).create_unbootstrapped().map_err(|e| e.to_string())?;
        let mut prefs = StreamPrefs::new();
        prefs.connect_to_onion_services(BoolOrAuto::Explicit(true));

        let (tx, rx) = watch::channel(TorStatus {
            mode: TorMode::Builtin,
            state: TorState::Starting { progress: 0.0, message: "Starting Tor".into() },
            proxy_url: None,
        });
        let bridge =
            SocksBridge::start(ArtiConnector { client: client.clone(), prefs }).await.map_err(|e| e.to_string())?;
        let proxy = bridge.proxy_url();

        let mut events = client.bootstrap_events();
        let tx_events = tx.clone();
        let proxy_events = proxy.clone();
        tokio::spawn(async move {
            while let Some(ev) = events.next().await {
                let state = if ev.ready_for_traffic() {
                    TorState::Ready
                } else {
                    TorState::Starting { progress: ev.as_frac(), message: ev.to_string() }
                };
                let ready = matches!(state, TorState::Ready);
                let _ = tx_events.send(TorStatus {
                    mode: TorMode::Builtin,
                    state,
                    proxy_url: ready.then(|| proxy_events.clone()),
                });
            }
        });
        tokio::spawn(async move {
            if let Err(e) = client.bootstrap().await {
                let _ = tx.send(TorStatus {
                    mode: TorMode::Builtin,
                    state: TorState::Error { message: e.to_string() },
                    proxy_url: None,
                });
            }
        });
        Ok(EmbeddedTor { bridge, status: rx })
    }

    pub fn status(&self) -> TorStatus {
        self.status.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<TorStatus> {
        self.status.clone()
    }

    pub fn proxy_url(&self) -> String {
        self.bridge.proxy_url()
    }

    pub fn stop(self) {
        self.bridge.stop();
    }
}
