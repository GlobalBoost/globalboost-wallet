use crate::guard::{check_endpoint, EndpointScope};
use crate::sse::SseDecoder;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;

/// Well-known local servers (same list as GlobalBoost Studio's presets).
pub const PRESETS: &[(&str, &str)] = &[
    ("Ollama", "http://localhost:11434/v1"),
    ("LM Studio", "http://localhost:1234/v1"),
    ("llama.cpp server", "http://localhost:8080/v1"),
    ("vLLM", "http://localhost:8000/v1"),
    ("KoboldCpp", "http://localhost:5001/v1"),
];

#[derive(Debug, Error, Serialize)]
pub enum AiError {
    #[error("{0}")]
    Blocked(String),
    #[error("could not reach the model server at {0}. Is it running?")]
    Unreachable(String),
    #[error("the model server answered with an error: {0}")]
    Server(String),
    #[error("web search is turned off. Turn it on in Settings > AI Studio to use it.")]
    SearchDisabled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Endpoint {
    pub name: String,
    pub base_url: String,
    pub models: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ChatParams {
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub max_tokens: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChatResult {
    pub content: String,
    pub cancelled: bool,
    pub elapsed_ms: u128,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

#[derive(Clone)]
pub struct AiRelay {
    http: reqwest::Client,
    scope: EndpointScope,
}

impl AiRelay {
    pub fn new(scope: EndpointScope) -> Self {
        let http = reqwest::Client::builder()
            .no_proxy() // local traffic never goes through Tor or a system proxy
            .connect_timeout(Duration::from_secs(3))
            .build()
            .expect("reqwest client");
        AiRelay { http, scope }
    }

    fn base(&self, raw: &str) -> Result<String, AiError> {
        let url = check_endpoint(raw, self.scope).map_err(AiError::Blocked)?;
        Ok(url.as_str().trim_end_matches('/').to_string())
    }

    /// Models offered by an OpenAI-compatible server (`GET /models`).
    pub async fn list_models(&self, base_url: &str) -> Result<Vec<String>, AiError> {
        let base = self.base(base_url)?;
        let resp = self
            .http
            .get(format!("{base}/models"))
            .timeout(Duration::from_secs(4))
            .send()
            .await
            .map_err(|_| AiError::Unreachable(base.clone()))?;
        let v: Value = resp.json().await.map_err(|e| AiError::Server(e.to_string()))?;
        let mut models: Vec<String> = v["data"]
            .as_array()
            .map(|a| a.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect())
            .unwrap_or_default();
        models.sort();
        Ok(models)
    }

    /// Look for model servers on the usual local ports.
    pub async fn discover(&self) -> Vec<Endpoint> {
        let probes = PRESETS.iter().map(|(name, url)| async move {
            match self.list_models(url).await {
                Ok(models) => Some(Endpoint { name: name.to_string(), base_url: url.to_string(), models }),
                Err(_) => None,
            }
        });
        futures_util::future::join_all(probes).await.into_iter().flatten().collect()
    }

    /// Stream a chat completion. `on_delta` is called with each new piece of text.
    /// Set `cancel` to stop early; the text so far is returned.
    pub async fn chat(
        &self,
        base_url: &str,
        model: &str,
        messages: &[ChatMessage],
        params: &ChatParams,
        cancel: Arc<AtomicBool>,
        mut on_delta: impl FnMut(&str),
    ) -> Result<ChatResult, AiError> {
        let base = self.base(base_url)?;
        let started = std::time::Instant::now();
        let mut body = json!({ "model": model, "messages": messages, "stream": true });
        if let Some(t) = params.temperature {
            body["temperature"] = json!(t);
        }
        if let Some(p) = params.top_p {
            body["top_p"] = json!(p);
        }
        if let Some(m) = params.max_tokens {
            body["max_tokens"] = json!(m);
        }
        let resp = self
            .http
            .post(format!("{base}/chat/completions"))
            .json(&body)
            .send()
            .await
            .map_err(|_| AiError::Unreachable(base.clone()))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(AiError::Server(format!("{status}: {}", text.chars().take(300).collect::<String>())));
        }
        let mut stream = resp.bytes_stream();
        let mut dec = SseDecoder::new();
        let mut content = String::new();
        let mut cancelled = false;
        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                break;
            }
            let chunk = chunk.map_err(|e| AiError::Server(e.to_string()))?;
            for d in dec.push(&chunk) {
                content.push_str(&d);
                on_delta(&d);
            }
            if dec.done {
                break;
            }
        }
        Ok(ChatResult { content, cancelled, elapsed_ms: started.elapsed().as_millis() })
    }

    /// Opt-in web search through a SearxNG instance chosen by the user. Goes through
    /// Tor when `proxy` is set. Returns `SearchDisabled` unless `enabled`.
    pub async fn search_searxng(
        &self,
        enabled: bool,
        searxng_url: &str,
        query: &str,
        proxy: Option<&str>,
    ) -> Result<Vec<SearchHit>, AiError> {
        if !enabled {
            return Err(AiError::SearchDisabled);
        }
        let mut b = reqwest::Client::builder().timeout(Duration::from_secs(30)).no_proxy();
        if let Some(p) = proxy {
            b = b.proxy(reqwest::Proxy::all(p).map_err(|e| AiError::Server(e.to_string()))?);
        }
        let client = b.build().map_err(|e| AiError::Server(e.to_string()))?;
        let base = searxng_url.trim_end_matches('/');
        let v: Value = client
            .get(format!("{base}/search"))
            .query(&[("q", query), ("format", "json")])
            .send()
            .await
            .map_err(|_| AiError::Unreachable(base.to_string()))?
            .json()
            .await
            .map_err(|e| AiError::Server(e.to_string()))?;
        Ok(v["results"]
            .as_array()
            .map(|a| {
                a.iter()
                    .take(8)
                    .map(|r| SearchHit {
                        title: r["title"].as_str().unwrap_or("").to_string(),
                        url: r["url"].as_str().unwrap_or("").to_string(),
                        snippet: r["content"].as_str().unwrap_or("").to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn blocks_remote_hosts_before_any_request() {
        let r = AiRelay::new(EndpointScope::ThisComputer);
        let e = r.list_models("https://api.openai.com/v1").await.unwrap_err();
        assert!(matches!(e, AiError::Blocked(_)));
        let e = r
            .chat("http://example.com/v1", "m", &[], &ChatParams::default(), Arc::new(AtomicBool::new(false)), |_| {})
            .await
            .unwrap_err();
        assert!(matches!(e, AiError::Blocked(_)));
    }

    #[tokio::test]
    async fn search_is_off_by_default() {
        let r = AiRelay::new(EndpointScope::ThisComputer);
        assert!(matches!(
            r.search_searxng(false, "http://localhost:8888", "q", None).await,
            Err(AiError::SearchDisabled)
        ));
    }

    #[tokio::test]
    async fn streams_from_local_server() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf).await.unwrap();
            let body = "data: {\"choices\":[{\"delta\":{\"content\":\"Hi \"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"there\"}}]}\n\ndata: [DONE]\n\n";
            let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            s.write_all(resp.as_bytes()).await.unwrap();
        });
        let r = AiRelay::new(EndpointScope::ThisComputer);
        let mut seen = Vec::new();
        let out = r
            .chat(
                &format!("http://127.0.0.1:{port}/v1"),
                "llama3.2",
                &[ChatMessage { role: "user".into(), content: "hello".into() }],
                &ChatParams::default(),
                Arc::new(AtomicBool::new(false)),
                |d| seen.push(d.to_string()),
            )
            .await
            .unwrap();
        assert_eq!(out.content, "Hi there");
        assert_eq!(seen, vec!["Hi ", "there"]);
    }
}
