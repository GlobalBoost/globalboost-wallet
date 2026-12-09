//! `globalboost:` payment URIs (BIP-21 style), as produced by GlobalBoost Core's
//! receive dialog. SegWit addresses are upper-cased to make QR codes smaller.

use crate::address::{Address, AddressError};
use crate::amount::{Amount, AmountError};
use crate::params::Network;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PaymentUri {
    pub address: String,
    pub amount: Option<Amount>,
    pub label: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum UriError {
    #[error("payment links start with 'globalboost:'")]
    Scheme,
    #[error(transparent)]
    Address(#[from] AddressError),
    #[error(transparent)]
    Amount(#[from] AmountError),
    #[error("this payment link has a required parameter the wallet does not understand: {0}")]
    UnknownRequired(String),
}

impl PaymentUri {
    pub fn parse(s: &str, network: Network) -> Result<PaymentUri, UriError> {
        let s = s.trim();
        let scheme = network.params().uri_scheme;
        let rest = match s.split_once(':') {
            Some((sch, rest)) if sch.eq_ignore_ascii_case(scheme) => rest,
            _ => return Err(UriError::Scheme),
        };
        let (addr, query) = rest.split_once('?').unwrap_or((rest, ""));
        let parsed = Address::parse(addr, network)?;
        let mut uri = PaymentUri { address: parsed.encode(), ..Default::default() };
        for (k, v) in url::form_urlencoded::parse(query.as_bytes()) {
            match k.as_ref() {
                "amount" => uri.amount = Some(Amount::parse_coins(&v)?),
                "label" => uri.label = Some(v.into_owned()),
                "message" => uri.message = Some(v.into_owned()),
                other if other.starts_with("req-") => return Err(UriError::UnknownRequired(other.to_string())),
                _ => {}
            }
        }
        Ok(uri)
    }

    pub fn to_uri(&self, network: Network) -> String {
        let scheme = network.params().uri_scheme;
        let is_bech = self.address.to_ascii_lowercase().starts_with(network.params().bech32_hrp);
        let addr = if is_bech { self.address.to_ascii_uppercase() } else { self.address.clone() };
        let mut q = url::form_urlencoded::Serializer::new(String::new());
        if let Some(a) = self.amount {
            q.append_pair("amount", &a.format_coins(0, false));
        }
        if let Some(l) = &self.label {
            q.append_pair("label", l);
        }
        if let Some(m) = &self.message {
            q.append_pair("message", m);
        }
        let q = q.finish();
        if q.is_empty() {
            format!("{scheme}:{addr}")
        } else {
            format!("{scheme}:{addr}?{q}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let u = PaymentUri {
            address: "gb1qw508d6qejxtdg4y5r3zarvary0c5xw7k2j3wsu".into(),
            amount: Some(Amount(150_000_000)),
            label: Some("Coffee & cake".into()),
            message: None,
        };
        let s = u.to_uri(Network::Mainnet);
        assert!(s.starts_with("globalboost:GB1Q"));
        assert!(s.contains("amount=1.5"));
        let back = PaymentUri::parse(&s, Network::Mainnet).unwrap();
        assert_eq!(back, u);
    }

    #[test]
    fn rejects_unknown_required() {
        let e = PaymentUri::parse("globalboost:YEttXw73ax47DKexuaa5CB4vSoPWYAcHZB?req-foo=1", Network::Mainnet);
        assert!(matches!(e, Err(UriError::UnknownRequired(_))));
        assert_eq!(PaymentUri::parse("bitcoin:abc", Network::Mainnet), Err(UriError::Scheme));
    }
}
