//! Tells the desktop when a new song begins and the window is not the one in front, and once
//! that klang plays on after its window was closed.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use klang_player::{Player, Song, Status};
pub(crate) use klang_wire::Window;

use super::Core;
use super::on_air::heard;
use super::remote::COVER_PIXELS;
use crate::lang::Lang;
use crate::notify::{self, About, Message, Notifier};

/// From the window's leaving to the look at what is heard: longer than a scene's blend back
/// (`SCENE_FADE_S`), for the status lags. A window taking its place comes sooner.
pub(super) const SETTLE: Duration = Duration::from_secs(2);

/// Whether the queue plays: a moment without a song while it does is no stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Halt {
    Playing,
    Stopped,
}

/// The setting "notify".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Switch {
    On,
    Off,
}

/// Where the notice that klang plays on stands; told once per run.
#[derive(Debug, Clone, Copy, Default)]
enum Parting {
    #[default]
    Unsaid,
    /// The window left; looked at from then on.
    Due(Instant),
    Said,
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
    parting: Parting,
    pub(super) lang: Lang,
    /// The desktop; none in tests.
    pub(super) notifier: Option<Notifier>,
}

impl Herald {
    /// With the desktop's notifications behind it.
    pub(super) fn open() -> Herald {
        Herald {
            notifier: Some(Notifier::open()),
            lang: Lang::from_env(),
            ..Herald::default()
        }
    }

    pub(super) fn window_gone(&mut self, now: Instant) {
        if !matches!(self.parting, Parting::Said) {
            self.parting = Parting::Due(now + SETTLE);
        }
    }

    pub(super) fn window(&self) -> Window {
        self.window
    }

    pub(super) fn window_back(&mut self) {
        if matches!(self.parting, Parting::Due(_)) {
            self.parting = Parting::Unsaid;
        }
    }

    /// The song to announce, if one began that nobody was told of.
    pub(super) fn due<'a>(&mut self, status: &'a Status, switch: Switch) -> Option<&'a Song> {
        // The voices of a mode are not songs that begin.
        if status.scene {
            return None;
        }
        let halt = match status.queue.playing() {
            Some(_) => Halt::Playing,
            None => Halt::Stopped,
        };
        self.decide(status.song.as_ref(), halt, switch)
    }

    /// `due` without the status: the song that sounds, if any, and whether the queue plays.
    fn decide<'a>(
        &mut self,
        song: Option<&'a Song>,
        halt: Halt,
        switch: Switch,
    ) -> Option<&'a Song> {
        // Only a stop forgets the song: between two scenes "no song" lasts a moment.
        if song.is_none() && halt == Halt::Stopped {
            self.seen = None;
        }
        let song = song?;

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

    /// Says once that klang plays on, if a song is heard after the window left.
    pub(super) fn plays_on(&mut self, status: &Status, now: Instant) {
        let Parting::Due(from) = self.herald.parting else {
            return;
        };
        if now < from || unsettled(status) {
            return;
        }
        if !heard(status) || !self.settings.get().notify {
            self.herald.parting = Parting::Unsaid;
            return;
        }

        self.herald.parting = Parting::Said;
        if let Some(notifier) = &self.herald.notifier {
            notifier.show(plays_on_message(self.herald.lang));
        }
    }

    /// Shows a new title of an internet radio, under the rules of a new song. The player
    /// names each once, so a reconnect tells nothing.
    pub(super) fn herald_title(&self, player: &Player, title: &str, name: &str) {
        let wanted = self.herald.window == Window::Inactive && self.settings.get().notify;
        let Some(notifier) = self.herald.notifier.as_ref().filter(|_| wanted) else {
            return;
        };

        let cover = player.status().on_air.and_then(|air| air.cover);
        let (title, body) = notify::text(title, name, "");
        notifier.show(Message {
            about: About::Song,
            title,
            body,
            cover: cover.and_then(|id| picture(player, &id)),
        });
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
            let player = self.player.as_ref()?;
            picture(player, id)
        });
        let (title, body) = notify::text(&song.title, &song.artist, &song.album);
        notifier.show(Message {
            about: About::Song,
            title,
            body,
            cover,
        });
    }
}

/// The cover `id` if it lies on disk already.
fn picture(player: &Player, id: &str) -> Option<PathBuf> {
    player.library().cover_on_disk(id, COVER_PIXELS as u32)
}

/// A mode's scene still on its way out, or the queue's song not there yet.
fn unsettled(status: &Status) -> bool {
    let queue = &status.queue;
    let silent = status.song.is_none() && status.on_air.is_none();
    let loading = silent && queue.playing().is_some() && queue.waits().is_none();
    status.scene || loading
}

/// Without a picture: a notice does not recolour the panel's dark icon.
fn plays_on_message(lang: Lang) -> Message {
    let body = lang.t(
        "Das Symbol in der Leiste öffnet den Miniplayer, über sein Menü beendest du klang.",
        "The symbol in the panel opens the miniplayer; its menu quits klang.",
    );
    Message {
        about: About::Klang,
        title: lang.t("klang spielt weiter", "klang plays on").into(),
        body: body.into(),
        cover: None,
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

    /// A window that left is not in front: its song's successor is told on the desktop.
    #[test]
    fn a_window_that_left_is_behind() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = Core::scratch(dir.path(), crate::core::Scratch::Servers);
        core.set_window(Window::Active);
        core.window_left();
        assert_eq!(core.herald.window, Window::Inactive);
    }

    /// The miniplayer comes and goes all the time: no "klang plays on" after it.
    #[test]
    fn a_mini_that_left_is_no_parting() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = Core::scratch(dir.path(), crate::core::Scratch::Servers);
        core.set_window(Window::Mini);
        core.window_left();
        assert_eq!(core.herald.window, Window::Inactive);
        assert!(matches!(core.herald.parting, Parting::Unsaid));
    }

    #[test]
    fn beside_the_mini_no_song_is_told() {
        let mut herald = Herald::default();
        assert!(!due(&mut herald, &playing("a"), Window::Mini));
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

    /// Between two scenes the player may say "no song" for a moment while its queue plays
    /// on: that is no stop, and the song that sounds on is not told again.
    #[test]
    fn a_moment_without_a_song_is_no_stop() {
        let mut herald = Herald {
            window: Window::Inactive,
            ..Herald::default()
        };
        let a = playing("a").song;
        assert!(
            herald
                .decide(a.as_ref(), Halt::Playing, Switch::On)
                .is_some()
        );
        assert!(herald.decide(None, Halt::Playing, Switch::On).is_none());
        assert!(
            herald
                .decide(a.as_ref(), Halt::Playing, Switch::On)
                .is_none()
        );

        // A real stop forgets it.
        assert!(herald.decide(None, Halt::Stopped, Switch::On).is_none());
        assert!(
            herald
                .decide(a.as_ref(), Halt::Playing, Switch::On)
                .is_some()
        );
    }

    #[test]
    fn the_voices_of_a_mode_are_not_told() {
        let mut herald = Herald::default();
        let mut status = playing("a");
        status.scene = true;
        assert!(!due(&mut herald, &status, Window::Inactive));
    }
}
