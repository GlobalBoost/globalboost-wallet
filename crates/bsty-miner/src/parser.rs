//! Parser for bsty-miner's console output. The formats below are copied from the
//! bsty-miner README ("Output" section), for example:
//!
//! ```text
//! [19:18:44] Hash code path: avx512vl (x86-64 AVX-512VL rotates), SHA-256: SHA-NI, self-test passed
//! [19:18:44] Connected to stratum+tcp://127.0.0.1:39333
//! [19:18:52] accepted: 3/3 (100.00%), share diff 0.08 (pool 0.05), 2.10 kH/s
//! [19:19:04] Hashrate 1.87 kH/s (1m), 1.87 kH/s (15m) | shares 11/11 accepted, 1 stale | efficiency 91.7% | ...
//! ```

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MinerEvent {
    CodePath {
        path: String,
        sha256: String,
        selftest_passed: bool,
    },
    Connected {
        url: String,
    },
    Disconnected,
    Authorized {
        user: String,
    },
    NewJob {
        height: Option<u64>,
    },
    Share {
        accepted: bool,
        accepted_total: u64,
        submitted_total: u64,
        hashrate: Option<f64>,
        block_candidate: bool,
    },
    Summary {
        hashrate_1m: f64,
        hashrate_15m: Option<f64>,
        accepted: u64,
        submitted: u64,
        stale: u64,
        efficiency: Option<f64>,
    },
    Error {
        message: String,
    },
}

/// Rolling state assembled from events.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct PoolStats {
    pub connected: bool,
    pub pool_url: Option<String>,
    pub user: Option<String>,
    pub code_path: Option<String>,
    pub sha256: Option<String>,
    /// Hashes per second.
    pub hashrate: f64,
    pub hashrate_15m: Option<f64>,
    pub accepted: u64,
    pub submitted: u64,
    pub stale: u64,
    pub efficiency: Option<f64>,
    pub block_candidates: u64,
    pub last_error: Option<String>,
    pub height: Option<u64>,
}

impl PoolStats {
    pub fn apply(&mut self, e: &MinerEvent) {
        match e {
            MinerEvent::CodePath { path, sha256, .. } => {
                self.code_path = Some(path.clone());
                self.sha256 = Some(sha256.clone());
            }
            MinerEvent::Connected { url } => {
                self.connected = true;
                self.pool_url = Some(url.clone());
                self.last_error = None;
            }
            MinerEvent::Disconnected => self.connected = false,
            MinerEvent::Authorized { user } => self.user = Some(user.clone()),
            MinerEvent::NewJob { height } => {
                if height.is_some() {
                    self.height = *height;
                }
            }
            MinerEvent::Share { accepted_total, submitted_total, hashrate, block_candidate, .. } => {
                self.accepted = *accepted_total;
                self.submitted = *submitted_total;
                if let Some(h) = hashrate {
                    self.hashrate = *h;
                }
                if *block_candidate {
                    self.block_candidates += 1;
                }
            }
            MinerEvent::Summary { hashrate_1m, hashrate_15m, accepted, submitted, stale, efficiency } => {
                self.hashrate = *hashrate_1m;
                self.hashrate_15m = *hashrate_15m;
                self.accepted = *accepted;
                self.submitted = *submitted;
                self.stale = *stale;
                self.efficiency = *efficiency;
            }
            MinerEvent::Error { message } => self.last_error = Some(message.clone()),
        }
    }
}

/// "2.10 kH/s" -> 2100.0. Accepts H/s, kH/s, MH/s, GH/s.
pub fn parse_hashrate(s: &str) -> Option<f64> {
    let s = s.trim();
    let (num, unit) = s.split_once(char::is_whitespace)?;
    let v: f64 = num.trim().parse().ok()?;
    let mult = match unit.trim().trim_end_matches(',') {
        "H/s" => 1.0,
        "kH/s" | "KH/s" => 1e3,
        "MH/s" => 1e6,
        "GH/s" => 1e9,
        _ => return None,
    };
    Some(v * mult)
}

fn strip_timestamp(line: &str) -> &str {
    let t = line.trim();
    if t.starts_with('[') {
        if let Some(end) = t.find(']') {
            return t[end + 1..].trim();
        }
    }
    t
}

/// "3/3" -> (3, 3)
fn ratio(s: &str) -> Option<(u64, u64)> {
    let (a, b) = s.trim().split_once('/')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

pub fn parse_line(line: &str) -> Option<MinerEvent> {
    let l = strip_timestamp(line);
    if let Some(rest) = l.strip_prefix("Hash code path:") {
        // "avx512vl (x86-64 ...), SHA-256: SHA-NI, self-test passed"
        let path = rest.split_whitespace().next().unwrap_or("").trim_end_matches(',').to_string();
        let sha256 = rest
            .split("SHA-256:")
            .nth(1)
            .and_then(|s| s.split(',').next())
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        return Some(MinerEvent::CodePath { path, sha256, selftest_passed: rest.contains("self-test passed") });
    }
    if let Some(url) = l.strip_prefix("Connected to ") {
        return Some(MinerEvent::Connected { url: url.trim().to_string() });
    }
    if l.contains("connection closed") || l.starts_with("Disconnected") {
        return Some(MinerEvent::Disconnected);
    }
    if let Some(user) = l.strip_prefix("Authorized as ") {
        return Some(MinerEvent::Authorized { user: user.trim().to_string() });
    }
    if let Some(rest) = l.strip_prefix("New job") {
        let height = rest
            .split("block ")
            .nth(1)
            .and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next())
            .and_then(|n| n.parse().ok());
        return Some(MinerEvent::NewJob { height });
    }
    for (prefix, accepted) in [("accepted:", true), ("rejected:", false)] {
        if let Some(rest) = l.strip_prefix(prefix) {
            let mut parts = rest.split(',');
            let first = parts.next().unwrap_or("");
            let (acc, sub) = ratio(first.split('(').next().unwrap_or("")).unwrap_or((0, 0));
            let hashrate = rest.split(',').find_map(|p| parse_hashrate(p.split("BLOCK").next().unwrap_or(p)));
            return Some(MinerEvent::Share {
                accepted,
                accepted_total: acc,
                submitted_total: sub,
                hashrate,
                block_candidate: rest.contains("BLOCK CANDIDATE"),
            });
        }
    }
    if let Some(rest) = l.strip_prefix("Hashrate ") {
        let sections: Vec<&str> = rest.split('|').map(str::trim).collect();
        let rates: Vec<f64> = sections
            .first()
            .map(|s| s.split(',').filter_map(|p| parse_hashrate(p.split('(').next().unwrap_or(""))).collect())
            .unwrap_or_default();
        let (mut accepted, mut submitted, mut stale, mut efficiency) = (0, 0, 0, None);
        for s in &sections[1..] {
            if let Some(r) = s.strip_prefix("shares ") {
                if let Some((a, b)) = ratio(r.split_whitespace().next().unwrap_or("")) {
                    accepted = a;
                    submitted = b;
                }
                stale = r
                    .split(',')
                    .find(|p| p.contains("stale"))
                    .and_then(|p| p.split_whitespace().next())
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0);
            } else if let Some(e) = s.strip_prefix("efficiency ") {
                efficiency = e.trim_end_matches('%').trim().parse().ok();
            }
        }
        return Some(MinerEvent::Summary {
            hashrate_1m: rates.first().copied().unwrap_or(0.0),
            hashrate_15m: rates.get(1).copied(),
            accepted,
            submitted,
            stale,
            efficiency,
        });
    }
    let lower = l.to_ascii_lowercase();
    if lower.contains("error") || lower.contains("failed") || lower.contains("refus") {
        return Some(MinerEvent::Error { message: l.to_string() });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // Lines copied verbatim from the bsty-miner README.
    const SAMPLE: &str = "\
[19:18:44] Hash code path: avx512vl (x86-64 AVX-512VL rotates), SHA-256: SHA-NI, self-test passed
[19:18:44] 2 mining threads, CPUs: 0,1, priority 0
[19:18:44] Connected to stratum+tcp://127.0.0.1:39333
[19:18:44] Authorized as SbstyTestAddress.rig1
[19:18:44] Stratum difficulty set to 0.05
[19:18:44] New job 1: block 1500001, diff 0.05 (clean)
[19:18:52] accepted: 3/3 (100.00%), share diff 0.08 (pool 0.05), 2.10 kH/s
[19:18:55] Stratum connection closed by pool
[19:18:57] Connected to stratum+tcp://127.0.0.1:39333
[19:19:01] accepted: 9/9 (100.00%), share diff 4.246 (pool 0.05), 1.83 kH/s  BLOCK CANDIDATE
[19:19:04] Hashrate 1.87 kH/s (1m), 1.87 kH/s (15m) | shares 11/11 accepted, 1 stale | efficiency 91.7% | pool-side est. 1.80 kH/s | up 0m20s";

    #[test]
    fn parses_readme_output() {
        let mut stats = PoolStats::default();
        for line in SAMPLE.lines() {
            if let Some(e) = parse_line(line) {
                stats.apply(&e);
            }
        }
        assert!(stats.connected);
        assert_eq!(stats.code_path.as_deref(), Some("avx512vl"));
        assert_eq!(stats.sha256.as_deref(), Some("SHA-NI"));
        assert_eq!(stats.user.as_deref(), Some("SbstyTestAddress.rig1"));
        assert_eq!(stats.height, Some(1_500_001));
        assert_eq!(stats.block_candidates, 1);
        assert_eq!((stats.accepted, stats.submitted, stats.stale), (11, 11, 1));
        assert!((stats.hashrate - 1870.0).abs() < 1e-6);
        assert_eq!(stats.efficiency, Some(91.7));
    }

    #[test]
    fn share_line() {
        let e = parse_line("[19:18:52] accepted: 3/3 (100.00%), share diff 0.08 (pool 0.05), 2.10 kH/s").unwrap();
        assert_eq!(
            e,
            MinerEvent::Share {
                accepted: true,
                accepted_total: 3,
                submitted_total: 3,
                hashrate: Some(2100.0),
                block_candidate: false
            }
        );
    }

    #[test]
    fn hashrate_units() {
        assert_eq!(parse_hashrate("950 H/s"), Some(950.0));
        assert_eq!(parse_hashrate("1.5 MH/s"), Some(1_500_000.0));
        assert_eq!(parse_hashrate("fast"), None);
    }

    #[test]
    fn ignores_noise() {
        assert_eq!(parse_line("[19:18:44] 2 mining threads, CPUs: 0,1, priority 0"), None);
    }
}
