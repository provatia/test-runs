//! The addresses the kernel refuses to call a CAT engine or its token
//! endpoint at, unless its operator allows insecure and internal ones: a URL
//! without HTTPS, and a host that is, or resolves to, an address of the
//! kernel's own host or network. A name is checked as each connection to it
//! is made, before a request is sent, so one that resolves to another address
//! later is refused too, and an engine's also before its access token is asked
//! for. A redirect is never followed.

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use reqwest::Url;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use thiserror::Error;

use super::CONNECT_TIMEOUT;

/// Whether the kernel allows insecure and internal addresses, as its
/// operator configured it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Addresses {
    allow_insecure: bool,
}

impl Addresses {
    /// The policy that allows insecure and internal addresses when
    /// `allow_insecure` holds, and refuses them otherwise.
    pub(super) fn new(allow_insecure: bool) -> Self {
        Self { allow_insecure }
    }

    /// Refuses `url` unless it uses HTTPS, or HTTP where insecure
    /// addresses are allowed, carries no user information, and, unless
    /// internal addresses are allowed, its host is not an internal address. A
    /// name is left to the connection, whose [`Self::resolver`] checks it.
    pub(super) fn check(self, url: &Url) -> Result<(), AddressCheckError> {
        let schemes: &[&str] = if self.allow_insecure {
            &["https", "http"]
        } else {
            &["https"]
        };
        if !schemes.contains(&url.scheme()) {
            return Err(AddressCheckError::NotHttps);
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(AddressCheckError::UserInformation);
        }
        match address(url) {
            Some(address) if !self.allow_insecure => refuse_internal(address),
            _ => Ok(()),
        }
    }

    /// [`Self::check`], and refuses a name that resolves to an internal
    /// address: for an engine whose access token is asked for elsewhere
    /// first. A name that does not resolve is left to the connection, which
    /// fails without sending a request.
    pub(super) async fn check_resolved(self, url: &Url) -> Result<(), AddressCheckError> {
        self.check(url)?;
        if self.allow_insecure || address(url).is_some() {
            return Ok(());
        }
        let host = url.host_str().unwrap_or_default();
        refuse_resolved(tokio::net::lookup_host((host, 0))).await
    }

    /// The resolver of the kernel's HTTP client for CAT engines: the
    /// system's, refusing a name that resolves to an internal address
    /// unless insecure and internal addresses are allowed.
    pub(super) fn resolver(self) -> RestrictedResolver {
        RestrictedResolver(self)
    }
}

/// The address that the host of `url` is, unless it is a name.
fn address(url: &Url) -> Option<IpAddr> {
    // An IPv6 address is written in brackets in a URL's host.
    let host = url.host_str()?;
    host.trim_start_matches('[')
        .trim_end_matches(']')
        .parse()
        .ok()
}

/// A URL the kernel does not call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub(crate) enum AddressCheckError {
    /// The URL uses neither HTTPS nor, where insecure addresses are
    /// allowed, HTTP.
    #[error("the URL does not use HTTPS")]
    NotHttps,
    /// The URL's host is, or resolves to, a loopback, link-local, private,
    /// or unspecified address, or another of the kernel's own host or
    /// network.
    #[error(
        "the URL's host is, or resolves to, an internal address, which the kernel does not call"
    )]
    Internal,
    /// The URL carries a user name or password, which a log of the URL
    /// would show.
    #[error("the URL carries a user name or password")]
    UserInformation,
}

/// The system's resolver, refusing internal addresses as [`Addresses`]
/// says.
pub(super) struct RestrictedResolver(Addresses);

impl Resolve for RestrictedResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let policy = self.0;
        let host = name.as_str().to_owned();
        Box::pin(async move {
            // Port 0 stands for the port of the URL, which the client puts
            // in its place (`reqwest::dns::Resolve`).
            let resolved: Vec<SocketAddr> =
                tokio::net::lookup_host((host.as_str(), 0)).await?.collect();
            if !policy.allow_insecure {
                for address in &resolved {
                    refuse_internal(address.ip())?;
                }
            }
            let addresses: Addrs = Box::new(resolved.into_iter());
            Ok(addresses)
        })
    }
}

/// The IPv4 blocks the IANA IPv4 Special-Purpose Address Registry marks not
/// globally reachable, each as its first address and prefix length, and
/// the multicast block `224.0.0.0/4`, which names groups rather than a host
/// (`Ipv4Addr::is_multicast`). `192.0.0.0/24` holds two addresses the
/// registry marks globally reachable, [`GLOBAL_V4`].
const NOT_GLOBAL_V4: [(Ipv4Addr, u32); 15] = [
    (Ipv4Addr::UNSPECIFIED, 8),
    (Ipv4Addr::new(10, 0, 0, 0), 8),
    (Ipv4Addr::new(100, 64, 0, 0), 10),
    (Ipv4Addr::new(127, 0, 0, 0), 8),
    (Ipv4Addr::new(169, 254, 0, 0), 16),
    (Ipv4Addr::new(172, 16, 0, 0), 12),
    (Ipv4Addr::new(192, 0, 0, 0), 24),
    (Ipv4Addr::new(192, 0, 2, 0), 24),
    (Ipv4Addr::new(192, 88, 99, 2), 32),
    (Ipv4Addr::new(192, 168, 0, 0), 16),
    (Ipv4Addr::new(198, 18, 0, 0), 15),
    (Ipv4Addr::new(198, 51, 100, 0), 24),
    (Ipv4Addr::new(203, 0, 113, 0), 24),
    (Ipv4Addr::new(224, 0, 0, 0), 4),
    (Ipv4Addr::new(240, 0, 0, 0), 4),
];

/// The addresses of `192.0.0.0/24` the IPv4 registry marks globally
/// reachable: the anycast addresses of the Port Control Protocol and of
/// TURN.
const GLOBAL_V4: [Ipv4Addr; 2] = [Ipv4Addr::new(192, 0, 0, 9), Ipv4Addr::new(192, 0, 0, 10)];

/// The IPv6 blocks the IANA IPv6 Special-Purpose Address Registry marks not
/// globally reachable, each as its first address and prefix length, Teredo
/// (`2001::/32`) and benchmarking (`2001:2::/48`) inside `2001::/23`, and the
/// multicast block `ff00::/8` (`Ipv6Addr::is_multicast`). `2001::/23` holds
/// blocks the registry marks globally reachable, [`GLOBAL_V6`].
const NOT_GLOBAL_V6: [(Ipv6Addr, u32); 13] = [
    (Ipv6Addr::UNSPECIFIED, 128),
    (Ipv6Addr::LOCALHOST, 128),
    (Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0, 0), 96),
    (Ipv6Addr::new(0x64, 0xff9b, 1, 0, 0, 0, 0, 0), 48),
    (Ipv6Addr::new(0x100, 0, 0, 0, 0, 0, 0, 0), 64),
    (Ipv6Addr::new(0x100, 0, 0, 1, 0, 0, 0, 0), 64),
    (Ipv6Addr::new(0x2001, 0, 0, 0, 0, 0, 0, 0), 23),
    (Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0), 32),
    (Ipv6Addr::new(0x3fff, 0, 0, 0, 0, 0, 0, 0), 20),
    (Ipv6Addr::new(0x5f00, 0, 0, 0, 0, 0, 0, 0), 16),
    (Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 0), 7),
    (Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 0), 10),
    (Ipv6Addr::new(0xff00, 0, 0, 0, 0, 0, 0, 0), 8),
];

/// The blocks of `2001::/23` the IPv6 registry marks globally reachable.
const GLOBAL_V6: [(Ipv6Addr, u32); 7] = [
    (Ipv6Addr::new(0x2001, 1, 0, 0, 0, 0, 0, 1), 128),
    (Ipv6Addr::new(0x2001, 1, 0, 0, 0, 0, 0, 2), 128),
    (Ipv6Addr::new(0x2001, 1, 0, 0, 0, 0, 0, 3), 128),
    (Ipv6Addr::new(0x2001, 3, 0, 0, 0, 0, 0, 0), 32),
    (Ipv6Addr::new(0x2001, 4, 0x112, 0, 0, 0, 0, 0), 48),
    (Ipv6Addr::new(0x2001, 0x20, 0, 0, 0, 0, 0, 0), 28),
    (Ipv6Addr::new(0x2001, 0x30, 0, 0, 0, 0, 0, 0), 28),
];

/// Refuses a name that `lookup` resolves to an internal address within the
/// time a connection has.
async fn refuse_resolved(
    lookup: impl Future<Output = io::Result<impl Iterator<Item = SocketAddr>>>,
) -> Result<(), AddressCheckError> {
    match tokio::time::timeout(CONNECT_TIMEOUT, lookup).await {
        Ok(Ok(mut resolved)) => resolved.try_for_each(|address| refuse_internal(address.ip())),
        // The connection resolves the name again and fails the same way,
        // before any request is sent.
        Ok(Err(_)) | Err(_) => Ok(()),
    }
}

/// Refuses `address` when it is not globally reachable, as the IANA IPv4
/// and IPv6 Special-Purpose Address Registries mark the blocks of
/// [`NOT_GLOBAL_V4`] and [`NOT_GLOBAL_V6`], or a multicast address. An IPv6
/// address that embeds an IPv4 address is checked as that address too: one
/// compatible with it (RFC 4291, section 2.5.5.1), one of the NAT64 prefix
/// `64:ff9b::/96` (RFC 6052, sections 2.1 and 2.2), and one of the 6to4
/// prefix `2002::/16`, which the next 32 bits follow (RFC 3056, section 2).
fn refuse_internal(address: IpAddr) -> Result<(), AddressCheckError> {
    let internal = match address {
        IpAddr::V4(v4) => internal_v4(v4),
        IpAddr::V6(v6) => {
            let within = |(block, length): &(Ipv6Addr, u32)| {
                let mask = u128::MAX.checked_shl(128 - length).unwrap_or(0);
                v6.to_bits() & mask == block.to_bits()
            };
            (NOT_GLOBAL_V6.iter().any(within) && !GLOBAL_V6.iter().any(within))
                || embedded_v4(v6).is_some_and(internal_v4)
        }
    };
    if internal {
        Err(AddressCheckError::Internal)
    } else {
        Ok(())
    }
}

/// Whether `v4` is an internal address, as [`refuse_internal`] lists them.
fn internal_v4(v4: Ipv4Addr) -> bool {
    NOT_GLOBAL_V4.iter().any(|(block, length)| {
        let mask = u32::MAX.checked_shl(32 - length).unwrap_or(0);
        v4.to_bits() & mask == block.to_bits()
    }) && !GLOBAL_V4.contains(&v4)
}

/// The IPv4 address `v6` embeds, as [`refuse_internal`] lists the forms.
fn embedded_v4(v6: Ipv6Addr) -> Option<Ipv4Addr> {
    let v4 = |high: u16, low: u16| Ipv4Addr::from_bits((u32::from(high) << 16) | u32::from(low));
    match v6.segments() {
        [0, 0, 0, 0, 0, 0, high, low] | [0x64, 0xff9b, 0, 0, 0, 0, high, low] => {
            Some(v4(high, low))
        }
        [0x2002, high, low, ..] => Some(v4(high, low)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::net::{Ipv4Addr, Ipv6Addr};
    use std::time::Duration;

    /// kernel/adaptive-delivery#Name server that does not answer
    #[tokio::test(start_paused = true)]
    async fn a_lookup_no_name_server_answers_is_given_up_with_the_time_of_a_connection() {
        let started = tokio::time::Instant::now();
        let lookup = std::future::pending::<io::Result<std::iter::Empty<SocketAddr>>>();
        let checked = tokio::time::timeout(Duration::from_hours(1), refuse_resolved(lookup)).await;
        assert_eq!(checked, Ok(Ok(())));
        assert_eq!(started.elapsed(), CONNECT_TIMEOUT);
    }

    /// kernel/adaptive-delivery#Engine on a benchmarking address
    #[test]
    fn internal_addresses_are_refused_and_public_ones_called() {
        let refused = [
            IpAddr::V4(Ipv4Addr::new(10, 0, 0, 5)),
            IpAddr::V4(Ipv4Addr::new(172, 16, 4, 1)),
            IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)),
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)),
            IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            IpAddr::V6(Ipv6Addr::LOCALHOST),
            IpAddr::V6(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1)),
            IpAddr::V6(Ipv6Addr::new(0xfd12, 0x3456, 0, 0, 0, 0, 0, 1)),
            IpAddr::V6(Ipv4Addr::new(10, 0, 0, 5).to_ipv6_mapped()),
            IpAddr::V6(Ipv4Addr::new(93, 184, 215, 14).to_ipv6_mapped()),
            IpAddr::V4(Ipv4Addr::new(100, 64, 0, 1)),
            IpAddr::V4(Ipv4Addr::new(100, 127, 255, 254)),
            IpAddr::V4(Ipv4Addr::new(0, 1, 2, 3)),
            IpAddr::V6(Ipv4Addr::new(10, 0, 0, 5).to_ipv6_compatible()),
            IpAddr::V6(Ipv6Addr::new(0x64, 0xff9b, 0, 0, 0, 0, 0x7f00, 1)),
            IpAddr::V6(Ipv6Addr::new(0x2002, 0xc0a8, 0x0114, 0, 0, 0, 0, 1)),
            IpAddr::V4(Ipv4Addr::new(198, 18, 0, 10)),
            IpAddr::V4(Ipv4Addr::new(192, 0, 0, 8)),
            IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)),
            IpAddr::V4(Ipv4Addr::new(240, 0, 0, 1)),
            IpAddr::V4(Ipv4Addr::BROADCAST),
            IpAddr::V4(Ipv4Addr::new(224, 0, 0, 1)),
            IpAddr::V6(Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 1)),
            IpAddr::V6(Ipv6Addr::new(
                0x2001, 0, 0x4136, 0xe378, 0x8000, 0x63bf, 0x3fff, 0xfdd2,
            )),
            IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
            IpAddr::V6(Ipv6Addr::new(0x2001, 2, 0, 0, 0, 0, 0, 1)),
            IpAddr::V6(Ipv6Addr::new(0x3fff, 0, 0, 0, 0, 0, 0, 1)),
            IpAddr::V6(Ipv6Addr::new(0x5f00, 0, 0, 0, 0, 0, 0, 1)),
            IpAddr::V6(Ipv6Addr::new(0x100, 0, 0, 0, 0, 0, 0, 1)),
        ];
        for address in refused {
            assert!(refuse_internal(address).is_err(), "{address}");
        }
        let called = [
            IpAddr::V4(Ipv4Addr::new(93, 184, 215, 14)),
            IpAddr::V4(Ipv4Addr::new(100, 128, 0, 1)),
            IpAddr::V6(Ipv6Addr::new(
                0x2606, 0x2800, 0x21f, 0xcb07, 0x6820, 0x80da, 0xaf6b, 0x8b2c,
            )),
            IpAddr::V6(Ipv6Addr::new(0x2002, 0x5db8, 0xd70e, 0, 0, 0, 0, 1)),
            IpAddr::V6(Ipv6Addr::new(0x64, 0xff9b, 0, 0, 0, 0, 0x5db8, 0xd70e)),
            IpAddr::V4(Ipv4Addr::new(192, 0, 0, 9)),
            IpAddr::V6(Ipv6Addr::new(0x2001, 0x20, 0, 0, 0, 0, 0, 1)),
        ];
        for address in called {
            assert_eq!(refuse_internal(address), Ok(()), "{address}");
        }
    }

    /// kernel/adaptive-delivery#Engine without HTTPS
    /// kernel/adaptive-delivery#Engine on an internal address
    #[tokio::test]
    async fn a_url_without_https_or_with_an_internal_address_is_refused_unless_allowed() {
        let url = |text: &str| Url::parse(text).expect("a URL");
        let restricted = Addresses::new(false);
        assert_eq!(
            restricted
                .check_resolved(&url("http://cat.example/engine"))
                .await,
            Err(AddressCheckError::NotHttps)
        );
        let refusal = restricted
            .check_resolved(&url("https://10.0.0.5/engine"))
            .await
            .expect_err("an internal address is refused");
        assert_eq!(refusal, AddressCheckError::Internal);
        assert!(
            !refusal.to_string().contains("10.0.0.5"),
            "a refusal names no address"
        );
        assert_eq!(
            restricted
                .check_resolved(&url("https://[::1]/engine"))
                .await,
            Err(AddressCheckError::Internal)
        );
        assert_eq!(
            restricted
                .check_resolved(&url("https://localhost/engine"))
                .await,
            Err(AddressCheckError::Internal)
        );
        assert_eq!(
            restricted
                .check_resolved(&url("https://cat.example/engine"))
                .await,
            Ok(())
        );
        let allowed = Addresses::new(true);
        assert_eq!(
            allowed.check_resolved(&url("http://10.0.0.5/engine")).await,
            Ok(())
        );
        for refused in [
            "urn:example:engine",
            "https://user@cat.example/engine",
            "https://:secret@cat.example/engine",
        ] {
            for addresses in [restricted, allowed] {
                assert!(
                    addresses.check_resolved(&url(refused)).await.is_err(),
                    "{refused}"
                );
            }
        }
    }
}
