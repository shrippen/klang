//! Which addresses of the list klang may go to: anyone can enter one, so none that leads
//! into the person's own network.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Endings of names that mean this computer or this network.
const LOCAL_ENDINGS: [&str; 4] = ["localhost", "local", "internal", "lan"];
/// The first two octets of the range behind a provider's router (RFC 6598).
const SHARED_FIRST: u8 = 100;
const SHARED_SECOND: std::ops::RangeInclusive<u8> = 64..=127;

/// Whether `url` is http or https to a host of the public internet, as far as the address
/// itself tells; where a name leads is not asked.
pub(crate) fn public(url: &str) -> bool {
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
        && !LOCAL_ENDINGS.contains(&ending)
        && !host.contains('%')
}

fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [first, second, ..] = ip.octets();
            let shared = first == SHARED_FIRST && SHARED_SECOND.contains(&second);
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip.is_multicast()
                || first == 0
                || shared)
        }
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(v4) => public_ip(v4.into()),
            None => {
                !(ip.is_loopback()
                    || ip.is_unspecified()
                    || ip.is_multicast()
                    || ip.is_unique_local()
                    || ip.is_unicast_link_local())
            }
        },
    }
}
