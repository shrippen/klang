//! Playing lists and changing the queue, as QML asks for it: ids in, songs to the player.

use klang_player::{
    Chooser, Edit, Guests, Pause, Player, Radio, Shuffle, Silence, Song, Spot, Start,
};
use klang_wire as wire;
pub(crate) use klang_wire::After;

use super::{Core, Update};

impl Core {
    pub(crate) fn play_list(&mut self, ids: &[String], fade: f64, after: After) {
        self.book.chosen();
        let songs = self.known(ids);
        if songs.is_empty() {
            self.with_player(|player| player.stop());
            return;
        }
        let then = self.after(after);
        self.with_player(|player| player.play_list(songs, 0, then, start(fade), Pause::Keep));
    }

    /// The person puts the list on: it is the queue, played from the song at `at`, also out of a pause. Without
    /// that song nothing changes and `trouble` says why; before the player is open nothing
    /// happens.
    pub(crate) fn play_from(
        &mut self,
        ids: &[String],
        at: usize,
        after: After,
        guests: wire::Guests,
    ) {
        let Some(id) = ids.get(at) else {
            return;
        };
        if self.opening() {
            return;
        }
        if let Err(why) = self.find(id) {
            self.pending.push(Update::Trouble(why));
            return;
        }
        self.book.chosen();
        // Songs the library does not know are left out, so the place may have moved.
        let mut songs = self.known(&ids[..at]);
        let first = songs.len();
        songs.extend(self.known(&ids[at..]));
        let then = self.after(after);
        let guests = taken(guests, after);
        self.with_player(|player| player.put_on(songs, first, then, guests));
    }

    pub(crate) fn pause(&mut self) {
        self.book.hold();
        self.with_player(|player| player.pause());
    }

    pub(crate) fn resume(&mut self) {
        self.book.release();
        self.with_player(|player| player.resume());
    }

    pub(crate) fn jump(&mut self, key: u32) {
        self.book.chosen();
        self.with_player(|player| player.jump(key));
    }

    /// The window's "next" also takes effect under a mode, not on a station.
    pub(crate) fn skip(&mut self) {
        let status = self.player.as_ref().map(Player::status);
        if status.is_none_or(|status| status.on_air.is_none()) {
            self.book.chosen();
        }
        self.with_player(|player| player.skip());
    }

    pub(crate) fn back(&mut self) {
        self.chose_step();
        self.with_player(|player| player.back());
    }

    /// Back, or a media key's next, is other music only where it does something: not on a
    /// station, nor under a mode.
    pub(super) fn chose_step(&mut self) {
        let status = self.player.as_ref().map(Player::status);
        if status.is_some_and(|status| status.scene || status.on_air.is_some()) {
            return;
        }
        self.book.chosen();
    }

    /// A queue laid aside plays on; after it come alike songs, as after any list.
    pub(crate) fn take_up(&mut self, id: u32) {
        self.book.chosen();
        let then = self.after(After::Next);
        self.with_player(|player| player.take_up(id, then));
    }

    /// The queue the last put on replaced plays again; after it come alike songs.
    pub(crate) fn undo(&mut self) {
        self.book.chosen();
        let then = self.after(After::Next);
        self.with_player(|player| player.undo(then));
    }

    /// Silence, also instead of a radio or a station still loading.
    pub(crate) fn stop(&mut self) {
        self.book.chosen();
        self.with_player(|player| player.stop());
    }

    pub(crate) fn queue_list(&mut self, ids: &[String]) {
        self.book.chosen();
        let songs = self.known(ids);
        let then = self.after(After::Next);
        self.with_player(|player| player.follow(songs, then));
    }

    pub(crate) fn fade_to(&mut self, id: &str, fade: f64) {
        let Some(song) = self.song(id) else {
            return;
        };
        self.book.chosen();
        let then = self.after(After::Next);
        self.with_player(|player| player.start(song, Some(then), start(fade)));
    }

    /// `spot`: right after the song playing, or at the end.
    pub(crate) fn queue_add(&mut self, ids: &[String], spot: wire::Spot) {
        let songs = self.known(ids);
        let spot = match spot {
            wire::Spot::Next => Spot::Next,
            wire::Spot::End => Spot::End,
        };
        self.edit(Edit::Add { songs, spot });
    }

    pub(crate) fn edit(&self, edit: Edit) {
        self.with_player(|player| player.edit(edit));
    }

    fn known(&mut self, ids: &[String]) -> Vec<Song> {
        ids.iter().filter_map(|id| self.song(id)).collect()
    }

    /// Next: alike songs, or any without AudioMuse. Stop: silence.
    fn after(&self, after: After) -> Box<dyn Chooser> {
        match after {
            After::Stop => Box::new(Silence),
            After::Next if self.has_muse() => Box::new(Radio),
            After::Next => Box::new(Shuffle),
        }
    }
}

fn start(fade: f64) -> Start {
    if fade > 0.0 {
        Start::Fade(fade)
    } else {
        Start::Cut
    }
}

#[cfg(all(test, feature = "demo"))]
mod tests;

/// Whether the DJ may bring guests into a list put on so: not where silence follows it.
pub(crate) fn taken(guests: wire::Guests, after: After) -> Guests {
    match (guests, after) {
        (wire::Guests::Welcome, After::Next) => Guests::Welcome,
        _ => Guests::Never,
    }
}
