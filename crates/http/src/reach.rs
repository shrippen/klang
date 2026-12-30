//! Addresses anyone may have written, such as those of the public list of stations: none may
//! lead into the person's own network.
//!
//! ```text
//!  http://radio.example/a ─▶ is_public: the address as written ─▶ Outside: what the name
//!                                                                 resolves to, and only that
//!                                                                 is connected to
//! ```
//! Asked again for each redirect and each entry of a list: see `Agent::ask`.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::NextTimeout;

#[cfg(test)]
mod tests;

/// Names, and endings of names, that mean this computer or this network.
const LOCAL_NAMES: [&str; 13] = [
    "localhost",
    "local",
    "localdomain",
    "internal",
    "lan",
    "home",
    "intranet",
    "home.arpa",
    // Home routers.
    "fritz.box",
    "fritz.nas",
    "fritz.repeater",
    "easy.box",
    "speedport.ip",
];
/// The first 96 bits of an IPv6 address that carries an IPv4 one at its end (RFC 6052).
const TRANSLATED: [u16; 6] = [0x64, 0xff9b, 0, 0, 0, 0];
/// The same with IPv4 behind a translator: `::ffff:0:a.b.c.d` (RFC 2765).
const TRANSLATED_OLD: [u16; 6] = [0, 0, 0, 0, 0xffff, 0];
/// The first 48 bits of the same for one network's own use (RFC 8215).
const TRANSLATED_LOCAL: [u16; 3] = [0x64, 0xff9b, 1];
/// An IPv6 address of the tunnel `6to4` begins with this, then the IPv4 one (RFC 3056).
const SIX_TO_FOUR: u16 = 0x2002;
/// The former tunnel Teredo (RFC 4380).
const TEREDO: [u16; 2] = [0x2001, 0];
/// The first three octets of the range between a device and its translator (RFC 7335).
const TRANSLATOR: [u8; 3] = [192, 0, 0];
/// How many leading bits of IPv6 a provider commonly hands one home (RFC 6177).
const HOME_BITS: u32 = 56;
/// The first two octets of the range for measuring devices, in use inside networks (RFC 2544).
const MEASURING_FIRST: u8 = 198;
const MEASURING_SECOND: std::ops::RangeInclusive<u8> = 18..=19;
/// The first two octets of the range behind a provider's router (RFC 6598).
const SHARED_FIRST: u8 = 100;
const SHARED_SECOND: std::ops::RangeInclusive<u8> = 64..=127;
/// From here on no address is given out (RFC 1112).
const RESERVED_FIRST: u8 = 240;
/// The first ten bits of IPv6's former private addresses (RFC 3879).
const SITE_MASK: u16 = 0xffc0;
const SITE_LOCAL: u16 = 0xfec0;

/// Resolves names as `inner` does, and leaves out what lies in the person's own network: a
/// name on the internet may point there. `home` tells what stands beside this computer.
#[derive(Debug)]
pub(crate) struct Outside<R> {
    inner: R,
    home: fn(SocketAddr) -> bool,
}

impl<R> Outside<R> {
    pub(crate) fn new(inner: R) -> Outside<R> {
        Outside {
            inner,
            home: at_home,
        }
    }
}

impl<R: Resolver> Resolver for Outside<R> {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let mut open = self.empty();
        for address in self.inner.resolve(uri, config, timeout)?.iter() {
            if public_ip(address.ip()) && !(self.home)(*address) {
                open.push(*address);
            }
        }

        match open.is_empty() {
            // May pass: a hotel's network answers every name with its own until one signs in.
            true => Err(ureq::Error::HostNotFound),
            false => Ok(open),
        }
    }
}

/// Whether `to` is this computer or stands beside it: with IPv6, devices at home have public
/// addresses. Told by the address the system would send from; nothing is sent.
fn at_home(to: SocketAddr) -> bool {
    let any: IpAddr = match to {
        SocketAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        SocketAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    let from = UdpSocket::bind((any, 0)).and_then(|socket| {
        socket.connect(to)?;
        socket.local_addr()
    });

    // Without a way there, connecting fails too.
    from.is_ok_and(|from| one_home(from.ip(), to.ip()))
}

/// IPv4: the same address. IPv6: the same home's share. The home router's public IPv4 address
/// is not known here: a station may lead one unread GET there, if the router answers from inside.
fn one_home(a: IpAddr, b: IpAddr) -> bool {
    let share = |ip: Ipv6Addr| ip.to_bits() >> (Ipv6Addr::BITS - HOME_BITS);
    // `::ffff:a.b.c.d` is an IPv4 address.
    match (a.to_canonical(), b.to_canonical()) {
        (IpAddr::V6(a), IpAddr::V6(b)) => share(a) == share(b),
        _ => a == b,
    }
}

/// Whether `url` is http or https to a host of the public internet, as far as the address
/// itself tells; where a name leads is not asked.
pub fn is_public(url: &str) -> bool {
    if url.contains(|c: char| c.is_control() || c.is_whitespace() || c == '\\') {
        return false;
    }
    let lower = url.to_ascii_lowercase();
    let Some(rest) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // Before the last `@` is a user's name, not the host.
    let host = authority.rsplit('@').next().unwrap_or_default();
    if let Some(v6) = host.strip_prefix('[') {
        let v6 = v6.split(']').next().unwrap_or_default();
        return v6.parse().is_ok_and(|ip: Ipv6Addr| public_ip(ip.into()));
    }
    let host = host.split(':').next().unwrap_or_default();
    let host = host.trim_end_matches('.');
    if let Ok(v4) = host.parse::<Ipv4Addr>() {
        return public_ip(v4.into());
    }

    public_name(host)
}

/// A name with a dot whose ending is a word; `router`, `127.1` and `0x7f000001` are not.
fn public_name(host: &str) -> bool {
    let Some((_, ending)) = host.rsplit_once('.') else {
        return false;
    };

    ending.starts_with(|c: char| c.is_alphabetic())
        && !LOCAL_NAMES.iter().any(|&local| is_under(host, local))
        && !host.contains('%')
}

/// Whether `host` is `name` or ends in `.name`.
fn is_under(host: &str, name: &str) -> bool {
    host.strip_suffix(name)
        .is_some_and(|head| head.is_empty() || head.ends_with('.'))
}

/// The IPv4 address an IPv6 one stands for.
fn carried(ip: Ipv6Addr) -> Option<Ipv4Addr> {
    let s = ip.segments();
    let pair = |high: u16, low: u16| Ipv4Addr::from((u32::from(high) << 16) | u32::from(low));
    if s[0] == SIX_TO_FOUR {
        return Some(pair(s[1], s[2]));
    }
    if s[..6] == TRANSLATED || s[..6] == TRANSLATED_OLD {
        return Some(pair(s[6], s[7]));
    }

    // `::a.b.c.d` and `::ffff:a.b.c.d`.
    ip.to_ipv4()
}

fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => public_v4(ip),
        IpAddr::V6(ip) => public_v6(ip),
    }
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [first, second, third, _] = ip.octets();
    let shared = first == SHARED_FIRST && SHARED_SECOND.contains(&second);
    let measuring = first == MEASURING_FIRST && MEASURING_SECOND.contains(&second);

    // The last holds the broadcast too.
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_multicast()
        || shared
        || measuring
        || [first, second, third] == TRANSLATOR
        || first == 0
        || first >= RESERVED_FIRST)
}

fn public_v6(ip: Ipv6Addr) -> bool {
    let own = ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || ip.is_unique_local()
        || ip.is_unicast_link_local()
        || ip.segments()[0] & SITE_MASK == SITE_LOCAL
        || ip.segments()[..2] == TEREDO
        || ip.segments()[..3] == TRANSLATED_LOCAL;

    !own && carried(ip).is_none_or(public_v4)
}
