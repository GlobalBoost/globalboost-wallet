use crate::error::{AppError, AppResult};
use crate::labels::{ImportReport, LabelType};
use crate::state::AppState;
use tauri::State;

/// Set a label on a transaction ("tx", txid), an output ("output", "txid:vout"),
/// or an address ("addr", address; also stored in GlobalBoost Core).
#[tauri::command]
pub async fn set_label(state: State<'_, AppState>, kind: LabelType, reference: String, label: String) -> AppResult<()> {
    {
        let mut labels = state.labels.lock().unwrap();
        labels.set_label(kind, reference.trim(), &label).map_err(|e| AppError::new("label", e))?;
        labels.save()?;
    }
    if kind == LabelType::Addr {
        if let Ok(w) = state.wallet_rpc() {
            let _ = w.set_label(reference.trim(), label.trim()).await;
        }
    }
    Ok(())
}

/// All labels in BIP-329 JSONL, ready to save as a .jsonl file.
#[tauri::command]
pub fn export_labels(state: State<'_, AppState>) -> String {
    state.labels.lock().unwrap().export_string()
}

#[tauri::command]
pub async fn import_labels(state: State<'_, AppState>, text: String) -> AppResult<ImportReport> {
    let (report, addr_labels) = {
        let mut labels = state.labels.lock().unwrap();
        let report = labels.import_str(&text);
        labels.save()?;
        let addrs: Vec<(String, String)> = labels
            .all()
            .filter(|r| r.kind == LabelType::Addr)
            .filter_map(|r| Some((r.reference.clone(), r.label.clone()?)))
            .collect();
        (report, addrs)
    };
    if let Ok(w) = state.wallet_rpc() {
        for (addr, label) in addr_labels {
            let _ = w.set_label(&addr, &label).await;
        }
    }
    Ok(report)
}
