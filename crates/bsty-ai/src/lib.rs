//! Private AI Studio relay.
//!
//! The wallet's AI panel talks to model servers that run on the user's own machine
//! (Ollama, LM Studio, llama.cpp, vLLM, KoboldCpp) through this relay. The relay:
//!
//! * refuses any address that is not loopback (or, if the user allows it, their
//!   own local network), so prompts cannot be sent to the internet by mistake;
//! * never uses a proxy, so local traffic stays local even when Tor is on;
//! * streams replies back chunk by chunk and can be cancelled.
//!
//! Web search is a separate, explicit opt-in (`search_searxng`) and is off unless
//! the user turns it on in Settings.

mod guard;
mod relay;
mod sse;

pub use guard::{check_endpoint, EndpointScope};
pub use relay::{AiError, AiRelay, ChatMessage, ChatParams, ChatResult, Endpoint, SearchHit, PRESETS};
pub use sse::SseDecoder;
