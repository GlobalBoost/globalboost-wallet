//! Mining support.
//!
//! * **Solo** mining uses the yescrypt miner built into GlobalBoost Core 25.1+
//!   (`setgenerate` / `getmininginfo`); see `bsty-rpc`.
//! * **Pool** mining runs the bundled `bsty-miner` binary (GlobalBoost/bsty-miner)
//!   as a child process. This crate starts and stops it, keeps the last log lines
//!   and turns its status lines into a [`PoolStats`] snapshot the UI can show.

mod parser;
mod supervisor;

pub use parser::{parse_hashrate, parse_line, MinerEvent, PoolStats};
pub use supervisor::{MinerError, PoolConfig, PoolMiner, PoolSnapshot};
