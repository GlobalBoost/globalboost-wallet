//! Labels in the BIP-329 format (one JSON object per line), the same format Sparrow,
//! BlueWallet and others export. Address labels are also written to GlobalBoost
//! Core with `setlabel`; transaction, input and output labels live here only.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LabelType {
    Tx,
    Addr,
    Pubkey,
    Input,
    Output,
    Xpub,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LabelRecord {
    #[serde(rename = "type")]
    pub kind: LabelType,
    #[serde(rename = "ref")]
    pub reference: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    /// Outputs only: `false` means frozen (coin control).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spendable: Option<bool>,
}

#[derive(Debug, Default)]
pub struct LabelStore {
    path: Option<PathBuf>,
    records: BTreeMap<(LabelType, String), LabelRecord>,
}

#[derive(Debug, Serialize)]
pub struct ImportReport {
    pub imported: usize,
    pub skipped: usize,
}

fn valid_ref(kind: LabelType, r: &str) -> bool {
    let hex64 = |s: &str| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit());
    match kind {
        LabelType::Tx => hex64(r),
        LabelType::Input | LabelType::Output => {
            r.split_once(':').is_some_and(|(t, v)| hex64(t) && v.parse::<u32>().is_ok())
        }
        _ => !r.is_empty() && r.len() <= 200 && r.chars().all(|c| c.is_ascii_graphic()),
    }
}

impl LabelStore {
    pub fn open(path: &Path) -> LabelStore {
        let mut store = LabelStore { path: Some(path.to_path_buf()), records: BTreeMap::new() };
        if let Ok(text) = std::fs::read_to_string(path) {
            store.import_str(&text);
        }
        store
    }

    pub fn in_memory() -> LabelStore {
        LabelStore::default()
    }

    pub fn get(&self, kind: LabelType, reference: &str) -> Option<&LabelRecord> {
        self.records.get(&(kind, reference.to_string()))
    }

    pub fn label(&self, kind: LabelType, reference: &str) -> Option<String> {
        self.get(kind, reference).and_then(|r| r.label.clone())
    }

    /// Set or clear (`label` empty) a label.
    pub fn set_label(&mut self, kind: LabelType, reference: &str, label: &str) -> Result<(), String> {
        if !valid_ref(kind, reference) {
            return Err(format!("'{reference}' is not a valid reference for this label type"));
        }
        let label = label.trim();
        if label.chars().count() > 255 {
            return Err("Labels can be up to 255 characters.".into());
        }
        let key = (kind, reference.to_string());
        let entry = self.records.entry(key.clone()).or_insert(LabelRecord {
            kind,
            reference: reference.to_string(),
            label: None,
            origin: None,
            spendable: None,
        });
        entry.label = (!label.is_empty()).then(|| label.to_string());
        if entry.label.is_none() && entry.spendable.is_none() && entry.origin.is_none() {
            self.records.remove(&key);
        }
        Ok(())
    }

    pub fn set_spendable(&mut self, outpoint: &str, spendable: bool) -> Result<(), String> {
        if !valid_ref(LabelType::Output, outpoint) {
            return Err("bad outpoint".into());
        }
        let rec = self.records.entry((LabelType::Output, outpoint.to_string())).or_insert(LabelRecord {
            kind: LabelType::Output,
            reference: outpoint.to_string(),
            label: None,
            origin: None,
            spendable: None,
        });
        rec.spendable = if spendable { None } else { Some(false) };
        Ok(())
    }

    /// Merge BIP-329 JSONL. Invalid lines are skipped and counted.
    pub fn import_str(&mut self, text: &str) -> ImportReport {
        let (mut imported, mut skipped) = (0, 0);
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            match serde_json::from_str::<LabelRecord>(line) {
                Ok(r) if valid_ref(r.kind, &r.reference) => {
                    self.records.insert((r.kind, r.reference.clone()), r);
                    imported += 1;
                }
                _ => skipped += 1,
            }
        }
        ImportReport { imported, skipped }
    }

    pub fn export_string(&self) -> String {
        self.records.values().filter_map(|r| serde_json::to_string(r).ok()).map(|l| l + "\n").collect()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else { return Ok(()) };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("jsonl.tmp");
        std::fs::write(&tmp, self.export_string())?;
        std::fs::rename(tmp, path)
    }

    pub fn all(&self) -> impl Iterator<Item = &LabelRecord> {
        self.records.values()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TX: &str = "f91d0a8a78462bc59398f2c5d7a84fcff491c26ba54c4833478b202796c8aafd";

    #[test]
    fn bip329_round_trip() {
        let text = format!(
            "{{\"type\":\"tx\",\"ref\":\"{TX}\",\"label\":\"Rent\"}}\n\
             {{\"type\":\"output\",\"ref\":\"{TX}:1\",\"label\":\"Change\",\"spendable\":false}}\n\
             {{\"type\":\"addr\",\"ref\":\"YEttXw73ax47DKexuaa5CB4vSoPWYAcHZB\",\"label\":\"Savings\"}}\n\
             not json\n\
             {{\"type\":\"tx\",\"ref\":\"short\",\"label\":\"bad\"}}\n"
        );
        let mut s = LabelStore::in_memory();
        let r = s.import_str(&text);
        assert_eq!((r.imported, r.skipped), (3, 2));
        assert_eq!(s.label(LabelType::Tx, TX).as_deref(), Some("Rent"));
        assert_eq!(s.get(LabelType::Output, &format!("{TX}:1")).unwrap().spendable, Some(false));
        let out = s.export_string();
        let mut again = LabelStore::in_memory();
        assert_eq!(again.import_str(&out).imported, 3);
    }

    #[test]
    fn clearing_removes_record() {
        let mut s = LabelStore::in_memory();
        s.set_label(LabelType::Tx, TX, "Coffee").unwrap();
        s.set_label(LabelType::Tx, TX, "  ").unwrap();
        assert!(s.get(LabelType::Tx, TX).is_none());
        assert!(s.set_label(LabelType::Output, "nope", "x").is_err());
    }
}
