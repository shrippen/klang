//! Songs into the server's playlists, and edits of them: a write in the background that ends as a load, so QML
//! learns by `loaded` (kind `toPlaylist`) that it went through or why not.

use klang_player::{Library, LibraryError};

use super::{Arrived, Core, Kind, Loaded, NO_PLAYER, Outcome, Report, Update};

impl Core {
    /// Appends `ids` to the playlist `id`. Returns the id its report carries.
    pub(crate) fn add_to_playlist(&mut self, id: &str, ids: Vec<String>) -> i32 {
        let id = id.to_string();
        self.write(move |library| {
            let done = library.add_to_playlist(&id, &ids);
            Loaded::Added(done.map_err(|why| why.to_string()))
        })
    }

    /// Makes a playlist called `name` of `ids`. Returns the id its report carries.
    pub(crate) fn new_playlist(&mut self, name: &str, ids: Vec<String>) -> i32 {
        let name = name.to_string();
        self.write(move |library| {
            let done = library.create_playlist(&name, &ids);
            Loaded::Added(done.map(|_| ()).map_err(|why| why.to_string()))
        })
    }

    /// Renames the playlist `id`.
    pub(crate) fn rename_playlist(&mut self, id: &str, name: &str) -> i32 {
        let (id, name) = (id.to_string(), name.to_string());
        self.write(move |library| reported(library.rename_playlist(&id, &name)))
    }

    /// Deletes the playlist `id`.
    pub(crate) fn delete_playlist(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.write(move |library| reported(library.delete_playlist(&id)))
    }

    /// Takes the song `song` at place `index` out of the playlist `id`.
    pub(crate) fn remove_from_playlist(&mut self, id: &str, index: usize, song: &str) -> i32 {
        let (id, song) = (id.to_string(), song.to_string());
        self.write(move |library| reported(library.remove_from_playlist(&id, index, &song)))
    }

    /// Moves the song `song` of the playlist `id` from place `from` to place `to`.
    pub(crate) fn move_in_playlist(&mut self, id: &str, from: usize, to: usize, song: &str) -> i32 {
        let (id, song) = (id.to_string(), song.to_string());
        self.write(move |library| reported(library.move_in_playlist(&id, from, to, &song)))
    }

    /// Runs `write` at once. Unlike a load it never waits for the player: one that opens
    /// later must not do what the person was told had failed.
    fn write(&mut self, write: impl FnOnce(Library) -> Loaded + Send + 'static) -> i32 {
        let ticket = self.book.ticket(Kind::ToPlaylist);
        let Some(library) = self.library() else {
            let why = self.book.no_player().unwrap_or(NO_PLAYER).to_string();
            self.pending.push(Update::Trouble(why.clone()));
            self.pending
                .push(Report::update(ticket, Outcome::Failed(why)));
            return ticket.id;
        };
        let results = self.loads.0.clone();
        std::thread::spawn(move || {
            let _ = results.send(Arrived::Load(ticket, write(library)));
        });
        ticket.id
    }
}

fn reported(done: Result<(), LibraryError>) -> Loaded {
    Loaded::Added(done.map_err(|why| why.to_string()))
}
