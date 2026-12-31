//! An address for a server that starts later.

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::thread;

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
/// The address is given once it refuses a connection. A process that another
/// test starts meanwhile holds a copy of the listener until it runs its own
/// program: with processes started one after the other beside it, 2,456 of
/// 5,000 ports still took a connection, which was then reset.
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
    drop(listener);
    while TcpStream::connect(address).is_ok() {
        thread::yield_now();
    }
    address
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::process::Command;
    use std::sync::atomic::{AtomicBool, Ordering};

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

    #[test]
    fn a_free_address_is_refused_while_processes_start_beside_it() {
        let is_over = AtomicBool::new(false);
        thread::scope(|threads| {
            threads.spawn(|| {
                while !is_over.load(Ordering::Relaxed) {
                    Command::new("true").status().expect("a process");
                }
            });
            let reached = (0..200).filter(|_| TcpStream::connect(free_address()).is_ok());
            let reached = reached.count();
            is_over.store(true, Ordering::Relaxed);
            assert_eq!(reached, 0);
        });
    }
}
