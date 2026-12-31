//! What "Looking back" gets: songs, artists, albums and the hours that had music.

use klang_player::{HeardAlbum, HeardArtist, HeardBy, HeardHour, HeardSong, LookBack};
use serde_json::{Value, json};

/// {by, unread, from, to, first, before, songCount, songs: [{id, title, artist, albumId, album, cover,
/// duration, plays, seconds}], artists: [{id, name, plays, seconds}], albums: [{id, name,
/// artist, cover, plays, seconds}], hours: [{at, seconds}]}. Times are Unix seconds; `first` and `before` may be null.
pub(crate) fn look_back(back: &LookBack) -> Value {
    let songs: Vec<Value> = back.songs.iter().map(song).collect();
    let artists: Vec<Value> = back.artists.iter().map(artist).collect();
    let albums: Vec<Value> = back.albums.iter().map(album).collect();
    let hours: Vec<Value> = back.hours.iter().map(hour).collect();

    json!({
        "by": by(back.by),
        "unread": back.unread,
        "from": back.from,
        "to": back.to,
        "first": back.first,
        "before": back.before,
        "songCount": back.song_count,
        "songs": songs,
        "artists": artists,
        "albums": albums,
        "hours": hours,
    })
}

pub(super) fn by(by: HeardBy) -> &'static str {
    match by {
        HeardBy::Navidrome => "navidrome",
        HeardBy::TooOld => "tooOld",
        HeardBy::Plain => "plain",
        HeardBy::Empty => "empty",
        HeardBy::Away => "away",
        HeardBy::Refused => "refused",
        HeardBy::Closed => "closed",
        HeardBy::Unread => "unread",
    }
}

fn song(heard: &HeardSong) -> Value {
    let song = &heard.song;
    json!({
        "id": song.id,
        "title": song.title,
        "artist": song.artist,
        "albumId": song.album_id,
        "album": song.album,
        "cover": song.cover,
        "duration": song.duration_s,
        "plays": heard.plays,
        "seconds": heard.seconds,
    })
}

fn artist(heard: &HeardArtist) -> Value {
    json!({"id": heard.id, "name": heard.name, "plays": heard.plays, "seconds": heard.seconds})
}

fn album(heard: &HeardAlbum) -> Value {
    let album = &heard.album;
    json!({
        "id": album.id,
        "name": album.name,
        "artist": album.artist,
        "cover": album.cover,
        "plays": heard.plays,
        "seconds": heard.seconds,
    })
}

fn hour(heard: &HeardHour) -> Value {
    json!({"at": heard.at, "seconds": heard.seconds})
}
