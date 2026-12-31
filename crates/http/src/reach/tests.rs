use std::net::SocketAddr;
use std::time::Duration;

use ureq::unversioned::transport::time::Duration as Limit;

use super::*;
use crate::testing::{ok, server};
use crate::{Agent, Ask, Body, Call, Failure, Reach};

#[test]
fn an_address_into_the_own_network_is_none_of_the_internet() {
    for address in [
        "http://localhost/",
        "http://localhost.localdomain:8080/",
        "http://nas.local/",
        "http://fritz.box/",
        "http://fritz.nas/",
        "http://fritz.repeater/",
        "http://easy.box/",
        "http://router/",
        "http://127.0.0.1/",
        "http://127.1/",
        "http://2130706433/",
        "http://0x7f.0.0.1/",
        "http://0.0.0.0/",
        "http://10.1.2.3/",
        "http://172.16.0.1/",
        "http://192.168.178.1:49000/",
        "http://169.254.169.254/",
        "http://100.64.0.1/",
        "http://192.0.0.1/",
        "http://198.18.0.1/",
        "http://198.19.255.1/",
        "http://240.0.0.1/",
        "http://[::1]/",
        "http://[::]/",
        "http://[fe80::1]/",
        "http://[fec0::1]/",
        "http://[fd00::1]/",
        "http://[::ffff:192.168.1.1]/",
        "http://[::ffff:0:192.168.1.1]/",
        "http://[64:ff9b::192.168.1.1]/",
        "http://[2002:c0a8:0101::1]/",
        "http://[2001:0:1::1]/",
        "http://radio.example@192.168.1.1/",
        "http://192.168.1.1\\@radio.example/",
        "file:///etc/passwd",
    ] {
        assert!(!is_public(address), "{address}");
    }
}

#[test]
fn an_address_on_the_internet_is_one() {
    for address in [
        "http://radio.example/a.mp3",
        "https://radio.example:8443/",
        "http://user:word@radio.example/",
        "http://93.184.216.34/",
        "http://198.20.0.1/",
        "http://[2606:2800:220:1::1]/",
        "http://[64:ff9b::93.184.216.34]/",
        "http://notlocalhost.example/",
    ] {
        assert!(is_public(address), "{address}");
    }
}

/// Stands in for DNS: every name leads there.
#[derive(Debug)]
struct Leads(Vec<SocketAddr>);

impl Resolver for Leads {
    fn resolve(
        &self,
        _: &Uri,
        _: &Config,
        _: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let mut found = self.empty();
        for address in &self.0 {
            found.push(*address);
        }
        Ok(found)
    }
}

fn here(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

/// Anyone may let `radio.example` say 127.0.0.1: what it resolves to counts.
#[test]
fn a_public_name_that_leads_home_is_not_asked() {
    let (port, seen) = server(Duration::ZERO, vec![ok("private")]);
    let url = format!("http://radio.example:{port}/");

    let agent = Agent::resolving(Reach::Outside, Leads(vec![here(port)]));
    let answer = agent.stream(&url, Ask::Titles);
    assert_eq!(answer.err(), Some(Failure::Unreachable));
    assert!(seen.try_recv().is_err(), "asked");

    // An address of the person's own may lead there.
    let agent = Agent::resolving(Reach::Anywhere, Leads(vec![here(port)]));
    assert!(agent.stream(&url, Ask::Titles).is_ok());
}

#[test]
fn of_a_names_addresses_only_those_outside_are_kept() {
    let far = SocketAddr::from(([93, 184, 216, 34], 80));
    let limit = NextTimeout {
        after: Limit::NotHappening,
        reason: ureq::Timeout::Connect,
        ..NextTimeout::default()
    };
    let url = "http://radio.example/".parse().unwrap();

    let kept = Outside::new(Leads(vec![here(80), far])).resolve(&url, &Config::default(), limit);
    assert_eq!(kept.unwrap().iter().copied().collect::<Vec<_>>(), [far]);

    // A public address that stands at home is left out as well.
    let beside = Outside {
        inner: Leads(vec![far]),
        home: |_| true,
    };
    assert!(beside.resolve(&url, &Config::default(), limit).is_err());
}

/// Every address on the way is looked at, not only the first: a redirect is asked so.
#[test]
fn no_later_address_leads_in_either() {
    let (port, seen) = server(Duration::ZERO, vec![ok("private")]);
    let home = format!("http://127.0.0.1:{port}/admin");
    let call = Call {
        url: "http://radio.example/",
        query: &[],
        body: Body::None,
        bearer: "",
        header: None,
        timeout: None,
    };

    let answer = Agent::reaching(Reach::Outside).ask(&home, &[], &call, None);
    assert_eq!(answer.err(), Some((Failure::BadUrl, crate::Arrival::Never)));
    assert!(seen.try_recv().is_err(), "asked");
}

/// `2003:c1:2:300::/56` is one home: the router, this computer, the guests' network.
#[test]
fn a_public_address_of_the_same_home_is_known() {
    let one = |a: &str, b: &str| one_home(a.parse().unwrap(), b.parse().unwrap());
    let own = "2003:c1:2:301:aa:bb:cc:dd";

    assert!(one(own, own));
    assert!(one(own, "2003:c1:2:301::1"));
    assert!(one(own, "2003:c1:2:3ff::1"));
    assert!(!one(own, "2003:c1:2:400::1"));
    assert!(one("93.184.216.34", "93.184.216.34"));
    assert!(!one("93.184.216.34", "93.184.216.35"));
    assert!(!one("::ffff:192.168.1.5", "::ffff:93.184.216.34"));
}

/// The system sends from the loopback to itself.
#[test]
fn this_computer_is_at_home() {
    assert!(at_home(here(80)));
}
