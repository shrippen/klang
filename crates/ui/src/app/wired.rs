//! The wire inside one process: the service on a thread of its own, a socket pair between.

use std::io;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use klang_wire::{Query, Reply};

use crate::core::Core;
use crate::link::Link;
use crate::service;

/// The first answer may wait for the key store to be unlocked.
const OPENING_WAIT: Duration = Duration::from_secs(300);

pub(super) fn open() -> Link {
    start().unwrap_or_else(|why| Link::dead(&why.to_string()))
}

fn start() -> io::Result<Link> {
    let (window, served) = UnixStream::pair()?;
    let service = service::serve(Core::new)?;
    service.attach(served)?;
    // One window: the service ends with its stream, which the link ends when dropped.
    Link::over(window, service.close())
}

/// The settings as they are when the window opens: QML reads them at once.
pub(super) fn settings(link: &mut Link) -> String {
    match link.ask_within(Query::Settings, OPENING_WAIT) {
        Some(Reply::Json(json)) => json.text().to_string(),
        _ => "{}".to_string(),
    }
}
