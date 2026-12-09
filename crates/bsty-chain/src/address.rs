//! GlobalBoost address encoding: Base58Check for legacy and P2SH, bech32/bech32m
//! (`gb1...`) for SegWit v0 and Taproot.

use crate::params::{ChainParams, Network};
use bech32::{hrp::Hrp, segwit, Fe32};
use serde::{Serialize, Serializer};
use std::fmt;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AddressKind {
    /// Legacy pay-to-public-key-hash, starts with `Y` or `X` on mainnet.
    P2pkh,
    /// Pay-to-script-hash (wrapped SegWit or classic multisig).
    P2sh,
    /// Native SegWit v0 single key, `gb1q...` (42 chars).
    P2wpkh,
    /// Native SegWit v0 script, `gb1q...` (62 chars). Used for multisig.
    P2wsh,
    /// Taproot, `gb1p...`.
    P2tr,
    /// A future witness version this wallet does not interpret.
    WitnessUnknown { version: u8 },
}

impl AddressKind {
    /// Short label used in the UI.
    pub fn label(&self) -> &'static str {
        match self {
            AddressKind::P2pkh => "Legacy (P2PKH)",
            AddressKind::P2sh => "Script hash (P2SH)",
            AddressKind::P2wpkh => "Native SegWit (P2WPKH)",
            AddressKind::P2wsh => "SegWit script (P2WSH)",
            AddressKind::P2tr => "Taproot (P2TR)",
            AddressKind::WitnessUnknown { .. } => "Future witness version",
        }
    }

    /// Name GlobalBoost Core uses for `getnewaddress` address_type, where one exists.
    pub fn core_address_type(&self) -> Option<&'static str> {
        match self {
            AddressKind::P2pkh => Some("legacy"),
            AddressKind::P2sh => Some("p2sh-segwit"),
            AddressKind::P2wpkh => Some("bech32"),
            AddressKind::P2tr => Some("bech32m"),
            _ => None,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AddressError {
    #[error("this is not a valid GlobalBoost address")]
    Unrecognized,
    #[error("the address checksum does not match; check for a typing mistake")]
    BadChecksum,
    #[error("address version byte {0} is not used by GlobalBoost")]
    UnknownPrefix(u8),
    #[error("this address belongs to {found}, but the wallet is on {expected}")]
    WrongNetwork { expected: Network, found: Network },
    #[error("invalid SegWit/Taproot address: {0}")]
    Bech32(String),
    #[error("invalid witness program length {len} for version {version}")]
    WitnessProgram { version: u8, len: usize },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Address {
    pub network: Network,
    pub kind: AddressKind,
    /// 20-byte hash for P2PKH/P2SH, otherwise the witness program.
    pub payload: Vec<u8>,
}

impl Address {
    pub fn p2pkh(network: Network, pubkey_hash: [u8; 20]) -> Self {
        Address { network, kind: AddressKind::P2pkh, payload: pubkey_hash.to_vec() }
    }

    pub fn p2sh(network: Network, script_hash: [u8; 20]) -> Self {
        Address { network, kind: AddressKind::P2sh, payload: script_hash.to_vec() }
    }

    pub fn witness(network: Network, version: u8, program: &[u8]) -> Result<Self, AddressError> {
        let kind = match (version, program.len()) {
            (0, 20) => AddressKind::P2wpkh,
            (0, 32) => AddressKind::P2wsh,
            (1, 32) => AddressKind::P2tr,
            (0, len) => return Err(AddressError::WitnessProgram { version, len }),
            (1..=16, 2..=40) => AddressKind::WitnessUnknown { version },
            (v, len) => return Err(AddressError::WitnessProgram { version: v, len }),
        };
        Ok(Address { network, kind, payload: program.to_vec() })
    }

    /// Parse an address and require it to belong to `network`.
    pub fn parse(s: &str, network: Network) -> Result<Self, AddressError> {
        let addr = Self::parse_for(s.trim(), network.params())?;
        Ok(addr)
    }

    /// Parse an address for any GlobalBoost network. Testnet wins when prefixes are shared.
    pub fn parse_any(s: &str) -> Result<Self, AddressError> {
        let s = s.trim();
        let mut first_err = None;
        for n in [Network::Mainnet, Network::Testnet, Network::Regtest, Network::Signet] {
            match Self::parse_for(s, n.params()) {
                Ok(a) => return Ok(a),
                Err(e) => {
                    if first_err.is_none() && !matches!(e, AddressError::Unrecognized | AddressError::UnknownPrefix(_))
                    {
                        first_err = Some(e);
                    }
                }
            }
        }
        Err(first_err.unwrap_or(AddressError::Unrecognized))
    }

    fn parse_for(s: &str, p: &ChainParams) -> Result<Self, AddressError> {
        if s.is_empty() {
            return Err(AddressError::Unrecognized);
        }
        // bech32 / bech32m first: the separator "1" after the HRP is unambiguous.
        let lower = s.to_ascii_lowercase();
        if let Some(pos) = lower.rfind('1') {
            let hrp = &lower[..pos];
            if hrp == "gb" || hrp == "tb" || hrp == "gbrt" {
                if hrp != p.bech32_hrp {
                    let found = match hrp {
                        "gb" => Network::Mainnet,
                        "gbrt" => Network::Regtest,
                        _ => Network::Testnet,
                    };
                    return Err(AddressError::WrongNetwork { expected: p.network, found });
                }
                let (_hrp, version, program) = segwit::decode(s).map_err(|e| AddressError::Bech32(e.to_string()))?;
                return Address::witness(p.network, version.to_u8(), &program);
            }
        }
        let data = match bs58::decode(s).with_check(None).into_vec() {
            Ok(d) => d,
            Err(bs58::decode::Error::InvalidChecksum { .. }) => return Err(AddressError::BadChecksum),
            Err(_) => return Err(AddressError::Unrecognized),
        };
        if data.len() != 21 {
            return Err(AddressError::Unrecognized);
        }
        let mut hash = [0u8; 20];
        hash.copy_from_slice(&data[1..]);
        let version = data[0];
        if version == p.p2pkh_prefix {
            return Ok(Address::p2pkh(p.network, hash));
        }
        if version == p.p2sh_prefix {
            return Ok(Address::p2sh(p.network, hash));
        }
        // Give a helpful message when the address is for another GlobalBoost chain.
        for other in Network::ALL {
            let op = other.params();
            if other != p.network && (version == op.p2pkh_prefix || version == op.p2sh_prefix) {
                return Err(AddressError::WrongNetwork { expected: p.network, found: other });
            }
        }
        Err(AddressError::UnknownPrefix(version))
    }

    pub fn encode(&self) -> String {
        let p = self.network.params();
        match self.kind {
            AddressKind::P2pkh | AddressKind::P2sh => {
                let prefix = if self.kind == AddressKind::P2pkh { p.p2pkh_prefix } else { p.p2sh_prefix };
                let mut v = Vec::with_capacity(21);
                v.push(prefix);
                v.extend_from_slice(&self.payload);
                bs58::encode(v).with_check().into_string()
            }
            _ => {
                let hrp = Hrp::parse(p.bech32_hrp).expect("static hrp is valid");
                let version = Fe32::try_from(self.witness_version().unwrap_or(0)).expect("version 0..=16");
                segwit::encode(hrp, version, &self.payload).expect("program validated on construction")
            }
        }
    }

    pub fn witness_version(&self) -> Option<u8> {
        match self.kind {
            AddressKind::P2wpkh | AddressKind::P2wsh => Some(0),
            AddressKind::P2tr => Some(1),
            AddressKind::WitnessUnknown { version } => Some(version),
            _ => None,
        }
    }

    /// The output script this address pays to.
    pub fn script_pubkey(&self) -> Vec<u8> {
        match self.kind {
            AddressKind::P2pkh => {
                let mut s = vec![0x76, 0xa9, 0x14];
                s.extend_from_slice(&self.payload);
                s.extend_from_slice(&[0x88, 0xac]);
                s
            }
            AddressKind::P2sh => {
                let mut s = vec![0xa9, 0x14];
                s.extend_from_slice(&self.payload);
                s.push(0x87);
                s
            }
            _ => {
                let v = self.witness_version().unwrap_or(0);
                let op = if v == 0 { 0x00 } else { 0x50 + v };
                let mut s = vec![op, self.payload.len() as u8];
                s.extend_from_slice(&self.payload);
                s
            }
        }
    }

    /// Recognize a standard output script. Returns `None` for bare multisig, OP_RETURN, P2PK, etc.
    pub fn from_script(script: &[u8], network: Network) -> Option<Self> {
        match script {
            [0x76, 0xa9, 0x14, rest @ ..] if rest.len() == 22 && rest[20] == 0x88 && rest[21] == 0xac => {
                let mut h = [0u8; 20];
                h.copy_from_slice(&rest[..20]);
                Some(Address::p2pkh(network, h))
            }
            [0xa9, 0x14, rest @ ..] if rest.len() == 21 && rest[20] == 0x87 => {
                let mut h = [0u8; 20];
                h.copy_from_slice(&rest[..20]);
                Some(Address::p2sh(network, h))
            }
            [op, len, program @ ..]
                if (*op == 0x00 || (0x51..=0x60).contains(op)) && *len as usize == program.len() =>
            {
                let version = if *op == 0 { 0 } else { op - 0x50 };
                Address::witness(network, version, program).ok()
            }
            _ => None,
        }
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.encode())
    }
}

impl Serialize for Address {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.encode())
    }
}

/// Wallet Import Format helpers. GlobalBoost Core 25+ writes WIF with version byte
/// 0x80; GlobalBoost-Y 0.16 and 0.17 used 0xD0 / 0xCD. All encode the same secret.
pub mod wif {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DecodedWif {
        pub secret: [u8; 32],
        pub compressed: bool,
        pub version: u8,
        pub legacy: bool,
    }

    #[derive(Debug, Error, PartialEq, Eq)]
    pub enum WifError {
        #[error("not a valid private key (bad Base58Check)")]
        Encoding,
        #[error("unexpected private key length")]
        Length,
        #[error("private key version byte {0} is not a GlobalBoost format")]
        Version(u8),
    }

    pub fn decode(s: &str, network: Network) -> Result<DecodedWif, WifError> {
        let p = network.params();
        let data = bs58::decode(s.trim()).with_check(None).into_vec().map_err(|_| WifError::Encoding)?;
        let (version, body) = data.split_first().ok_or(WifError::Length)?;
        let compressed = match body.len() {
            32 => false,
            33 if body[32] == 0x01 => true,
            _ => return Err(WifError::Length),
        };
        let legacy = p.legacy_wif_prefixes.contains(version);
        if *version != p.wif_prefix && !legacy {
            return Err(WifError::Version(*version));
        }
        let mut secret = [0u8; 32];
        secret.copy_from_slice(&body[..32]);
        Ok(DecodedWif { secret, compressed, version: *version, legacy })
    }

    pub fn encode(secret: &[u8; 32], compressed: bool, network: Network) -> String {
        let mut v = Vec::with_capacity(34);
        v.push(network.params().wif_prefix);
        v.extend_from_slice(secret);
        if compressed {
            v.push(0x01);
        }
        bs58::encode(v).with_check().into_string()
    }

    /// Rewrite any supported WIF (including GlobalBoost-Y 0.16/0.17 keys) in the
    /// format GlobalBoost Core 25+ imports.
    pub fn normalize(s: &str, network: Network) -> Result<String, WifError> {
        let d = decode(s, network)?;
        Ok(encode(&d.secret, d.compressed, network))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(s: &str) -> Vec<u8> {
        hex::decode(s).unwrap()
    }

    // Vectors: scripts from Bitcoin Core's key_io_valid.json, re-encoded with
    // GlobalBoost prefixes by an independent Python implementation (see docs/TESTING.md).
    // Generated by tools/gen_vectors.py, which also reproduces the original Bitcoin vectors.
    const VECTORS: &[(&str, &str)] = &[
        ("YEttXw73ax47DKexuaa5CB4vSoPWYAcHZB", "76a914a31c06bd463e3923bc1aadbde48b16976c08071788ac"),
        ("y21tKDGXELrLAEGP1jV3EtqKn1WAGMgqpj", "a914373b819a068f32b7a6b38b6b38729647cfde01c287"),
        ("gb1qw508d6qejxtdg4y5r3zarvary0c5xw7k2j3wsu", "0014751e76e8199196d454941c45d1b3a323f1433bd6"),
        (
            "gb1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqjyrlsq",
            "5120a60869f0dbcf1dc659c9cecbaf8050135ea9e8cdc487053f1dc6880949dc684c",
        ),
    ];

    #[test]
    fn known_vectors_round_trip() {
        for (addr, script) in VECTORS {
            let a = Address::parse(addr, Network::Mainnet).unwrap_or_else(|e| panic!("{addr}: {e}"));
            assert_eq!(a.script_pubkey(), h(script), "{addr}");
            assert_eq!(a.encode(), *addr);
            let b = Address::from_script(&h(script), Network::Mainnet).unwrap();
            assert_eq!(b.encode(), *addr);
        }
    }

    #[test]
    fn legacy_addresses_start_with_x_or_y() {
        let low = Address::p2pkh(Network::Mainnet, [0u8; 20]).encode();
        let high = Address::p2pkh(Network::Mainnet, [0xffu8; 20]).encode();
        assert!(low.starts_with('X'), "{low}");
        assert!(high.starts_with('Y'), "{high}");
    }

    #[test]
    fn taproot_uses_bech32m_and_gb_hrp() {
        let a = Address::witness(Network::Mainnet, 1, &[7u8; 32]).unwrap();
        let s = a.encode();
        assert!(s.starts_with("gb1p"), "{s}");
        assert_eq!(Address::parse(&s, Network::Mainnet).unwrap(), a);
        assert_eq!(a.script_pubkey()[0], 0x51);
    }

    #[test]
    fn rejects_bitcoin_and_wrong_network() {
        assert!(Address::parse("1FsSia9rv4NeEwvJ2GvXrX7LyxYspbN2mo", Network::Mainnet).is_err());
        assert!(Address::parse("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4", Network::Mainnet).is_err());
        let t = Address::p2pkh(Network::Testnet, [1u8; 20]).encode();
        assert_eq!(
            Address::parse(&t, Network::Mainnet),
            Err(AddressError::WrongNetwork { expected: Network::Mainnet, found: Network::Testnet })
        );
        let rt = Address::witness(Network::Regtest, 0, &[3u8; 20]).unwrap().encode();
        assert!(rt.starts_with("gbrt1q"));
        assert!(matches!(Address::parse(&rt, Network::Mainnet), Err(AddressError::WrongNetwork { .. })));
    }

    #[test]
    fn detects_typos() {
        let mut s = VECTORS[0].0.to_string();
        s.replace_range(5..6, if &s[5..6] == "a" { "b" } else { "a" });
        assert_eq!(Address::parse(&s, Network::Mainnet), Err(AddressError::BadChecksum));
    }

    #[test]
    fn parse_any_finds_network() {
        assert_eq!(Address::parse_any(VECTORS[0].0).unwrap().network, Network::Mainnet);
    }

    #[test]
    fn wif_current_and_legacy() {
        let secret = [0x11u8; 32];
        let current = wif::encode(&secret, true, Network::Mainnet);
        assert!(current.starts_with('K') || current.starts_with('L'));
        // Same secret written by GlobalBoost-Y 0.17 (version 0xD0, compressed).
        let mut legacy = vec![0xD0];
        legacy.extend_from_slice(&secret);
        legacy.push(1);
        let legacy = bs58::encode(legacy).with_check().into_string();
        let d = wif::decode(&legacy, Network::Mainnet).unwrap();
        assert!(d.legacy && d.compressed);
        assert_eq!(wif::normalize(&legacy, Network::Mainnet).unwrap(), current);
        assert!(wif::decode(&current, Network::Testnet).is_err());
    }
}
