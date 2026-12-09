//! Extended public key helpers for multisig set-up.
//!
//! Hardware wallets and other wallets often export SLIP-132 variants (`Zpub` for
//! P2WSH multisig, `Ypub` for P2SH-P2WSH, `zpub`/`ypub` for single-sig). Output
//! descriptors use plain `xpub` (`tpub` on test networks), so these are converted
//! by swapping the 4-byte version; the key material is unchanged.

use crate::params::Network;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum XpubError {
    #[error("this does not look like an extended public key (xpub)")]
    Encoding,
    #[error("this is a private key (xprv). Never share it; use the xpub instead")]
    Private,
    #[error("this extended key is for a different network")]
    WrongNetwork,
}

const MAINNET_PUB: &[[u8; 4]] = &[
    [0x04, 0x88, 0xB2, 0x1E], // xpub
    [0x04, 0x9D, 0x7C, 0xB2], // ypub
    [0x04, 0xB2, 0x47, 0x46], // zpub
    [0x02, 0x95, 0xB4, 0x3F], // Ypub
    [0x02, 0xAA, 0x7E, 0xD3], // Zpub
];
const TESTNET_PUB: &[[u8; 4]] = &[
    [0x04, 0x35, 0x87, 0xCF], // tpub
    [0x04, 0x4A, 0x52, 0x62], // upub
    [0x04, 0x5F, 0x1C, 0xF6], // vpub
    [0x02, 0x42, 0x89, 0xEF], // Upub
    [0x02, 0x57, 0x54, 0x83], // Vpub
];
const PRIVATE: &[[u8; 4]] = &[
    [0x04, 0x88, 0xAD, 0xE4],
    [0x04, 0x9D, 0x78, 0x78],
    [0x04, 0xB2, 0x43, 0x0C],
    [0x02, 0x95, 0xB0, 0x05],
    [0x02, 0xAA, 0x7A, 0x99],
    [0x04, 0x35, 0x83, 0x94],
    [0x04, 0x5F, 0x18, 0xBC],
];

/// Convert any supported extended public key to the `xpub`/`tpub` form GlobalBoost Core expects.
pub fn normalize_xpub(s: &str, network: Network) -> Result<String, XpubError> {
    let mut data = bs58::decode(s.trim()).with_check(None).into_vec().map_err(|_| XpubError::Encoding)?;
    if data.len() != 78 {
        return Err(XpubError::Encoding);
    }
    let version: [u8; 4] = data[..4].try_into().unwrap();
    if PRIVATE.contains(&version) {
        return Err(XpubError::Private);
    }
    let (accepted, target) = match network {
        Network::Mainnet => (MAINNET_PUB, network.params().xpub_version),
        _ => (TESTNET_PUB, network.params().xpub_version),
    };
    if !accepted.contains(&version) {
        let other = if network == Network::Mainnet { TESTNET_PUB } else { MAINNET_PUB };
        return Err(if other.contains(&version) { XpubError::WrongNetwork } else { XpubError::Encoding });
    }
    data[..4].copy_from_slice(&target);
    Ok(bs58::encode(data).with_check().into_string())
}

/// Normalize a key origin path: `m/48'/0'/0'/2'` -> `48h/0h/0h/2h`.
pub fn normalize_path(path: &str) -> Result<String, String> {
    let p = path.trim().trim_start_matches('m').trim_start_matches('/');
    if p.is_empty() {
        return Ok(String::new());
    }
    let mut out = Vec::new();
    for part in p.split('/') {
        let (num, hardened) = match part.strip_suffix(['\'', 'h', 'H']) {
            Some(n) => (n, true),
            None => (part, false),
        };
        let n: u32 = num.parse().map_err(|_| format!("'{part}' is not a valid derivation step"))?;
        if n >= 0x8000_0000 {
            return Err(format!("'{part}' is out of range"));
        }
        out.push(if hardened { format!("{n}h") } else { n.to_string() });
    }
    Ok(out.join("/"))
}

pub fn valid_fingerprint(fp: &str) -> bool {
    fp.len() == 8 && fp.chars().all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    // BIP-32 test vector 1, chain m.
    const XPUB: &str = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";

    fn with_version(v: [u8; 4]) -> String {
        let mut d = bs58::decode(XPUB).with_check(None).into_vec().unwrap();
        d[..4].copy_from_slice(&v);
        bs58::encode(d).with_check().into_string()
    }

    #[test]
    fn converts_slip132() {
        let zpub = with_version([0x02, 0xAA, 0x7E, 0xD3]);
        assert!(zpub.starts_with("Zpub"));
        assert_eq!(normalize_xpub(&zpub, Network::Mainnet).unwrap(), XPUB);
        assert_eq!(normalize_xpub(XPUB, Network::Mainnet).unwrap(), XPUB);
    }

    #[test]
    fn rejects_private_and_wrong_network() {
        assert_eq!(normalize_xpub(&with_version([0x04, 0x88, 0xAD, 0xE4]), Network::Mainnet), Err(XpubError::Private));
        assert_eq!(normalize_xpub(XPUB, Network::Testnet), Err(XpubError::WrongNetwork));
        assert!(normalize_xpub(&with_version([0x04, 0x35, 0x87, 0xCF]), Network::Testnet).unwrap().starts_with("tpub"));
        assert_eq!(normalize_xpub("hello", Network::Mainnet), Err(XpubError::Encoding));
    }

    #[test]
    fn paths() {
        assert_eq!(normalize_path("m/48'/0'/0'/2'").unwrap(), "48h/0h/0h/2h");
        assert_eq!(normalize_path("48h/0h/0h/2h").unwrap(), "48h/0h/0h/2h");
        assert!(normalize_path("m/48'/x").is_err());
        assert!(valid_fingerprint("73c5da0a") && !valid_fingerprint("73c5da0"));
    }
}
