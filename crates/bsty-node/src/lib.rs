//! The GlobalBoost Core node bundled with the wallet: start it, watch it, stop it.
//!
//! The wallet runs `globalboostd` as a child process with its own data folder and its
//! own RPC port, so it never collides with a GlobalBoost Core the user installed
//! separately. RPC listens on 127.0.0.1 only and uses the cookie file in the node's
//! data folder. The node only makes outgoing connections (`-listen=0`), through Tor
//! when the wallet has Tor on, and keeps a limited amount of old blocks (pruning)
//! unless the user chooses to keep them all.
//!
//! If the wallet closed without stopping the node (a crash, a forced quit), the next
//! start finds it still answering on its port and takes it over instead of starting
//! a second copy.

use bsty_chain::Network;
use bsty_rpc::{Auth, RpcClient, RpcConfig, RpcError};
use serde::Serialize;
use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{oneshot, Notify};

/// GlobalBoost Core refuses smaller prune targets.
pub const MIN_PRUNE_MIB: u32 = 550;
/// Default prune target for the built-in node: about 2 GB of block files.
pub const DEFAULT_PRUNE_MIB: u32 = 2048;
/// The built-in node's RPC port is the network's usual port plus this, so a separately
/// installed GlobalBoost Core can run at the same time (mainnet: 28225).
pub const RPC_PORT_OFFSET: u16 = 20_000;
const STDERR_LINES: usize = 60;

pub fn bundled_rpc_port(network: Network) -> u16 {
    network.params().rpc_port + RPC_PORT_OFFSET
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeConfig {
    /// Path to `globalboostd` (`globalboostd.exe` on Windows).
    pub binary: PathBuf,
    /// The node's own data folder (never the user's GlobalBoost Core folder).
    pub datadir: PathBuf,
    pub network: Network,
    /// MiB of block files to keep; 0 keeps every block.
    pub prune_mib: u32,
    /// `host:port` of a SOCKS5 proxy (the wallet's Tor) for all peer connections.
    pub proxy: Option<String>,
    /// Rebuild the block index on this start (needed to go back to keeping all blocks).
    pub reindex: bool,
}

impl NodeConfig {
    pub fn rpc_port(&self) -> u16 {
        bundled_rpc_port(self.network)
    }

    pub fn rpc_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.rpc_port())
    }

    /// Folder holding this network's files (the data folder itself on mainnet).
    pub fn network_dir(&self) -> PathBuf {
        let sub = self.network.params().data_subdir;
        if sub.is_empty() {
            self.datadir.clone()
        } else {
            self.datadir.join(sub)
        }
    }

    pub fn cookie_path(&self) -> PathBuf {
        self.network_dir().join(".cookie")
    }

    pub fn debug_log(&self) -> PathBuf {
        self.network_dir().join("debug.log")
    }

    /// The command line, without the program name.
    pub fn args(&self) -> Vec<String> {
        let mut a = vec![
            format!("-datadir={}", self.datadir.display()),
            "-server=1".into(),
            "-rpcbind=127.0.0.1".into(),
            "-rpcallowip=127.0.0.1".into(),
            format!("-rpcport={}", self.rpc_port()),
            // Outgoing connections only: no open port, nothing to forward or firewall.
            "-listen=0".into(),
            "-printtoconsole=0".into(),
        ];
        match self.network {
            Network::Mainnet => {}
            Network::Testnet => a.push("-testnet".into()),
            Network::Signet => a.push("-signet".into()),
            Network::Regtest => a.push("-regtest".into()),
        }
        if self.prune_mib > 0 {
            a.push(format!("-prune={}", self.prune_mib.max(MIN_PRUNE_MIB)));
        }
        if let Some(p) = &self.proxy {
            // Every peer connection goes through Tor, and seed names are resolved by Tor.
            a.push(format!("-proxy={p}"));
        }
        if self.reindex {
            a.push("-reindex".into());
        }
        a
    }

    pub fn rpc_client(&self) -> Result<RpcClient, RpcError> {
        RpcClient::new(&RpcConfig {
            url: self.rpc_url(),
            auth: Auth::Cookie { path: self.cookie_path() },
            proxy: None,
            timeout_secs: 30,
        })
    }

    /// Quick client for readiness checks: a starting node should not hold up the UI.
    fn probe_client(&self) -> Result<RpcClient, RpcError> {
        RpcClient::new(&RpcConfig {
            url: self.rpc_url(),
            auth: Auth::Cookie { path: self.cookie_path() },
            proxy: None,
            timeout_secs: 5,
        })
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum NodeState {
    Stopped,
    /// Starting up or loading its block index; `message` is the node's own progress text.
    Starting {
        message: String,
    },
    Running,
    Stopping,
    Failed {
        message: String,
    },
}

impl NodeState {
    pub fn is_active(&self) -> bool {
        matches!(self, NodeState::Starting { .. } | NodeState::Running)
    }
}

#[derive(Debug, Error)]
pub enum NodeError {
    #[error("The built-in node (globalboostd) was not found next to the wallet. Reinstall the wallet; if it goes missing again, your antivirus may have removed it (on Windows: Windows Security > Protection history).")]
    NotIncluded,
    #[error("Could not prepare the node's data folder: {0}")]
    DataDir(String),
    #[error("Could not start the built-in node: {0}")]
    Spawn(String),
    #[error("{0}")]
    Failed(String),
    #[error("The built-in node did not finish starting in time.")]
    Timeout,
}

#[derive(Default)]
struct Shared {
    state: Option<NodeState>,
    config: Option<NodeConfig>,
    started: Option<Instant>,
    stderr: VecDeque<String>,
    /// Set when the process we started has exited: its exit code, if any.
    exited: Option<Option<i32>>,
    /// Sends a kill request to the task that owns the child process.
    kill: Option<oneshot::Sender<()>>,
    /// We took over a node that was already running (no child handle).
    adopted: bool,
}

/// Runs one bundled node. Cheap to clone; all clones share the same process.
#[derive(Clone, Default)]
pub struct ManagedNode {
    shared: Arc<Mutex<Shared>>,
    stopping: Arc<AtomicBool>,
    exited: Arc<Notify>,
}

impl ManagedNode {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn state(&self) -> NodeState {
        self.shared.lock().unwrap().state.clone().unwrap_or(NodeState::Stopped)
    }

    pub fn config(&self) -> Option<NodeConfig> {
        self.shared.lock().unwrap().config.clone()
    }

    pub fn uptime(&self) -> Option<Duration> {
        let s = self.shared.lock().unwrap();
        if s.state.as_ref().is_some_and(NodeState::is_active) {
            s.started.map(|t| t.elapsed())
        } else {
            None
        }
    }

    /// The node was already running when the wallet started, and was taken over.
    pub fn adopted(&self) -> bool {
        self.shared.lock().unwrap().adopted
    }

    fn set_state(&self, st: NodeState) {
        self.shared.lock().unwrap().state = Some(st);
    }

    /// Start the node, or take over one that already answers on its port. Returns
    /// once the process is running; `refresh` and `wait_ready` report when it is ready.
    /// Starting with the same configuration while active does nothing.
    pub async fn start(&self, cfg: NodeConfig) -> Result<(), NodeError> {
        {
            let s = self.shared.lock().unwrap();
            if s.state.as_ref().is_some_and(NodeState::is_active) && s.config.as_ref() == Some(&cfg) {
                return Ok(());
            }
        }
        if self.state().is_active() {
            // Different settings (prune size, Tor): restart with the new ones.
            self.stop(Duration::from_secs(60)).await;
        }
        if !cfg.binary.is_file() {
            return Err(NodeError::NotIncluded);
        }
        std::fs::create_dir_all(&cfg.datadir).map_err(|e| NodeError::DataDir(e.to_string()))?;

        // A node left running by an earlier session: take it over.
        if cfg.cookie_path().is_file() {
            if let Some(st) = probe(&cfg).await {
                let mut s = self.shared.lock().unwrap();
                tracing::info!("taking over the built-in node that is already running");
                s.state = Some(st);
                s.config = Some(cfg);
                s.started = Some(Instant::now());
                s.adopted = true;
                s.exited = None;
                s.kill = None;
                self.stopping.store(false, Ordering::SeqCst);
                return Ok(());
            }
        }

        let mut cmd = Command::new(&cfg.binary);
        cmd.args(cfg.args()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).kill_on_drop(false);
        #[cfg(windows)]
        {
            // CREATE_NO_WINDOW: no console window behind the wallet.
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd.spawn().map_err(|e| NodeError::Spawn(e.to_string()))?;
        tracing::info!(network = %cfg.network, prune = cfg.prune_mib, tor = cfg.proxy.is_some(), "built-in node started");

        let (kill_tx, kill_rx) = oneshot::channel::<()>();
        {
            let mut s = self.shared.lock().unwrap();
            s.state = Some(NodeState::Starting { message: "Starting the node".into() });
            s.config = Some(cfg);
            s.started = Some(Instant::now());
            s.stderr.clear();
            s.exited = None;
            s.kill = Some(kill_tx);
            s.adopted = false;
        }
        self.stopping.store(false, Ordering::SeqCst);

        if let Some(err) = child.stderr.take() {
            let shared = self.shared.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(err).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let mut s = shared.lock().unwrap();
                    if s.stderr.len() == STDERR_LINES {
                        s.stderr.pop_front();
                    }
                    s.stderr.push_back(line);
                }
            });
        }

        let shared = self.shared.clone();
        let stopping = self.stopping.clone();
        let exited = self.exited.clone();
        tokio::spawn(async move {
            let status = tokio::select! {
                st = child.wait() => st.ok(),
                _ = kill_rx => {
                    let _ = child.start_kill();
                    child.wait().await.ok()
                }
            };
            // Let the stderr reader catch the last lines.
            tokio::time::sleep(Duration::from_millis(200)).await;
            let mut s = shared.lock().unwrap();
            let code = status.and_then(|st| st.code());
            s.exited = Some(code);
            s.kill = None;
            s.state = Some(if stopping.load(Ordering::SeqCst) {
                NodeState::Stopped
            } else {
                let lines: Vec<String> = s.stderr.iter().cloned().collect();
                let log = s.config.as_ref().map(|c| read_log_tail(&c.debug_log(), 40)).unwrap_or_default();
                NodeState::Failed { message: explain_exit(code, &lines, &log) }
            });
            drop(s);
            exited.notify_waiters();
        });
        Ok(())
    }

    /// Ask the node how it is doing and update the state: ready, still loading
    /// (with the node's own message), or stopped.
    pub async fn refresh(&self) -> NodeState {
        let cfg = match self.config() {
            Some(c) if self.state().is_active() => c,
            _ => return self.state(),
        };
        if let Some(st) = probe(&cfg).await {
            // The exit watcher may have changed the state meanwhile; keep that.
            let mut s = self.shared.lock().unwrap();
            if s.state.as_ref().is_some_and(NodeState::is_active) {
                s.state = Some(st);
            }
        } else if self.adopted() {
            // A taken-over node that stopped answering has gone away.
            self.set_state(NodeState::Failed {
                message: "The built-in node stopped. Start it again from the Node screen.".into(),
            });
        }
        self.state()
    }

    /// Wait until the node answers RPC normally.
    pub async fn wait_ready(&self, timeout: Duration) -> Result<(), NodeError> {
        let deadline = Instant::now() + timeout;
        loop {
            match self.refresh().await {
                NodeState::Running => return Ok(()),
                NodeState::Failed { message } => return Err(NodeError::Failed(message)),
                NodeState::Stopped | NodeState::Stopping => {
                    return Err(NodeError::Failed("The built-in node is not running.".into()))
                }
                NodeState::Starting { .. } => {}
            }
            if Instant::now() > deadline {
                return Err(NodeError::Timeout);
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }

    /// Shut the node down cleanly (RPC `stop`), waiting up to `timeout` before ending
    /// the process. A node that was taken over is asked to stop the same way.
    pub async fn stop(&self, timeout: Duration) {
        let cfg = match self.config() {
            Some(c) if self.state().is_active() => c,
            _ => return,
        };
        self.stopping.store(true, Ordering::SeqCst);
        self.set_state(NodeState::Stopping);
        let notified = self.exited.notified();
        if let Ok(c) = cfg.probe_client() {
            let _ = c.call::<serde_json::Value>("stop", serde_json::json!([])).await;
        }
        let adopted = self.adopted();
        let has_child = self.shared.lock().unwrap().kill.is_some();
        if has_child {
            if tokio::time::timeout(timeout, notified).await.is_err() {
                tracing::warn!("built-in node did not stop in time; ending it");
                if let Some(k) = self.shared.lock().unwrap().kill.take() {
                    let _ = k.send(());
                }
                let _ = tokio::time::timeout(Duration::from_secs(10), self.exited.notified()).await;
            }
        } else if adopted {
            // No process handle: wait until the RPC port goes quiet.
            let deadline = Instant::now() + timeout;
            while Instant::now() < deadline && probe(&cfg).await.is_some() {
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
        }
        let mut s = self.shared.lock().unwrap();
        s.state = Some(NodeState::Stopped);
        s.adopted = false;
        s.started = None;
    }

    /// Last lines the node printed to its error output (start-up errors).
    pub fn stderr_tail(&self) -> Vec<String> {
        self.shared.lock().unwrap().stderr.iter().cloned().collect()
    }
}

/// None: nothing answers (not up yet, or gone). Some(Running) or Some(Starting{..}).
async fn probe(cfg: &NodeConfig) -> Option<NodeState> {
    let client = cfg.probe_client().ok()?;
    match client.call::<serde_json::Value>("getblockchaininfo", serde_json::json!([])).await {
        Ok(_) => Some(NodeState::Running),
        // -28: warming up ("Loading block index...", "Verifying blocks...").
        Err(RpcError::Rpc { code: -28, message }) => Some(NodeState::Starting { message: plain_warmup(&message) }),
        Err(RpcError::Rpc { .. }) => Some(NodeState::Running),
        Err(_) => None,
    }
}

fn plain_warmup(msg: &str) -> String {
    let m = msg.trim().trim_end_matches('…').trim_end_matches("...");
    if m.is_empty() {
        "Starting the node".into()
    } else {
        m.to_string()
    }
}

/// Turn the node's last words into something a person can act on.
pub fn explain_exit(code: Option<i32>, stderr: &[String], log: &[String]) -> String {
    let all: Vec<&str> = stderr.iter().chain(log.iter()).map(String::as_str).collect();
    let has = |needle: &str| all.iter().any(|l| l.contains(needle));
    if has("Cannot obtain a lock on data directory") {
        return "Another copy of the built-in node is already using its data folder. Close other copies of the wallet, or restart the computer, then try again.".into();
    }
    if has("Disk space is too low") || has("Not enough disk space") || has("No space left on device") {
        return "There is not enough free disk space for the built-in node. Free some space, or keep fewer old blocks on the Node screen.".into();
    }
    if has("Unable to bind to") || has("Unable to start HTTP server") {
        return "The built-in node could not open its local RPC port. Another program may be using it; restarting the computer usually helps.".into();
    }
    if has("to go back to unpruned mode") {
        return "To keep all blocks again, the node has to rebuild its database. Choose Rebuild on the Node screen."
            .into();
    }
    if has("Corrupted block database") || has("restart with -reindex") || has("Error opening block database") {
        return "The built-in node's database is damaged. Choose Rebuild on the Node screen to repair it (this downloads the blocks again).".into();
    }
    if code == Some(0) {
        return "The built-in node was shut down outside the wallet. Start it again from the Node screen.".into();
    }
    let last = stderr.iter().rev().chain(log.iter().rev()).map(|l| without_timestamp(l.trim())).find(|l| !l.is_empty());
    match (last, code) {
        (Some(l), _) => format!("The built-in node stopped: {}", l.trim_start_matches("Error: ")),
        (None, Some(c)) => format!("The built-in node stopped unexpectedly (exit code {c})."),
        (None, None) => "The built-in node stopped unexpectedly.".into(),
    }
}

/// "2026-12-10T04:00:24Z Shutdown: done" -> "Shutdown: done"
fn without_timestamp(line: &str) -> &str {
    match line.split_once(' ') {
        Some((first, rest)) if first.len() >= 20 && first.ends_with('Z') && first.as_bytes()[4] == b'-' => rest.trim(),
        _ => line,
    }
}

/// The last `n` lines of a log file, reading only its end.
pub fn read_log_tail(path: &Path, n: usize) -> Vec<String> {
    const CHUNK: u64 = 64 * 1024;
    let Ok(mut f) = std::fs::File::open(path) else { return Vec::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(CHUNK);
    if f.seek(SeekFrom::Start(start)).is_err() {
        return Vec::new();
    }
    let mut buf = Vec::new();
    if f.read_to_end(&mut buf).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<&str> = text.lines().collect();
    if start > 0 && !lines.is_empty() {
        lines.remove(0); // probably cut in the middle
    }
    lines[lines.len().saturating_sub(n)..].iter().map(|s| s.to_string()).collect()
}

/// Bytes used by a folder and everything in it.
pub fn folder_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => folder_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(network: Network) -> NodeConfig {
        NodeConfig {
            binary: PathBuf::from("/opt/wallet/globalboostd"),
            datadir: PathBuf::from("/data/node"),
            network,
            prune_mib: DEFAULT_PRUNE_MIB,
            proxy: None,
            reindex: false,
        }
    }

    #[test]
    fn own_rpc_port_next_to_a_separate_core() {
        assert_eq!(bundled_rpc_port(Network::Mainnet), 28225);
        assert_eq!(bundled_rpc_port(Network::Regtest), 38443);
        for n in Network::ALL {
            assert_ne!(bundled_rpc_port(n), n.params().rpc_port);
            assert_ne!(bundled_rpc_port(n), n.params().p2p_port);
        }
        assert_eq!(cfg(Network::Mainnet).rpc_url(), "http://127.0.0.1:28225");
    }

    #[test]
    fn command_line() {
        let a = cfg(Network::Mainnet).args();
        assert!(a.contains(&"-datadir=/data/node".to_string()));
        assert!(a.contains(&"-rpcbind=127.0.0.1".to_string()));
        assert!(a.contains(&"-rpcallowip=127.0.0.1".to_string()));
        assert!(a.contains(&"-rpcport=28225".to_string()));
        assert!(a.contains(&"-listen=0".to_string()));
        assert!(a.contains(&"-prune=2048".to_string()));
        assert!(!a.iter().any(|x| x.starts_with("-proxy") || x == "-reindex" || x == "-testnet"));

        let mut c = cfg(Network::Regtest);
        c.prune_mib = 100; // below Core's minimum
        c.proxy = Some("127.0.0.1:49152".into());
        c.reindex = true;
        let a = c.args();
        assert!(a.contains(&"-regtest".to_string()));
        assert!(a.contains(&"-prune=550".to_string()));
        assert!(a.contains(&"-proxy=127.0.0.1:49152".to_string()));
        assert!(a.contains(&"-reindex".to_string()));

        c.prune_mib = 0;
        assert!(!c.args().iter().any(|x| x.starts_with("-prune")));
    }

    #[test]
    fn files_per_network() {
        assert_eq!(cfg(Network::Mainnet).cookie_path(), PathBuf::from("/data/node/.cookie"));
        assert_eq!(cfg(Network::Testnet).cookie_path(), PathBuf::from("/data/node/testnet3/.cookie"));
        assert_eq!(cfg(Network::Regtest).debug_log(), PathBuf::from("/data/node/regtest/debug.log"));
    }

    #[test]
    fn explains_common_failures() {
        let e = |s: &str| explain_exit(Some(1), &[s.to_string()], &[]);
        assert!(e("Error: Cannot obtain a lock on data directory /x. GlobalBoost Core is probably already running.")
            .contains("Another copy"));
        assert!(e("Error: Disk space is too low!").contains("disk space"));
        assert!(e("Error: Unable to bind to 127.0.0.1:28225 on this computer.").contains("RPC port"));
        assert!(e("Error: Prune mode is incompatible ... You need to rebuild the database using -reindex to go back to unpruned mode.").contains("Rebuild"));
        assert!(e("Error: Corrupted block database detected.").contains("damaged"));
        assert_eq!(e("Error: something new"), "The built-in node stopped: something new");
        assert_eq!(explain_exit(Some(3), &[], &[]), "The built-in node stopped unexpectedly (exit code 3).");
        assert!(explain_exit(Some(0), &[], &["2026-12-10T04:00:24Z Shutdown: done".into()])
            .contains("shut down outside the wallet"));
        assert_eq!(
            explain_exit(Some(1), &[], &["2026-12-10T04:00:24Z Something odd".into()]),
            "The built-in node stopped: Something odd"
        );
        // The debug log counts too.
        assert!(explain_exit(None, &[], &["2026-12-10T01:00:00Z Error: Disk space is too low!".into()])
            .contains("disk space"));
    }

    #[test]
    fn warmup_messages_read_plainly() {
        assert_eq!(plain_warmup("Loading block index…"), "Loading block index");
        assert_eq!(plain_warmup("Verifying blocks..."), "Verifying blocks");
        assert_eq!(plain_warmup(""), "Starting the node");
    }

    #[test]
    fn log_tail_reads_only_the_end() {
        let dir = std::env::temp_dir().join(format!("bsty-node-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("debug.log");
        let body: String = (0..20_000).map(|i| format!("line {i}\n")).collect();
        std::fs::write(&p, body).unwrap();
        let t = read_log_tail(&p, 3);
        assert_eq!(t, vec!["line 19997", "line 19998", "line 19999"]);
        assert!(read_log_tail(&dir.join("missing.log"), 3).is_empty());
        assert!(folder_size(&dir) > 100_000);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn missing_binary_is_reported_plainly() {
        let n = ManagedNode::new();
        let mut c = cfg(Network::Regtest);
        c.binary = PathBuf::from("/definitely/not/here/globalboostd");
        let e = n.start(c).await.unwrap_err();
        assert!(matches!(e, NodeError::NotIncluded));
        assert_eq!(n.state(), NodeState::Stopped);
    }
}
