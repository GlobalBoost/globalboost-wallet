use serde::Serialize;
use thiserror::Error;

/// Errors from talking to GlobalBoost Core. `user_message` gives wording suitable
/// for the UI; `Display` keeps the technical detail for logs.
#[derive(Debug, Error, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RpcError {
    #[error("could not reach the node: {detail}")]
    Transport { detail: String },
    #[error("the node rejected the login (HTTP 401)")]
    Unauthorized,
    #[error("cookie file not found at {path}")]
    CookieMissing { path: String },
    #[error("HTTP {status}: {body}")]
    Http { status: u16, body: String },
    #[error("RPC error {code}: {message}")]
    Rpc { code: i64, message: String },
    #[error("unexpected reply from node: {detail}")]
    Decode { detail: String },
    #[error("refused: {reason}")]
    Refused { reason: String },
}

impl RpcError {
    pub fn code(&self) -> Option<i64> {
        match self {
            RpcError::Rpc { code, .. } => Some(*code),
            _ => None,
        }
    }

    /// The node is starting up (loading blocks, verifying, rescanning).
    pub fn is_warming_up(&self) -> bool {
        self.code() == Some(-28)
    }

    pub fn is_wallet_locked(&self) -> bool {
        self.code() == Some(-13)
    }

    pub fn is_wallet_not_found(&self) -> bool {
        matches!(self.code(), Some(-18) | Some(-19))
    }

    /// Plain-language text for the UI. Written for people who are not developers.
    pub fn user_message(&self) -> String {
        match self {
            RpcError::Transport { .. } => {
                "The wallet cannot reach your GlobalBoost node. Check that GlobalBoost Core is running, \
                 that server=1 is set, and that the address and port are correct."
                    .into()
            }
            RpcError::Unauthorized => {
                "The node refused the login. Check the RPC user name and password, or use the cookie file \
                 when the node runs on this computer."
                    .into()
            }
            RpcError::CookieMissing { path } => format!(
                "No cookie file was found at {path}. Start GlobalBoost Core first, or choose its data folder in Settings."
            ),
            RpcError::Rpc { code: -28, message } => format!("The node is still starting: {message}"),
            RpcError::Rpc { code: -13, .. } => "Your wallet is locked. Enter your wallet password to continue.".into(),
            RpcError::Rpc { code: -14, .. } => "That wallet password is not correct.".into(),
            RpcError::Rpc { code: -18, .. } => "That wallet is not loaded in the node.".into(),
            RpcError::Rpc { code: -6, .. } => "There are not enough spendable funds for this transaction.".into(),
            RpcError::Rpc { code: -26, message } => format!("The network rejected the transaction: {message}"),
            RpcError::Rpc { code: -32601, .. } => {
                "Your node does not support this command. Update to GlobalBoost Core 25.1 or newer.".into()
            }
            RpcError::Rpc { message, .. } => message.clone(),
            RpcError::Http { status, .. } => format!("The node answered with an error (HTTP {status})."),
            RpcError::Decode { .. } => "The node sent a reply the wallet did not understand.".into(),
            RpcError::Refused { reason } => reason.clone(),
        }
    }
}

impl From<reqwest::Error> for RpcError {
    fn from(e: reqwest::Error) -> Self {
        RpcError::Transport { detail: e.to_string() }
    }
}
