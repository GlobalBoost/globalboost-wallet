//! Async JSON-RPC client for GlobalBoost Core.
//!
//! The wallet talks to a local or remote `globalboostd` (or `globalboost-qt -server`)
//! over HTTP JSON-RPC. Authentication uses the `.cookie` file when the node runs on
//! the same machine, or `rpcuser`/`rpcpassword` (ideally `rpcauth`) for remote nodes.
//! A SOCKS5 proxy (Tor) can be set for every request.

mod client;
mod error;
pub mod types;
mod wallet;

pub use client::{Auth, RpcClient, RpcConfig};
pub use error::RpcError;
pub use wallet::{FundOptions, OutPoint, Recipient};
