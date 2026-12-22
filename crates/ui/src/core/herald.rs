//! Tells the desktop when a new song begins and the window is not the one in front.

use klang_player::{Song, Status};

use super::Core;
use super::remote::COVER_PIXELS;
use crate::notify::{self, Message, Notifier};

/// Whether klang's window is the active one; QML tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Window {
    /// Until QML says otherwise: no notice for a window nobody has seen.
    #[default]
    Active,
    Inactive,
}

/// The setting "notify".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Switch {
    On,
    Off,
}

/// Desktop notices for songs that begin. `seen` is the id of the song that sounds. A seek,
/// a pause, a resume, a repeat-one replay and the same song again right after itself (from
/// another entry) keep it and get no notice; another song, or a song after a stop, does.
/// The queue entry is no part of it: it moves before the new song sounds.
#[derive(Default)]
pub(super) struct Herald {
    seen: Option<String>,
    /// Whether the window is the active one.
    window: Window,
    /// The desktop; none in tests.
    pub(super) notifier: Option<Notifier>,
}

impl Herald {
    /// With the desktop's notifications behind it.
    pub(super) fn open() -> Herald {
        Herald {
            notifier: Some(Notifier::open()),
            ..Herald::default()
        }
    }

    /// The song to announce, if one began that nobody was told of.
    pub(super) fn due<'a>(&mut self, status: &'a Status, switch: Switch) -> Option<&'a Song> {
        // The voices of a mode are not songs that begin.
        if status.scene {
            return None;
        }
        let Some(song) = &status.song else {
            self.seen = None;
            return None;
        };

        if self.seen.as_ref() == Some(&song.id) {
            return None;
        }
        self.seen = Some(song.id.clone());

        (self.window == Window::Inactive && switch == Switch::On).then_some(song)
    }
}

impl Core {
    pub(crate) fn set_window(&mut self, window: Window) {
        self.herald.window = window;
    }

    /// Shows the song that began since the last time, if the rules say so.
    pub(super) fn herald(&mut self, status: &Status) {
        let switch = match self.settings.get().notify {
            true => Switch::On,
            false => Switch::Off,
        };
        let Some(song) = self.herald.due(status, switch) else {
            return;
        };
        let Some(notifier) = &self.herald.notifier else {
            return;
        };

        // A picture on disk only: a notice is not worth a download.
        let cover = song.cover.as_deref().and_then(|id| {
            let library = self.player.as_ref()?.library();
            library.cover_on_disk(id, COVER_PIXELS as u32)
        });
        let (title, body) = notify::text(&song.title, &song.artist, &song.album);
        notifier.show(Message { title, body, cover });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(id: &str) -> Status {
        Status {
            song: Some(Song {
                id: id.into(),
                title: id.into(),
                ..Song::default()
            }),
            ..Status::default()
        }
    }

    fn due(herald: &mut Herald, status: &Status, window: Window) -> bool {
        herald.window = window;
        herald.due(status, Switch::On).is_some()
    }

    #[test]
    fn a_new_song_in_a_window_behind_is_told() {
        let mut herald = Herald::default();
        assert!(due(&mut herald, &playing("a"), Window::Inactive));
        assert!(due(&mut herald, &playing("b"), Window::Inactive));
    }

    #[test]
    fn the_same_song_is_told_once() {
        let mut herald = Herald::default();
        let mut status = playing("a");
        assert!(due(&mut herald, &status, Window::Inactive));

        // Seek, pause and resume change the position and the flag only.
        status.position_s = 40.0;
        status.paused = true;
        assert!(!due(&mut herald, &status, Window::Inactive));
        status.paused = false;
        assert!(!due(&mut herald, &status, Window::Inactive));
    }

    #[test]
    fn the_active_window_is_not_told_and_the_song_stays_told() {
        let mut herald = Herald::default();
        assert!(!due(&mut herald, &playing("a"), Window::Active));
        // The window goes behind while "a" plays on: no late notice for it.
        assert!(!due(&mut herald, &playing("a"), Window::Inactive));
        assert!(due(&mut herald, &playing("b"), Window::Inactive));
    }

    #[test]
    fn a_setting_off_tells_nothing() {
        let mut herald = Herald {
            window: Window::Inactive,
            ..Herald::default()
        };
        let status = playing("a");
        let told = herald.due(&status, Switch::Off);
        assert!(told.is_none());
    }

    #[test]
    fn a_song_after_a_stop_is_told_again() {
        let mut herald = Herald::default();
        assert!(due(&mut herald, &playing("a"), Window::Inactive));
        assert!(!due(&mut herald, &Status::default(), Window::Inactive));
        assert!(due(&mut herald, &playing("a"), Window::Inactive));
    }

    #[test]
    fn the_voices_of_a_mode_are_not_told() {
        let mut herald = Herald::default();
        let mut status = playing("a");
        status.scene = true;
        assert!(!due(&mut herald, &status, Window::Inactive));
    }
}
