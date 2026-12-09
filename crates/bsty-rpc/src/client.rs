use crate::error::RpcError;
use base64::Engine;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Auth {
    /// Read `__cookie__:<password>` from the node's `.cookie` file before each call.
    Cookie { path: PathBuf },
    /// rpcuser / rpcpassword (or a user created with rpcauth).
    UserPass { user: String, password: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcConfig {
    /// Base URL, for example `http://127.0.0.1:8225` or `http://xyz.onion:8225`.
    pub url: String,
    pub auth: Auth,
    /// SOCKS5 proxy such as `socks5h://127.0.0.1:9150`. `socks5h` resolves names
    /// (including .onion) on the proxy side so DNS never leaks.
    pub proxy: Option<String>,
    pub timeout_secs: u64,
}

#[derive(Clone)]
pub struct RpcClient {
    inner: Arc<Inner>,
    wallet: Option<String>,
}

struct Inner {
    http: reqwest::Client,
    base: String,
    auth: Auth,
    next_id: AtomicU64,
}

impl std::fmt::Debug for RpcClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print credentials.
        f.debug_struct("RpcClient").field("base", &self.inner.base).field("wallet", &self.wallet).finish()
    }
}

impl RpcClient {
    pub fn new(cfg: &RpcConfig) -> Result<Self, RpcError> {
        let base = cfg.url.trim_end_matches('/').to_string();
        let parsed = url::Url::parse(&base).map_err(|e| RpcError::Refused { reason: format!("bad node URL: {e}") })?;
        let host = parsed.host_str().unwrap_or_default().to_string();
        let is_onion = host.ends_with(".onion");
        if is_onion && cfg.proxy.is_none() {
            return Err(RpcError::Refused {
                reason: "Onion addresses need Tor. Turn on Tor in Settings first.".into(),
            });
        }
        if parsed.scheme() == "http" && !is_loopback_or_onion(&host) && cfg.proxy.is_none() {
            tracing::warn!("RPC over plain HTTP to a non-local host: credentials and data are not encrypted");
        }
        let mut builder = reqwest::Client::builder()
            .timeout(Duration::from_secs(cfg.timeout_secs.max(5)))
            .connect_timeout(Duration::from_secs(if cfg.proxy.is_some() { 60 } else { 10 }))
            .user_agent("GlobalBoostWallet")
            .no_proxy(); // ignore system proxy env vars; only the explicit proxy below is used
        if let Some(p) = &cfg.proxy {
            builder = builder.proxy(reqwest::Proxy::all(p).map_err(|e| RpcError::Refused { reason: e.to_string() })?);
        }
        let http = builder.build()?;
        Ok(RpcClient {
            inner: Arc::new(Inner { http, base, auth: cfg.auth.clone(), next_id: AtomicU64::new(1) }),
            wallet: None,
        })
    }

    /// A client whose wallet calls go to `/wallet/<name>`. Cheap: shares the connection pool.
    pub fn for_wallet(&self, name: &str) -> RpcClient {
        RpcClient { inner: self.inner.clone(), wallet: Some(name.to_string()) }
    }

    pub fn wallet_name(&self) -> Option<&str> {
        self.wallet.as_deref()
    }

    fn auth_header(&self) -> Result<String, RpcError> {
        let pair = match &self.inner.auth {
            Auth::UserPass { user, password } => format!("{user}:{password}"),
            Auth::Cookie { path } => std::fs::read_to_string(path)
                .map(|s| s.trim().to_string())
                .map_err(|_| RpcError::CookieMissing { path: path.display().to_string() })?,
        };
        Ok(format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(pair)))
    }

    /// Call a node-level method (not tied to a wallet).
    pub async fn call<T: DeserializeOwned>(&self, method: &str, params: Value) -> Result<T, RpcError> {
        self.request(&self.inner.base, method, params).await
    }

    /// Call a wallet method on the wallet selected with `for_wallet`.
    pub async fn wallet_call<T: DeserializeOwned>(&self, method: &str, params: Value) -> Result<T, RpcError> {
        let url = match &self.wallet {
            Some(w) => {
                let enc: String = url::form_urlencoded::byte_serialize(w.as_bytes()).collect();
                format!("{}/wallet/{}", self.inner.base, enc)
            }
            None => self.inner.base.clone(),
        };
        self.request(&url, method, params).await
    }

    async fn request<T: DeserializeOwned>(&self, url: &str, method: &str, params: Value) -> Result<T, RpcError> {
        let id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let body = json!({ "jsonrpc": "1.0", "id": id, "method": method, "params": params });
        tracing::debug!(method, id, "rpc call");
        let resp = self
            .inner
            .http
            .post(url)
            .header("Authorization", self.auth_header()?)
            .header("Content-Type", "application/json")
            .body(body.to_string())
            .send()
            .await?;
        let status = resp.status();
        if status.as_u16() == 401 {
            return Err(RpcError::Unauthorized);
        }
        let text = resp.text().await?;
        // GlobalBoost Core returns HTTP 500/404 with a JSON body for RPC errors.
        let parsed: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(_) => return Err(RpcError::Http { status: status.as_u16(), body: text.chars().take(300).collect() }),
        };
        if let Some(err) = parsed.get("error").filter(|e| !e.is_null()) {
            return Err(RpcError::Rpc {
                code: err.get("code").and_then(Value::as_i64).unwrap_or(0),
                message: err.get("message").and_then(Value::as_str).unwrap_or("unknown error").to_string(),
            });
        }
        let result = parsed.get("result").cloned().unwrap_or(Value::Null);
        serde_json::from_value(result).map_err(|e| RpcError::Decode { detail: format!("{method}: {e}") })
    }
}

fn is_loopback_or_onion(host: &str) -> bool {
    host == "localhost" || host == "::1" || host == "[::1]" || host.starts_with("127.") || host.ends_with(".onion")
}

#[cfg(test)]
pub(crate) mod test_server {
    //! A minimal HTTP/1.1 server for tests: answers each request with a canned JSON body.
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::sync::mpsc;

    pub struct Captured {
        pub path: String,
        pub auth: Option<String>,
        pub body: serde_json::Value,
    }

    /// Spawn a server that returns `responses` in order (status, body) and reports requests.
    pub async fn spawn(responses: Vec<(u16, String)>) -> (String, mpsc::UnboundedReceiver<Captured>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            for (status, body) in responses {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let (head_end, content_len) = loop {
                    let n = sock.read(&mut tmp).await.unwrap();
                    buf.extend_from_slice(&tmp[..n]);
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..pos]).to_string();
                        let len = head
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse::<usize>().unwrap())
                            })
                            .unwrap_or(0);
                        break (pos + 4, len);
                    }
                };
                while buf.len() < head_end + content_len {
                    let n = sock.read(&mut tmp).await.unwrap();
                    buf.extend_from_slice(&tmp[..n]);
                }
                let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
                let path = head.split_whitespace().nth(1).unwrap_or("").to_string();
                let auth = head.lines().find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    (k.eq_ignore_ascii_case("authorization")).then(|| v.trim().to_string())
                });
                let body_json = serde_json::from_slice(&buf[head_end..head_end + content_len]).unwrap_or_default();
                let _ = tx.send(Captured { path, auth, body: body_json });
                let reason = if status == 200 { "OK" } else { "Error" };
                let resp = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                sock.write_all(resp.as_bytes()).await.unwrap();
                let _ = sock.shutdown().await;
            }
        });
        (format!("http://{addr}"), rx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(url: String, auth: Auth) -> RpcConfig {
        RpcConfig { url, auth, proxy: None, timeout_secs: 10 }
    }

    #[tokio::test]
    async fn cookie_auth_and_result() {
        let dir = std::env::temp_dir().join(format!("bsty-rpc-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cookie = dir.join(".cookie");
        std::fs::write(&cookie, "__cookie__:s3cret\n").unwrap();
        let (url, mut rx) =
            test_server::spawn(vec![(200, r#"{"result":{"chain":"main","blocks":5},"error":null,"id":1}"#.into())])
                .await;
        let c = RpcClient::new(&cfg(url, Auth::Cookie { path: cookie })).unwrap();
        let v: Value = c.call("getblockchaininfo", json!([])).await.unwrap();
        assert_eq!(v["blocks"], 5);
        let req = rx.recv().await.unwrap();
        assert_eq!(req.body["method"], "getblockchaininfo");
        let expected = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode("__cookie__:s3cret"));
        assert_eq!(req.auth.as_deref(), Some(expected.as_str()));
    }

    #[tokio::test]
    async fn wallet_path_is_url_encoded() {
        let (url, mut rx) = test_server::spawn(vec![(200, r#"{"result":null,"error":null,"id":1}"#.into())]).await;
        let c = RpcClient::new(&cfg(url, Auth::UserPass { user: "u".into(), password: "p".into() })).unwrap();
        let _: Value = c.for_wallet("my savings").wallet_call("getwalletinfo", json!([])).await.unwrap();
        assert_eq!(rx.recv().await.unwrap().path, "/wallet/my+savings");
    }

    #[tokio::test]
    async fn maps_rpc_errors() {
        let (url, _rx) = test_server::spawn(vec![
            (
                500,
                r#"{"result":null,"error":{"code":-13,"message":"Error: Please enter the wallet passphrase"},"id":1}"#
                    .into(),
            ),
            (401, String::new()),
        ])
        .await;
        let c = RpcClient::new(&cfg(url, Auth::UserPass { user: "u".into(), password: "p".into() })).unwrap();
        let e = c.call::<Value>("walletprocesspsbt", json!([])).await.unwrap_err();
        assert!(e.is_wallet_locked());
        assert!(e.user_message().contains("locked"));
        let e = c.call::<Value>("getblockcount", json!([])).await.unwrap_err();
        assert!(matches!(e, RpcError::Unauthorized));
    }

    #[test]
    fn onion_requires_proxy() {
        let e = RpcClient::new(&cfg(
            "http://abcdef.onion:8225".into(),
            Auth::UserPass { user: "u".into(), password: "p".into() },
        ))
        .unwrap_err();
        assert!(matches!(e, RpcError::Refused { .. }));
    }

    #[test]
    fn missing_cookie_is_reported() {
        let c = RpcClient::new(&cfg("http://127.0.0.1:1".into(), Auth::Cookie { path: "/nonexistent/.cookie".into() }))
            .unwrap();
        assert!(matches!(c.auth_header(), Err(RpcError::CookieMissing { .. })));
    }
}
