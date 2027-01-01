//! Whether the screen is to stay on: the window's full screen is open and music plays.

use klang_player::Status;
use klang_wire::FullScreen;

use super::Core;
use super::herald::unsettled;
use super::on_air::heard;
use crate::awake::{Saver, Wake};

#[derive(Default)]
pub(super) struct Vigil {
    full: FullScreen,
    /// What the desktop was told last: it hears changes only.
    told: Wake,
    /// The desktop; none in tests.
    saver: Option<Saver>,
}

impl Vigil {
    /// With the desktop's screen saver behind it.
    pub(super) fn open() -> Vigil {
        Vigil {
            saver: Some(Saver::open()),
            ..Vigil::default()
        }
    }

    fn wish(&mut self, wake: Wake) {
        if self.told == wake {
            return;
        }
        self.told = wake;
        if let Some(saver) = &self.saver {
            saver.tell(wake);
        }
    }
}

impl Core {
    /// Open: the next status decides. Closed: free at once.
    pub(crate) fn set_full_screen(&mut self, full: FullScreen) {
        self.vigil.full = full;
        if full == FullScreen::Closed {
            self.vigil.wish(Wake::Free);
        }
    }

    /// `status`: none while there is no player.
    pub(super) fn keep_awake(&mut self, status: Option<&Status>) {
        // A moment between two songs is no stop: the screen would blank at once.
        let plays = status.is_some_and(|s| !s.paused && (heard(s) || unsettled(s)));
        let wake = match self.vigil.full {
            FullScreen::Open if plays => Wake::Held,
            _ => Wake::Free,
        };
        self.vigil.wish(wake);
    }
}

#[cfg(test)]
mod tests {
    use klang_player::Song;

    use super::*;
    use crate::core::Scratch;

    fn playing() -> Status {
        Status {
            song: Some(Song::default()),
            ..Status::default()
        }
    }

    fn paused() -> Status {
        Status {
            paused: true,
            ..playing()
        }
    }

    /// A core and what its screen saver is asked.
    fn watched() -> (tempfile::TempDir, Core, async_channel::Receiver<Wake>) {
        let dir = tempfile::tempdir().unwrap();
        let mut core = Core::scratch(dir.path(), Scratch::Servers);
        let (saver, asked) = Saver::unplugged();
        core.vigil.saver = Some(saver);
        (dir, core, asked)
    }

    fn asked(from: &async_channel::Receiver<Wake>) -> Vec<Wake> {
        std::iter::from_fn(|| from.try_recv().ok()).collect()
    }

    #[test]
    fn full_screen_and_music_hold_the_screen_once() {
        let (_dir, mut core, told) = watched();
        core.keep_awake(Some(&playing()));
        core.set_full_screen(FullScreen::Open);
        core.keep_awake(Some(&playing()));
        core.keep_awake(Some(&playing()));
        assert_eq!(asked(&told), [Wake::Held]);
    }

    #[test]
    fn a_pause_frees_the_screen() {
        let (_dir, mut core, told) = watched();
        core.set_full_screen(FullScreen::Open);
        core.keep_awake(Some(&playing()));
        core.keep_awake(Some(&paused()));
        core.keep_awake(Some(&playing()));
        core.keep_awake(Some(&Status::default()));
        assert_eq!(
            asked(&told),
            [Wake::Held, Wake::Free, Wake::Held, Wake::Free]
        );
    }

    #[test]
    fn closing_the_full_screen_frees_the_screen() {
        let (_dir, mut core, told) = watched();
        core.set_full_screen(FullScreen::Open);
        core.keep_awake(Some(&playing()));
        core.set_full_screen(FullScreen::Closed);
        assert_eq!(asked(&told), [Wake::Held, Wake::Free]);
    }

    #[test]
    fn a_window_that_left_frees_the_screen_for_good() {
        let (_dir, mut core, told) = watched();
        core.set_full_screen(FullScreen::Open);
        core.keep_awake(Some(&playing()));
        core.window_left();
        core.keep_awake(Some(&playing()));
        assert_eq!(asked(&told), [Wake::Held, Wake::Free]);
    }

    #[test]
    fn without_a_player_the_screen_is_free() {
        let (_dir, mut core, told) = watched();
        core.set_full_screen(FullScreen::Open);
        core.keep_awake(Some(&playing()));
        core.poll();
        assert_eq!(asked(&told), [Wake::Held, Wake::Free]);
    }
}
