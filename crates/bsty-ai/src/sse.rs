//! Incremental decoder for OpenAI-style server-sent events
//! (`data: {...}\n\n` ... `data: [DONE]`). Chunks from the network can split
//! lines anywhere, so bytes are buffered until a full line is available.

#[derive(Default)]
pub struct SseDecoder {
    buf: String,
    pub done: bool,
}

impl SseDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed raw bytes; returns the text deltas completed by this chunk.
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        self.buf.push_str(&String::from_utf8_lossy(chunk));
        let mut out = Vec::new();
        while let Some(pos) = self.buf.find('\n') {
            let line: String = self.buf.drain(..=pos).collect();
            let line = line.trim_end_matches(['\r', '\n']);
            let Some(data) = line.strip_prefix("data:") else { continue };
            let data = data.trim();
            if data == "[DONE]" {
                self.done = true;
                continue;
            }
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                // Chat completions stream: choices[0].delta.content
                let delta = v["choices"][0]["delta"]["content"]
                    .as_str()
                    // Plain completions stream: choices[0].text
                    .or_else(|| v["choices"][0]["text"].as_str());
                if let Some(d) = delta {
                    if !d.is_empty() {
                        out.push(d.to_string());
                    }
                }
                if v["choices"][0]["finish_reason"].is_string() {
                    self.done = true;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_split_chunks() {
        let mut d = SseDecoder::new();
        let a = d.push(b"data: {\"choices\":[{\"delta\":{\"content\":\"Hel\"}}]}\n\nda");
        let b = d.push(b"ta: {\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}\r\n\r\n: keep-alive\n");
        let c = d.push(b"data: [DONE]\n\n");
        assert_eq!(a, vec!["Hel"]);
        assert_eq!(b, vec!["lo"]);
        assert!(c.is_empty() && d.done);
    }
}
