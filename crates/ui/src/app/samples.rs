//! The samples heard, for the displays that draw them: sent only while one of them looks.

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use klang_wire::{Command, Feed, Wave};

use super::qobject;

/// Before any samples came, and after the last display looked away.
pub(super) const NO_SAMPLES: &str = r#"{"rate":0,"samples":[]}"#;

/// The displays looking: the service is told with the first and the last of them.
///
/// ```text
///   watch  watch  unwatch  unwatch
///    On     -       -        Off
/// ```
#[derive(Default)]
pub(super) struct Watchers(u32);

impl Watchers {
    fn join(&mut self) -> Option<Feed> {
        self.0 += 1;
        (self.0 == 1).then_some(Feed::On)
    }

    fn leave(&mut self) -> Option<Feed> {
        if self.0 == 0 {
            return None;
        }
        self.0 -= 1;
        (self.0 == 0).then_some(Feed::Off)
    }

    fn any(&self) -> bool {
        self.0 > 0
    }
}

impl qobject::KlangApp {
    pub(super) fn watch_samples(mut self: Pin<&mut Self>) {
        let told = self.as_mut().rust_mut().get_mut().watchers.join();
        self.ask_for(told);
    }

    pub(super) fn unwatch_samples(mut self: Pin<&mut Self>) {
        let told = self.as_mut().rust_mut().get_mut().watchers.leave();
        self.ask_for(told);
    }

    fn ask_for(mut self: Pin<&mut Self>, feed: Option<Feed>) {
        let Some(feed) = feed else {
            return;
        };
        // What was heard before is not what is heard now.
        self.as_mut().set_samples(QString::from(NO_SAMPLES));
        self.tell(Command::Wave(feed));
    }

    /// Samples still under way when the last display looked away are left out.
    pub(super) fn heard_samples(self: Pin<&mut Self>, wave: Wave) {
        if !self.watchers.any() {
            return;
        }
        let Ok(json) = serde_json::to_string(&wave) else {
            return;
        };
        self.set_samples(QString::from(&json));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_display_turns_it_on_and_the_last_off() {
        let mut watchers = Watchers::default();
        assert_eq!(watchers.join(), Some(Feed::On));
        assert_eq!(watchers.join(), None);
        assert_eq!(watchers.leave(), None);
        assert!(watchers.any());
        assert_eq!(watchers.leave(), Some(Feed::Off));
        assert!(!watchers.any());
    }

    #[test]
    fn a_display_too_many_looking_away_changes_nothing() {
        let mut watchers = Watchers::default();
        assert_eq!(watchers.leave(), None);
        assert_eq!(watchers.join(), Some(Feed::On));
    }
}
