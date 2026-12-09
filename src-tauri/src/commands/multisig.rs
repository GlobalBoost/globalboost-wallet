//! M-of-N multisig wallets built from output descriptors.
//!
//! The wallet itself holds no private keys: GlobalBoost Core watches the
//! descriptor, builds PSBTs, and each cosigner (hardware wallet, another GlobalBoost
//! wallet, Sparrow) signs. The receive/change descriptors use `sortedmulti`, so
//! the cosigner order never matters and every standard wallet derives the same addresses.

use crate::error::{AppError, AppResult};
use crate::state::AppState;
use bsty_chain::xpub::{normalize_path, normalize_xpub, valid_fingerprint};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::State;

/// BIP-341 "nothing up my sleeve" point: an internal key nobody can spend with,
/// so Taproot multisig can only be spent through the script path.
const NUMS_KEY: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

#[derive(Deserialize, Serialize, Clone)]
pub struct Cosigner {
    pub label: String,
    /// Master key fingerprint, 8 hex characters (e.g. from the device's export).
    pub fingerprint: String,
    /// Derivation path of the xpub, e.g. m/48'/0'/0'/2'
    pub path: String,
    pub xpub: String,
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MultisigScript {
    /// Native SegWit multisig (gb1q..., 62 characters). Recommended.
    Wsh,
    /// Wrapped SegWit (P2SH-P2WSH), for older cosigner software.
    ShWsh,
    /// Taproot script-path multisig (gb1p...). Needs cosigners that support it.
    Tr,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct MultisigSpec {
    pub name: String,
    pub threshold: u32,
    pub script: MultisigScript,
    pub cosigners: Vec<Cosigner>,
}

#[derive(Serialize)]
pub struct MultisigPreview {
    pub receive_descriptor: String,
    pub change_descriptor: String,
    pub first_addresses: Vec<String>,
    /// Text file in the common multisig set-up format accepted by Coldcard, Passport,
    /// Keystone, Sparrow and others. Every cosigner should import it.
    pub config_file: String,
}

fn build_descriptor(spec: &MultisigSpec, network: bsty_chain::Network, branch: u32) -> AppResult<String> {
    let n = spec.cosigners.len() as u32;
    if !(2..=15).contains(&n) {
        return Err(AppError::new("multisig_n", "A multisig wallet needs between 2 and 15 cosigners."));
    }
    if spec.threshold == 0 || spec.threshold > n {
        return Err(AppError::new(
            "multisig_m",
            format!("The number of signatures required must be between 1 and {n}."),
        ));
    }
    let mut keys = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (i, c) in spec.cosigners.iter().enumerate() {
        let who = if c.label.trim().is_empty() { format!("Cosigner {}", i + 1) } else { c.label.trim().to_string() };
        let fp = c.fingerprint.trim().to_lowercase();
        if !valid_fingerprint(&fp) {
            return Err(AppError::new(
                "fingerprint",
                format!("{who}: the fingerprint must be 8 characters (0-9, a-f)."),
            ));
        }
        let path = normalize_path(&c.path).map_err(|e| AppError::new("path", format!("{who}: {e}")))?;
        let xpub = normalize_xpub(&c.xpub, network).map_err(|e| AppError::new("xpub", format!("{who}: {e}")))?;
        if !seen.insert(xpub.clone()) {
            return Err(AppError::new("duplicate", format!("{who} uses the same key as another cosigner.")));
        }
        let origin = if path.is_empty() { fp } else { format!("{fp}/{path}") };
        keys.push(format!("[{origin}]{xpub}/{branch}/*"));
    }
    let list = keys.join(",");
    let m = spec.threshold;
    Ok(match spec.script {
        MultisigScript::Wsh => format!("wsh(sortedmulti({m},{list}))"),
        MultisigScript::ShWsh => format!("sh(wsh(sortedmulti({m},{list})))"),
        MultisigScript::Tr => format!("tr({NUMS_KEY},sortedmulti_a({m},{list}))"),
    })
}

fn config_file(spec: &MultisigSpec, network: bsty_chain::Network) -> String {
    let format = match spec.script {
        MultisigScript::Wsh => "P2WSH",
        MultisigScript::ShWsh => "P2SH-P2WSH",
        MultisigScript::Tr => "P2TR",
    };
    let mut s = format!(
        "# GlobalBoost (BSTY) multisig set-up file\n# Keep a copy with every backup. Without it, the wallet cannot be rebuilt.\nName: {}\nPolicy: {} of {}\nFormat: {format}\n",
        spec.name.trim(),
        spec.threshold,
        spec.cosigners.len()
    );
    for c in &spec.cosigners {
        let path = normalize_path(&c.path).unwrap_or_default().replace('h', "'");
        let xpub = normalize_xpub(&c.xpub, network).unwrap_or_else(|_| c.xpub.clone());
        s.push_str(&format!("\nDerivation: m/{path}\n{}: {xpub}\n", c.fingerprint.trim().to_uppercase()));
    }
    s
}

async fn with_checksum(state: &AppState, desc: &str) -> AppResult<String> {
    let info = state.node()?.get_descriptor_info(desc).await?;
    Ok(format!("{desc}#{}", info.checksum))
}

#[tauri::command]
pub async fn multisig_preview(state: State<'_, AppState>, spec: MultisigSpec) -> AppResult<MultisigPreview> {
    let network = state.network();
    let recv = with_checksum(&state, &build_descriptor(&spec, network, 0)?).await?;
    let change = with_checksum(&state, &build_descriptor(&spec, network, 1)?).await?;
    let first_addresses = state.node()?.derive_addresses(&recv, Some((0, 4))).await?;
    Ok(MultisigPreview {
        receive_descriptor: recv,
        change_descriptor: change,
        first_addresses,
        config_file: config_file(&spec, network),
    })
}

/// Create a watch-only multisig wallet in the node and import both descriptors.
/// `rescan`: look for past transactions from the genesis block (slow; only needed
/// when the multisig already received coins).
#[tauri::command]
pub async fn create_multisig_wallet(
    state: State<'_, AppState>,
    spec: MultisigSpec,
    rescan: bool,
) -> AppResult<MultisigPreview> {
    let preview = multisig_preview(state.clone(), spec.clone()).await?;
    let node = state.node()?;
    let name = spec.name.trim();
    if name.is_empty() || name.contains(['/', '\\']) {
        return Err(AppError::new("bad_name", "Give the multisig wallet a name without slashes."));
    }
    node.create_wallet(name, true, true, None, false).await?;
    let ts = if rescan { json!(0) } else { json!("now") };
    let w = node.for_wallet(name);
    let res = w
        .import_descriptors(vec![
            json!({"desc": preview.receive_descriptor, "active": true, "internal": false, "range": [0, 999], "timestamp": ts}),
            json!({"desc": preview.change_descriptor, "active": true, "internal": true, "range": [0, 999], "timestamp": ts}),
        ])
        .await?;
    if let Some(r) = res.iter().find(|r| !r.success) {
        return Err(AppError::new(
            "import_failed",
            format!("The node did not accept the descriptor: {}", r.error.clone().unwrap_or_default()),
        ));
    }
    crate::commands::wallet::open_wallet_inner(&state, name).await?;
    Ok(preview)
}

#[cfg(test)]
mod tests {
    use super::*;

    const XPUBS: [&str; 3] = [
        "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8",
        "xpub68Gmy5EdvgibQVfPdqkBBCHxA5htiqg55crXYuXoQRKfDBFA1WEjWgP6LHhwBZeNK1VTsfTFUHCdrfp1bgwQ9xv5ski8PX9rL2dZXvgGDnw",
        "xpub6ASuArnXKPbfEwhqN6e3mwBcDTgzisQN1wXN9BJcM47sSikHjJf3UFHKkNAWbWMiGj7Wf5uMash7SyYq527Hqck2AxYysAA7xmALppuCkwQ",
    ];

    fn spec(script: MultisigScript) -> MultisigSpec {
        MultisigSpec {
            name: "Family vault".into(),
            threshold: 2,
            script,
            cosigners: XPUBS
                .iter()
                .enumerate()
                .map(|(i, x)| Cosigner {
                    label: format!("Key {i}"),
                    fingerprint: format!("0000000{i}"),
                    path: "m/48'/0'/0'/2'".into(),
                    xpub: x.to_string(),
                })
                .collect(),
        }
    }

    #[test]
    fn builds_sortedmulti_descriptors() {
        let d = build_descriptor(&spec(MultisigScript::Wsh), bsty_chain::Network::Mainnet, 0).unwrap();
        assert!(d.starts_with("wsh(sortedmulti(2,[00000000/48h/0h/0h/2h]xpub661"));
        assert!(d.ends_with("/0/*))"));
        let t = build_descriptor(&spec(MultisigScript::Tr), bsty_chain::Network::Mainnet, 1).unwrap();
        assert!(t.starts_with(&format!("tr({NUMS_KEY},sortedmulti_a(2,")));
    }

    #[test]
    fn validates() {
        let mut s = spec(MultisigScript::Wsh);
        s.threshold = 4;
        assert!(build_descriptor(&s, bsty_chain::Network::Mainnet, 0).is_err());
        let mut s = spec(MultisigScript::Wsh);
        s.cosigners[1].xpub = s.cosigners[0].xpub.clone();
        assert!(build_descriptor(&s, bsty_chain::Network::Mainnet, 0).is_err());
        let mut s = spec(MultisigScript::Wsh);
        s.cosigners[0].fingerprint = "xyz".into();
        assert!(build_descriptor(&s, bsty_chain::Network::Mainnet, 0).is_err());
    }

    #[test]
    fn config_file_lists_every_key() {
        let c = config_file(&spec(MultisigScript::Wsh), bsty_chain::Network::Mainnet);
        assert!(c.contains("Policy: 2 of 3"));
        assert!(c.contains("Derivation: m/48'/0'/0'/2'"));
        assert_eq!(c.matches("xpub").count(), 3);
    }
}
