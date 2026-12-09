//! GlobalBoost Ordinals support.
//!
//! * [`client::OrdpoolClient`] reads the REST API of Ordpool GlobalBoost
//!   (GlobalBoost/ordpool-globalboost): inscriptions, owners, sat points, history,
//!   the live mempool and recommended fees. It works against the public instance
//!   (`https://ordpool.globalboost.ai`) or a self-hosted one, optionally over Tor.
//! * [`satflow`] applies ord's first-in-first-out rule to a transaction so the
//!   wallet can show, before signing, where every inscription in its inputs ends up.
//! * [`transfer`] plans a transaction that sends one inscription to a recipient
//!   with explicit input and output order, so the inscription cannot be lost to fees.

pub mod client;
pub mod satflow;
pub mod transfer;
pub mod types;

pub use client::{OrdpoolClient, OrdpoolError};
pub use types::*;
