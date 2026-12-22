//! Songs into the server's playlists: a write in the background that ends as a load, so QML
//! learns by `loaded` (kind `toPlaylist`) that it went through or why not.

use super::{Core, Kind, Loaded};

impl Core {
    /// Appends `ids` to the playlist `id`. Returns the id its report carries.
    pub(crate) fn add_to_playlist(&mut self, id: &str, ids: Vec<String>) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::ToPlaylist, move |library| {
            let done = library.add_to_playlist(&id, &ids);
            Loaded::Added(done.map_err(|why| why.to_string()))
        })
    }

    /// Makes a playlist called `name` of `ids`. Returns the id its report carries.
    pub(crate) fn new_playlist(&mut self, name: &str, ids: Vec<String>) -> i32 {
        let name = name.to_string();
        self.spawn(Kind::ToPlaylist, move |library| {
            let done = library.create_playlist(&name, &ids);
            Loaded::Added(done.map(|_| ()).map_err(|why| why.to_string()))
        })
    }
}
