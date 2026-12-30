//! What the invokables share: QML's strings read, and the service told or asked.

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use klang_wire::{Command, Query, Reply};

use super::qobject;
use crate::link::Link;

pub(super) fn s(text: &QString) -> String {
    text.to_string()
}

/// A JSON array from QML; empty if it is none.
pub(super) fn list(json: &QString) -> Vec<String> {
    serde_json::from_str(&s(json)).unwrap_or_default()
}

impl qobject::KlangApp {
    pub(super) fn link(self: Pin<&mut Self>) -> &mut Link {
        &mut self.rust_mut().get_mut().link
    }

    pub(super) fn tell(self: Pin<&mut Self>, command: Command) {
        self.link().send(command);
    }

    /// The text of the reply; `none` if no reply comes.
    pub(super) fn ask(self: Pin<&mut Self>, query: Query, none: &str) -> QString {
        match self.link().ask(query) {
            Some(Reply::Text(text)) => QString::from(&text),
            Some(Reply::Json(json)) => QString::from(json.text()),
            _ => QString::from(none),
        }
    }
}
