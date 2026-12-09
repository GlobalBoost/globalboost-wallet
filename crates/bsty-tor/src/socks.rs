//! A minimal SOCKS5 server (RFC 1928, CONNECT only, no authentication) that hands
//! each connection to a [`Connector`]. With the embedded feature the connector is
//! the Arti Tor client; in tests it is a plain TCP connector.

use std::future::Future;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Opens an outgoing stream to `host:port`. `host` may be a name, an IP or a `.onion`.
pub trait Connector: Send + Sync + 'static {
    type Stream: AsyncRead + AsyncWrite + Unpin + Send + 'static;
    fn connect(&self, host: String, port: u16) -> BoxFuture<'_, io::Result<Self::Stream>>;
}

/// Direct TCP connector, used for tests and as a reference implementation.
pub struct DirectConnector;

impl Connector for DirectConnector {
    type Stream = TcpStream;
    fn connect(&self, host: String, port: u16) -> BoxFuture<'_, io::Result<TcpStream>> {
        Box::pin(async move { TcpStream::connect((host.as_str(), port)).await })
    }
}

pub struct SocksBridge {
    pub addr: SocketAddr,
    task: JoinHandle<()>,
}

impl SocksBridge {
    /// Listen on a random loopback port.
    pub async fn start<C: Connector>(connector: C) -> io::Result<SocksBridge> {
        Self::start_on(connector, SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)).await
    }

    pub async fn start_on<C: Connector>(connector: C, bind: SocketAddr) -> io::Result<SocksBridge> {
        if !bind.ip().is_loopback() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "the SOCKS bridge only listens on loopback"));
        }
        let listener = TcpListener::bind(bind).await?;
        let addr = listener.local_addr()?;
        let connector = Arc::new(connector);
        let task = tokio::spawn(async move {
            loop {
                let Ok((sock, peer)) = listener.accept().await else { continue };
                if !peer.ip().is_loopback() {
                    continue;
                }
                let c = connector.clone();
                tokio::spawn(async move {
                    if let Err(e) = handle(sock, c.as_ref()).await {
                        tracing::debug!("socks connection ended: {e}");
                    }
                });
            }
        });
        Ok(SocksBridge { addr, task })
    }

    pub fn proxy_url(&self) -> String {
        format!("socks5h://{}", self.addr)
    }

    pub fn stop(&self) {
        self.task.abort();
    }
}

impl Drop for SocksBridge {
    fn drop(&mut self) {
        self.task.abort();
    }
}

// Reply codes
const SUCCEEDED: u8 = 0x00;
const GENERAL_FAILURE: u8 = 0x01;
const HOST_UNREACHABLE: u8 = 0x04;
const COMMAND_NOT_SUPPORTED: u8 = 0x07;
const ADDRESS_NOT_SUPPORTED: u8 = 0x08;

async fn reply(sock: &mut TcpStream, code: u8) -> io::Result<()> {
    sock.write_all(&[0x05, code, 0x00, 0x01, 0, 0, 0, 0, 0, 0]).await
}

async fn handle<C: Connector>(mut sock: TcpStream, connector: &C) -> io::Result<()> {
    // Greeting: VER NMETHODS METHODS...
    let mut head = [0u8; 2];
    sock.read_exact(&mut head).await?;
    if head[0] != 0x05 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "not SOCKS5"));
    }
    let mut methods = vec![0u8; head[1] as usize];
    sock.read_exact(&mut methods).await?;
    if !methods.contains(&0x00) {
        sock.write_all(&[0x05, 0xFF]).await?;
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "client requires authentication"));
    }
    sock.write_all(&[0x05, 0x00]).await?;

    // Request: VER CMD RSV ATYP DST.ADDR DST.PORT
    // The whole request is read before answering, even for a command we refuse: closing
    // a socket that still holds unread bytes makes Windows send a reset, and the client
    // can lose our reply.
    let mut req = [0u8; 4];
    sock.read_exact(&mut req).await?;
    let host = match req[3] {
        0x01 => {
            let mut b = [0u8; 4];
            sock.read_exact(&mut b).await?;
            Ipv4Addr::from(b).to_string()
        }
        0x03 => {
            let mut len = [0u8; 1];
            sock.read_exact(&mut len).await?;
            let mut name = vec![0u8; len[0] as usize];
            sock.read_exact(&mut name).await?;
            String::from_utf8(name).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "bad host name"))?
        }
        0x04 => {
            let mut b = [0u8; 16];
            sock.read_exact(&mut b).await?;
            Ipv6Addr::from(b).to_string()
        }
        _ => {
            reply(&mut sock, ADDRESS_NOT_SUPPORTED).await?;
            return Err(io::Error::new(io::ErrorKind::InvalidData, "bad address type"));
        }
    };
    let mut port = [0u8; 2];
    sock.read_exact(&mut port).await?;
    let port = u16::from_be_bytes(port);
    if req[1] != 0x01 {
        reply(&mut sock, COMMAND_NOT_SUPPORTED).await?;
        return Err(io::Error::new(io::ErrorKind::Unsupported, "only CONNECT is supported"));
    }

    let mut upstream = match connector.connect(host, port).await {
        Ok(s) => s,
        Err(e) => {
            let code = if e.kind() == io::ErrorKind::NotFound { HOST_UNREACHABLE } else { GENERAL_FAILURE };
            reply(&mut sock, code).await?;
            return Err(e);
        }
    };
    reply(&mut sock, SUCCEEDED).await?;
    tokio::io::copy_bidirectional(&mut sock, &mut upstream).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn echo_server() -> SocketAddr {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                tokio::spawn(async move {
                    let (mut r, mut w) = s.split();
                    let _ = tokio::io::copy(&mut r, &mut w).await;
                });
            }
        });
        addr
    }

    #[tokio::test]
    async fn connect_by_domain_name_and_relay() {
        let echo = echo_server().await;
        let bridge = SocksBridge::start(DirectConnector).await.unwrap();
        assert!(bridge.proxy_url().starts_with("socks5h://127.0.0.1:"));
        let mut c = TcpStream::connect(bridge.addr).await.unwrap();
        c.write_all(&[0x05, 0x01, 0x00]).await.unwrap();
        let mut r = [0u8; 2];
        c.read_exact(&mut r).await.unwrap();
        assert_eq!(r, [0x05, 0x00]);
        let host = b"localhost";
        let mut req = vec![0x05, 0x01, 0x00, 0x03, host.len() as u8];
        req.extend_from_slice(host);
        req.extend_from_slice(&echo.port().to_be_bytes());
        c.write_all(&req).await.unwrap();
        let mut rep = [0u8; 10];
        c.read_exact(&mut rep).await.unwrap();
        assert_eq!(rep[1], SUCCEEDED);
        c.write_all(b"hello tor").await.unwrap();
        let mut buf = [0u8; 9];
        c.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"hello tor");
        assert!(crate::probe_socks(bridge.addr).await.is_ok());
    }

    #[tokio::test]
    async fn rejects_bind_and_non_loopback() {
        let bridge = SocksBridge::start(DirectConnector).await.unwrap();
        let mut c = TcpStream::connect(bridge.addr).await.unwrap();
        c.write_all(&[0x05, 0x01, 0x00, 0x05, 0x02, 0x00, 0x01, 127, 0, 0, 1, 0, 80]).await.unwrap();
        let mut r = [0u8; 2];
        c.read_exact(&mut r).await.unwrap();
        let mut rep = [0u8; 10];
        c.read_exact(&mut rep).await.unwrap();
        assert_eq!(rep[1], COMMAND_NOT_SUPPORTED);
        let e = SocksBridge::start_on(DirectConnector, "0.0.0.0:0".parse().unwrap()).await;
        assert!(e.is_err());
    }
}
