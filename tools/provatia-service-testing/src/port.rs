//! An address for a server that starts later.

use std::net::{SocketAddr, TcpListener, TcpStream};

/// An address of `127.0.0.1` on which nothing listens, for a server that is
/// told its address before it starts, or a client that is to reach nobody.
///
/// A port that is only let go is soon another's: on Linux, with 8 processes
/// beside it that asked for any port, 174 of 3,000 were taken within 20 ms.
/// Here the system keeps a connection of the port in `TIME-WAIT`, by closing
/// it first on the port's side, and gives the port to nobody who asks for
/// any: of 3,000, none was taken. A server that sets `SO_REUSEADDR`, as a
/// `TcpListener` does, listens on it all the same.
///
/// # Panics
///
/// Panics if no local port can be bound and connected to.
#[must_use]
pub fn free_address() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
    let address = listener.local_addr().expect("the listener's address");
    let client = TcpStream::connect(address).expect("the listener takes connections");
    let (accepted, _) = listener.accept().expect("the connection");
    drop(accepted);
    drop(client);
    address
}

#[cfg(test)]
mod tests {
    use std::io;

    use tokio::net::TcpSocket;

    use super::*;

    #[tokio::test]
    async fn a_free_address_is_kept_for_a_server_that_reuses_it() {
        let address = free_address();
        let other = TcpSocket::new_v4().expect("a socket");
        let refused = other.bind(address).expect_err("the port is kept");
        assert_eq!(refused.kind(), io::ErrorKind::AddrInUse);
        TcpListener::bind(address).expect("the server listens");
    }
}
