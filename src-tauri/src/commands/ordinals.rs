//! Ordinals: browse inscriptions and the live mempool through Ordpool GlobalBoost,
//! find the inscriptions this wallet holds, protect them from accidental spending,
//! and send them with an explicitly laid out transaction.

use crate::commands::psbt::{analyze, PsbtView};
use crate::commands::wallet::collect_utxos;
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use bsty_chain::{Address, AddressKind};
use bsty_ordinals::transfer::{self, Candidate, ScriptKind, TransferPlan, TransferRequest};
use bsty_ordinals::{
    InscriptionCard, InscriptionDetail, InscriptionsPage, MempoolSummary, MempoolTx, OrdpoolClient, Transfer,
};
use bsty_rpc::{OutPoint, Recipient};
use serde::Serialize;
use std::collections::BTreeSet;
use tauri::State;

pub fn ord_client(state: &AppState) -> AppResult<OrdpoolClient> {
    let s = state.settings();
    if !s.ordinals.enabled {
        return Err(AppError::new("ordinals_off", "Ordinals features are turned off in Settings."));
    }
    let proxy = state.proxy()?;
    Ok(OrdpoolClient::new(&s.ordinals.server_url, proxy.as_deref())?)
}

#[tauri::command]
pub async fn ord_inscriptions(
    state: State<'_, AppState>,
    page: u32,
    kind: Option<String>,
) -> AppResult<InscriptionsPage> {
    Ok(ord_client(&state)?.inscriptions(page, 48, kind.as_deref().filter(|k| !k.is_empty())).await?)
}

#[tauri::command]
pub async fn ord_inscription(state: State<'_, AppState>, id: String) -> AppResult<InscriptionDetail> {
    Ok(ord_client(&state)?.inscription(id.trim()).await?)
}

#[tauri::command]
pub async fn ord_transfers(state: State<'_, AppState>, id: String) -> AppResult<Vec<Transfer>> {
    Ok(ord_client(&state)?.transfers(id.trim()).await?)
}

#[derive(Serialize)]
pub struct MempoolView {
    pub summary: MempoolSummary,
    pub recent: Vec<MempoolTx>,
    pub server: String,
}

#[tauri::command]
pub async fn ord_mempool(state: State<'_, AppState>) -> AppResult<MempoolView> {
    let c = ord_client(&state)?;
    let (summary, recent) = (c.mempool().await?, c.mempool_recent().await.unwrap_or_default());
    Ok(MempoolView { summary, recent, server: c.base_url().to_string() })
}

#[derive(Serialize)]
pub struct WalletInscriptions {
    pub inscriptions: Vec<InscriptionCard>,
    pub protected_now: usize,
    pub addresses_checked: usize,
}

/// Look up inscriptions on every address that currently holds coins in this wallet.
/// When protection is on, their outputs are frozen so ordinary sends cannot spend them.
#[tauri::command]
pub async fn ord_wallet_inscriptions(state: State<'_, AppState>) -> AppResult<WalletInscriptions> {
    let client = ord_client(&state)?;
    let utxos = collect_utxos(&state).await?;
    let addresses: BTreeSet<String> = utxos.iter().filter_map(|u| u.address.clone()).collect();
    let mut found = Vec::new();
    for a in &addresses {
        match client.address_inscriptions(a).await {
            Ok(list) => found.extend(list),
            Err(bsty_ordinals::OrdpoolError::NotFound) => {}
            Err(e) => return Err(e.into()),
        }
    }
    // Keep only inscriptions that sit on an output we still own.
    let owned: BTreeSet<String> = utxos.iter().map(|u| u.outpoint.clone()).collect();
    found.retain(|c| c.satpoint().is_some_and(|sp| owned.contains(&format!("{}:{}", sp.txid, sp.vout))));
    found.sort_by_key(|i| std::cmp::Reverse(i.number));
    found.dedup_by(|a, b| a.id == b.id);

    let mut protected_now = 0;
    if state.settings().ordinals.protect_inscriptions {
        let to_lock: Vec<OutPoint> = found
            .iter()
            .filter_map(|c| c.satpoint())
            .filter(|sp| !utxos.iter().any(|u| u.txid == sp.txid && u.vout == sp.vout && u.frozen))
            .map(|sp| OutPoint { txid: sp.txid, vout: sp.vout })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if !to_lock.is_empty() {
            state.wallet_rpc()?.lock_unspent(false, &to_lock, true).await?;
            let mut labels = state.labels.lock().unwrap();
            for o in &to_lock {
                let _ = labels.set_spendable(&format!("{}:{}", o.txid, o.vout), false);
            }
            labels.save()?;
            protected_now = to_lock.len();
        }
    }
    *state.wallet_inscriptions.write().unwrap() = found.clone();
    Ok(WalletInscriptions { inscriptions: found, protected_now, addresses_checked: addresses.len() })
}

fn script_kind(addr: &Address) -> ScriptKind {
    match addr.kind {
        AddressKind::P2pkh => ScriptKind::P2pkh,
        AddressKind::P2sh => ScriptKind::P2shP2wpkh,
        AddressKind::P2wpkh => ScriptKind::P2wpkh,
        AddressKind::P2wsh => ScriptKind::P2wsh,
        AddressKind::P2tr | AddressKind::WitnessUnknown { .. } => ScriptKind::P2tr,
    }
}

/// Work out inputs, outputs and fee for sending one inscription. Nothing is signed.
#[tauri::command]
pub async fn ord_plan_transfer(
    state: State<'_, AppState>,
    inscription_id: String,
    recipient: String,
    fee_rate: f64,
    postage: Option<u64>,
) -> AppResult<TransferPlan> {
    let network = state.network();
    let to = Address::parse(&recipient, network)?;
    let cards = state.wallet_inscriptions.read().unwrap().clone();
    let card = cards.iter().find(|c| c.id == inscription_id).ok_or_else(|| {
        AppError::new(
            "not_owned",
            "This wallet does not hold that inscription. Refresh your inscriptions and try again.",
        )
    })?;
    let sp = card.satpoint().ok_or_else(|| AppError::new("lost", "This inscription has no location."))?;
    let utxos = collect_utxos(&state).await?;
    let inscribed: BTreeSet<String> =
        cards.iter().filter_map(|c| c.satpoint()).map(|s| format!("{}:{}", s.txid, s.vout)).collect();
    let to_candidate = |u: &crate::commands::wallet::UtxoView| -> Option<Candidate> {
        let addr = Address::parse(u.address.as_deref()?, network).ok()?;
        Some(Candidate {
            txid: u.txid.clone(),
            vout: u.vout,
            value: u.amount.to_sat() as u64,
            kind: script_kind(&addr),
            inscribed: inscribed.contains(&u.outpoint),
        })
    };
    let ins_utxo = utxos
        .iter()
        .find(|u| u.txid == sp.txid && u.vout == sp.vout)
        .and_then(to_candidate)
        .ok_or_else(|| AppError::new("not_owned", "The output holding this inscription is not in this wallet."))?;
    let funding: Vec<Candidate> =
        utxos.iter().filter(|u| !u.frozen && u.confirmations > 0 && u.spendable).filter_map(to_candidate).collect();
    // Change and padding go to a fresh Taproot address in this wallet.
    let change = state.wallet_rpc()?.get_new_address("Inscription change", "bech32m").await?;
    let req = TransferRequest {
        inscription_utxo: ins_utxo,
        offset: sp.offset,
        recipient: to.encode(),
        recipient_kind: script_kind(&to),
        change_address: change,
        change_kind: ScriptKind::P2tr,
        postage: postage.unwrap_or(transfer::DEFAULT_POSTAGE),
        fee_rate_sat_vb: fee_rate,
        funding,
    };
    Ok(transfer::plan(&req)?)
}

/// Turn a plan into a PSBT with the exact input and output order, add the wallet's
/// UTXO data (without signing) and return the full review.
#[tauri::command]
pub async fn ord_build_transfer(state: State<'_, AppState>, plan: TransferPlan) -> AppResult<PsbtView> {
    let node = state.node()?;
    let inputs: Vec<OutPoint> = plan.inputs.iter().map(|c| OutPoint { txid: c.txid.clone(), vout: c.vout }).collect();
    let outputs: Vec<Recipient> = plan
        .outputs
        .iter()
        .map(|o| Recipient { address: o.address.clone(), amount: bsty_chain::Amount::from_sat(o.value as i64) })
        .collect();
    let psbt = node.create_psbt(&inputs, &outputs, 0, true).await?;
    let filled = state.wallet_rpc()?.wallet_process_psbt(&psbt, false).await?;
    let view = analyze(&state, &filled.psbt).await?;
    // Re-check on the real PSBT: the inscription must reach the recipient output.
    let ok = view.inscription_flows.iter().any(|f| f.output_index == Some(plan.recipient_index) && f.from_input == 0);
    if !ok {
        return Err(AppError::new(
            "flow_check",
            "Safety check failed: the inscription would not reach the recipient. Nothing was signed.",
        ));
    }
    Ok(view)
}
