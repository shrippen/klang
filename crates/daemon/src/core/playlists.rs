//! The server's playlists: the lists and their songs, and the rules of smart ones. Songs put
//! into them and edits of them are writes in the background that end as a load, so QML learns by
//! `loaded` (kind `toPlaylist`) that they went through or why not.

use klang_player::{Library, LibraryError, Rules};

use super::{Arrived, Brought, Core, Kind, Loaded, NO_PLAYER, Outcome, Update, tell};

impl Core {
    /// Appends `ids` to the playlist `id`. Returns the id its report carries.
    pub(crate) fn add_to_playlist(&mut self, id: &str, ids: Vec<String>) -> i32 {
        let id = id.to_string();
        self.write(move |library| reported(library.add_to_playlist(&id, &ids)))
    }

    /// Makes a playlist called `name` of `ids`. Returns the id its report carries.
    pub(crate) fn new_playlist(&mut self, name: &str, ids: Vec<String>) -> i32 {
        let name = name.to_string();
        self.write(move |library| reported(library.create_playlist(&name, &ids).map(|_| ())))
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

    /// The rules of the playlist `id`; without one, of a playlist to be made.
    pub(crate) fn load_rules(&mut self, id: Option<String>) -> i32 {
        let yes = self.settings.get().navidrome.plain_login;
        self.spawn(Kind::Rules, move |library| {
            library.allow_plain_login(&yes);
            let page = library.rules_page(id.as_deref()).map_err(|e| e.to_string());
            page.map(|page| Brought::rules(id.as_deref().unwrap_or_default(), &page))
        })
    }

    /// Writes `rules` (JSON) and `name` to the playlist `id`, or makes one of them.
    pub(crate) fn save_rules(&mut self, id: Option<String>, name: &str, rules: String) -> i32 {
        let name = name.to_string();
        let yes = self.settings.get().navidrome.plain_login;
        self.write(move |library| {
            library.allow_plain_login(&yes);
            let rules: Rules = serde_json::from_str(&rules).map_err(|why| why.to_string())?;
            reported(match id {
                Some(id) => library.update_smart(&id, &name, &rules),
                None => library.create_smart(&name, &rules),
            })
        })
    }

    /// Runs `write` at once. Unlike a load it never waits for the player: one that opens
    /// later must not do what the person was told had failed.
    fn write(&mut self, write: impl FnOnce(Library) -> Loaded + Send + 'static) -> i32 {
        let ticket = self.book.ticket(Kind::ToPlaylist);
        let Some(library) = self.library() else {
            let why = self.book.no_player().unwrap_or(NO_PLAYER).to_string();
            self.pending.push(Update::Trouble(why.clone()));
            self.pending
                .push(tell::loaded(ticket, Outcome::Failed(why)));
            return ticket.id;
        };
        let results = self.loads.0.clone();
        std::thread::spawn(move || {
            let _ = results.send(Arrived::Load(ticket, write(library)));
        });
        ticket.id
    }

    /// The person's playlists, smart ones too.
    pub(crate) fn load_playlists(&mut self) -> i32 {
        self.spawn(Kind::Playlists, move |library| {
            let lists = library.playlists().map(Brought::playlists);
            lists.map_err(|e| e.to_string())
        })
    }

    pub(crate) fn load_playlist(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Playlist, move |library| {
            let page = library.playlist(&id).map(Brought::playlist);
            page.map_err(|e| e.to_string())
        })
    }
}

fn reported(done: Result<(), LibraryError>) -> Loaded {
    done.map(|()| Brought::added())
        .map_err(|why| why.to_string())
}
