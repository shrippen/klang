//! The person's playlists on the server.

use klang_navidrome::{Playlist, Song};

use super::{Error, Library};

impl Library {
    /// The person's playlists, smart ones too.
    pub fn playlists(&self) -> Result<Vec<Playlist>, Error> {
        self.source()?.playlists()
    }

    /// A playlist with its songs in order.
    pub fn playlist(&self, id: &str) -> Result<(Playlist, Vec<Song>), Error> {
        let (list, songs) = self.source()?.playlist(id)?;
        self.names.saw_songs(&songs);

        Ok((list, songs))
    }

    /// Makes a playlist of `song_ids`. The library keeps no playlist cache, so the next
    /// `playlists` call sees it.
    pub fn create_playlist(&self, name: &str, song_ids: &[String]) -> Result<Playlist, Error> {
        self.source()?.create_playlist(name, song_ids)
    }

    /// Appends `song_ids` to a playlist.
    pub fn add_to_playlist(&self, id: &str, song_ids: &[String]) -> Result<(), Error> {
        self.source()?.add_to_playlist(id, song_ids)
    }

    pub fn rename_playlist(&self, id: &str, name: &str) -> Result<(), Error> {
        self.source()?.rename_playlist(id, name)
    }

    pub fn delete_playlist(&self, id: &str) -> Result<(), Error> {
        self.source()?.delete_playlist(id)
    }

    /// Takes the song `song_id` at place `index` (from 0) out of a playlist. Refused with
    /// `PlaylistChanged` if the list no longer has that song there.
    pub fn remove_from_playlist(&self, id: &str, index: usize, song_id: &str) -> Result<(), Error> {
        self.ids_with(id, index, song_id)?;

        self.source()?.remove_from_playlist(id, index)
    }

    /// Moves the song `song_id` at place `from` to place `to` of a playlist (as the list
    /// stands after the move). Reads the list first: the server has no move. Refused as
    /// `remove_from_playlist` is.
    pub fn move_in_playlist(
        &self,
        id: &str,
        from: usize,
        to: usize,
        song_id: &str,
    ) -> Result<(), Error> {
        let mut ids = self.ids_with(id, from, song_id)?;
        if to >= ids.len() {
            return Err(Error::NotFound);
        }
        let moved = ids.remove(from);
        ids.insert(to, moved);

        self.source()?.set_playlist_songs(id, &ids)
    }

    /// The song ids of a playlist, if `song_id` is at place `at`.
    fn ids_with(&self, id: &str, at: usize, song_id: &str) -> Result<Vec<String>, Error> {
        let (_, songs) = self.source()?.playlist(id)?;
        let ids: Vec<String> = songs.into_iter().map(|song| song.id).collect();
        if ids.get(at).map(String::as_str) != Some(song_id) {
            return Err(Error::PlaylistChanged);
        }

        Ok(ids)
    }
}
