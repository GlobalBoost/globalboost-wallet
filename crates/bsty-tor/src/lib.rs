//! Tor support.
//!
//! The wallet never opens a direct internet connection while Tor is on. Every
//! outgoing request (remote node RPC, Ordpool API, Electrum, pool lookups) goes
//! through a SOCKS5 proxy:
//!
//! * **Built-in** (feature `embedded`): an Arti Tor client runs inside the app and
//!   [`socks::SocksBridge`] exposes it on a random `127.0.0.1` port. Nothing to install.
//! * **External**: an existing Tor SOCKS port (Tor Browser `9150`, tor daemon `9050`).
//!
//! The bridge accepts connections only from loopback and supports the SOCKS5
//! CONNECT command with domain names, so `.onion` addresses and DNS resolve inside Tor.

pub mod socks;
mod status;

#[cfg(feature = "embedded")]
pub mod embedded;

pub use status::{TorMode, TorState, TorStatus};

/// Probe an external SOCKS5 proxy by completing a no-auth handshake.
pub async fn probe_socks(addr: std::net::SocketAddr) -> std::io::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut s = tokio::time::timeout(std::time::Duration::from_secs(3), tokio::net::TcpStream::connect(addr)).await??;
    s.write_all(&[0x05, 0x01, 0x00]).await?;
    let mut r = [0u8; 2];
    s.read_exact(&mut r).await?;
    if r == [0x05, 0x00] {
        Ok(())
    } else {
        Err(std::io::Error::other("not a SOCKS5 proxy"))
    }
}
