//! What a window's asking, coming and going mean for the core.

use std::time::Instant;

use klang_player::{Haptics, Player};
use klang_wire::{Feed, FullScreen};

use super::herald::Window;
use super::on_air;
use super::{Core, Update};

/// Over which a mode's scene blends back to the queue, as `fadeBackS` in `PlayerPage.qml`.
const SCENE_FADE_S: f32 = 1.5;

/// How far the last `connect` got.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Reach {
    /// Not asked, or it failed.
    #[default]
    No,
    Checking,
    /// The player is open and Navidrome answered.
    Ready,
}

impl Core {
    /// A window asks for the music: connects if that has not happened. Not over a song
    /// heard: Navidrome may be away while the queue plays from files.
    pub(crate) fn start(&mut self) {
        if self.reach != Reach::No {
            return;
        }
        if !self.heard() {
            return self.connect();
        }
        // The window before was told why there is no server; this one was not.
        let why = self.book.no_player().map(String::from);
        self.pending.extend(why.map(Update::Trouble));
    }

    fn heard(&self) -> bool {
        let status = self.player.as_ref().map(Player::status);
        status.is_some_and(|status| on_air::heard(&status))
    }

    /// Before a window is told anything: its beats are counted from here, and it may ask again
    /// for pictures that failed.
    pub(crate) fn window_came(&mut self) {
        self.beats = 0;
        self.send_wave(Feed::Off);
        self.herald.window_back();
        self.set_haptics(Haptics::Follow);
        self.covers.retry_failed();
        // The service runs for days: another device may have played meanwhile.
        self.with_player(|player| player.look_at_server_queue());
    }

    pub(crate) fn send_wave(&mut self, feed: Feed) {
        self.wave = feed;
    }

    /// Without a window nobody could stop a device.
    fn set_haptics(&mut self, haptics: Haptics) {
        self.haptics = haptics;
        self.with_player(|player| player.haptics(haptics));
    }

    /// What was the window's ends with it; the queue plays on.
    pub(crate) fn window_left(&mut self) {
        self.send_wave(Feed::Off);
        self.set_haptics(Haptics::Rest);
        // Does nothing without a scene. The status would not do to ask: it lags behind a
        // scene asked for just now.
        self.with_player(|player| player.to_queue(SCENE_FADE_S));
        // The miniplayer comes and goes all the time: that klang plays on is no news.
        if self.herald.window() != Window::Mini {
            self.herald.window_gone(Instant::now());
        }
        self.set_window(Window::Inactive);
        self.set_full_screen(FullScreen::Closed);
        self.book.disown();
    }
}

#[cfg(test)]
mod tests;
