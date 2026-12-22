//! klang's log: what `RUST_LOG` asks for, on stderr, without the logins.
//!
//! At `trace` the HTTP library writes every request as it goes out: the token, the login in
//! the form. At `debug` it leaves them out itself. So only klang's own crates may trace.

use env_logger::{Builder, Env, Logger};
use log::{Level, Log, Metadata, Record};

const OWN: &str = "klang";

/// Starts the log of a program; once, before anything else.
pub fn start() {
    let log = Builder::from_env(Env::default().default_filter_or("info")).build();
    log::set_max_level(log.filter());
    log::set_boxed_logger(quiet(log)).expect("the log starts once");
}

/// `log` without what a library traces.
pub fn quiet(log: Logger) -> Box<dyn Log> {
    Box::new(Quiet(log))
}

struct Quiet(Logger);

impl Log for Quiet {
    fn enabled(&self, about: &Metadata) -> bool {
        let told = about.level() < Level::Trace || about.target().starts_with(OWN);
        told && self.0.enabled(about)
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            self.0.log(record);
        }
    }

    fn flush(&self) {
        self.0.flush();
    }
}
