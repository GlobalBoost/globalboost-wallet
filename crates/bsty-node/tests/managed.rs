//! The node manager against a real globalboostd on regtest.
//!
//! GBW_GLOBALBOOSTD=/path/to/globalboostd cargo test -p bsty-node --test managed -- --nocapture
//!
//! Skips (passes) when GBW_GLOBALBOOSTD is not set. CI sets it in the regtest job.

use bsty_chain::Network;
use bsty_node::{ManagedNode, NodeConfig, NodeState};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;

fn binary() -> Option<PathBuf> {
    std::env::var_os("GBW_GLOBALBOOSTD").map(PathBuf::from)
}

#[tokio::test(flavor = "multi_thread")]
async fn start_mine_take_over_stop_and_notice_exits() {
    let Some(bin) = binary() else {
        eprintln!("GBW_GLOBALBOOSTD not set; skipping");
        return;
    };
    let datadir = std::env::temp_dir().join(format!("bsty-node-it-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&datadir);
    let cfg = NodeConfig {
        binary: bin,
        datadir: datadir.clone(),
        network: Network::Regtest,
        prune_mib: 0,
        proxy: None,
        reindex: false,
    };

    // Start and wait until it answers.
    let node = ManagedNode::new();
    node.start(cfg.clone()).await.expect("start");
    assert!(matches!(node.state(), NodeState::Starting { .. } | NodeState::Running));
    node.wait_ready(Duration::from_secs(90)).await.expect("ready");
    assert_eq!(node.state(), NodeState::Running);
    assert!(!node.adopted());
    let rpc = cfg.rpc_client().unwrap();
    let info: Value = rpc.call("getblockchaininfo", json!([])).await.unwrap();
    assert_eq!(info["chain"], "regtest");

    // Starting again with the same settings does nothing.
    node.start(cfg.clone()).await.unwrap();
    assert_eq!(node.state(), NodeState::Running);

    // A second manager (as after a wallet crash) takes over instead of starting a copy.
    let other = ManagedNode::new();
    other.start(cfg.clone()).await.unwrap();
    assert!(other.adopted());
    assert_eq!(other.refresh().await, NodeState::Running);

    // The built-in miner pays a wallet address while the wallet stays locked.
    let _: Value = rpc.call("createwallet", json!(["it", false, false, "pass-1234"])).await.unwrap();
    let w = rpc.for_wallet("it");
    let addr: String = w.wallet_call("getnewaddress", json!(["Mining", "bech32"])).await.unwrap();
    let _: Value = rpc.call("setgenerate", json!([true, 1, addr])).await.unwrap();
    let mut height = 0u64;
    for _ in 0..120 {
        height = rpc.call("getblockcount", json!([])).await.unwrap();
        if height >= 3 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let mining: Value = rpc.call("getmininginfo", json!([])).await.unwrap();
    let _: Value = rpc.call("setgenerate", json!([false])).await.unwrap();
    assert!(height >= 3, "mined {height} blocks");
    assert!(!mining["internalminer"]["codepath"].as_str().unwrap_or("").is_empty());
    eprintln!("mined {height} blocks with the {} code path", mining["internalminer"]["codepath"]);

    // Clean stop.
    node.stop(Duration::from_secs(60)).await;
    assert_eq!(node.state(), NodeState::Stopped);
    assert!(rpc.call::<Value>("getblockcount", json!([])).await.is_err());

    // Start again, then stop it behind the manager's back: reported as a failure.
    node.start(cfg.clone()).await.unwrap();
    node.wait_ready(Duration::from_secs(90)).await.unwrap();
    let _: Value = rpc.call("stop", json!([])).await.unwrap();
    for _ in 0..120 {
        if matches!(node.state(), NodeState::Failed { .. }) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    match node.state() {
        NodeState::Failed { message } => eprintln!("reported: {message}"),
        other => panic!("expected a failure report, got {other:?}"),
    }

    // And it starts again after that.
    node.start(cfg.clone()).await.unwrap();
    node.wait_ready(Duration::from_secs(90)).await.unwrap();
    let h2: u64 = rpc.call("getblockcount", json!([])).await.unwrap();
    assert!(h2 >= height);
    node.stop(Duration::from_secs(60)).await;
    let _ = std::fs::remove_dir_all(&datadir);
}
