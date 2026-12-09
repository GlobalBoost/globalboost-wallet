use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TorMode {
    /// No Tor. Connections go straight to the node or server.
    #[default]
    Off,
    /// The Tor client built into the wallet.
    Builtin,
    /// A Tor SOCKS proxy that is already running (Tor Browser, tor service).
    External,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum TorState {
    #[default]
    Off,
    Starting {
        /// 0.0 to 1.0
        progress: f32,
        message: String,
    },
    Ready,
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct TorStatus {
    pub mode: TorMode,
    #[serde(flatten)]
    pub state: TorState,
    /// `socks5h://127.0.0.1:PORT` once ready. `socks5h` makes the proxy resolve names.
    pub proxy_url: Option<String>,
}

impl TorStatus {
    pub fn is_ready(&self) -> bool {
        matches!(self.state, TorState::Ready) && self.proxy_url.is_some()
    }
}
