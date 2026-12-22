//! What the log may hold. In a program of its own: a process has one log.

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use env_logger::{Builder, Target};
use klang_http::testing::{ok, server};
use klang_player::logging;
use log::LevelFilter;

const PASSWORD: &str = "open-sesame";
const TOKEN: &str = "muse-token";

#[derive(Clone, Default)]
struct Page(Arc<Mutex<Vec<u8>>>);

impl Write for Page {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// With everything asked for (`RUST_LOG=trace`), a request to each server leaves no login.
/// ureq writes what it sends in rows of a few letters, so the test looks for its rows too.
#[test]
fn no_login_reaches_the_log() {
    let page = Page::default();
    let log = Builder::new()
        .filter_level(LevelFilter::Trace)
        .target(Target::Pipe(Box::new(page.clone())))
        .build();
    log::set_max_level(LevelFilter::Trace);
    log::set_boxed_logger(logging::quiet(log)).unwrap();
    log::trace!(target: "klang_player", "klang's own trace");

    let (port, seen) = server(Duration::ZERO, vec![ok("{}"), ok("{}")]);
    let address = format!("http://127.0.0.1:{port}");
    let navidrome = klang_navidrome::Client::new(&klang_navidrome::Config {
        url: address.clone(),
        user: "me".into(),
        password: PASSWORD.into(),
    });
    let _ = navidrome.unwrap().ping();
    let _ = klang_audiomuse::Client::new(&address, TOKEN)
        .unwrap()
        .health();

    // Both were asked with their login, so there was something to leak.
    let form = seen.recv().unwrap().body;
    let login = form.split('&').find_map(|part| part.strip_prefix("t="));
    let login = login.expect("the login of Navidrome").to_string();
    assert!(seen.recv().unwrap().headers.contains(TOKEN));

    let text = String::from_utf8(page.0.lock().unwrap().clone()).unwrap();
    assert!(text.contains("klang's own trace"), "{text}");
    for secret in [PASSWORD, TOKEN, &login, "Bearer"] {
        assert!(!text.contains(secret), "{secret} is in the log:\n{text}");
    }
    let raw: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("TRACE ureq"))
        .collect();
    assert_eq!(raw, Vec::<&str>::new());
}
