//! Playing lists and changing the queue, as QML asks for it: ids in, songs to the player.

use klang_player::{Chooser, Edit, Pause, Radio, Shuffle, Silence, Song, Spot, Start};

use super::{Core, Update};

/// What follows a list that is played.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum After {
    /// Songs that sound alike.
    Next,
    /// Nothing: the music ends with the list.
    Stop,
}

impl After {
    /// QML's word; anything but "stop" goes on.
    pub(crate) fn parse(word: &str) -> After {
        match word {
            "stop" => After::Stop,
            _ => After::Next,
        }
    }
}

impl Core {
    pub(crate) fn play_list(&mut self, ids: &[String], fade: f64, after: After) {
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
    pub(crate) fn play_from(&mut self, ids: &[String], at: usize, after: After) {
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
        // Songs the library does not know are left out, so the place may have moved.
        let mut songs = self.known(&ids[..at]);
        let first = songs.len();
        songs.extend(self.known(&ids[at..]));
        let then = self.after(after);
        self.with_player(|player| player.put_on(songs, first, then));
    }

    /// A queue laid aside plays on; after it come alike songs, as after any list.
    pub(crate) fn take_up(&self, id: u32) {
        let then = self.after(After::Next);
        self.with_player(|player| player.take_up(id, then));
    }

    /// The queue the last put on replaced plays again; after it come alike songs.
    pub(crate) fn undo(&self) {
        let then = self.after(After::Next);
        self.with_player(|player| player.undo(then));
    }

    pub(crate) fn queue_list(&mut self, ids: &[String]) {
        let songs = self.known(ids);
        let then = self.after(After::Next);
        self.with_player(|player| player.follow(songs, then));
    }

    pub(crate) fn fade_to(&mut self, id: &str, fade: f64) {
        let Some(song) = self.song(id) else {
            return;
        };
        let then = self.after(After::Next);
        self.with_player(|player| player.start(song, Some(then), start(fade)));
    }

    /// `spot`: "next" right after the song playing, anything else at the end.
    pub(crate) fn queue_add(&mut self, ids: &[String], spot: &str) {
        let songs = self.known(ids);
        let spot = match spot {
            "next" => Spot::Next,
            _ => Spot::End,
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
