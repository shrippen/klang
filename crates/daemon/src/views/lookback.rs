//! What "Looking back" gets: songs, artists and the hours that had music.

use klang_player::{HeardArtist, HeardHour, HeardSong, LookBack};
use serde_json::{Value, json};

/// {from, to, first, before, songCount, songs: [{id, title, artist, albumId, album, cover,
/// duration, plays, seconds}], artists: [{id, name, plays, seconds}], hours: [{at,
/// seconds}]}. Times are Unix seconds; `first` and `before` may be null.
pub(crate) fn look_back(back: &LookBack) -> Value {
    let songs: Vec<Value> = back.songs.iter().map(song).collect();
    let artists: Vec<Value> = back.artists.iter().map(artist).collect();
    let hours: Vec<Value> = back.hours.iter().map(hour).collect();

    json!({
        "from": back.from,
        "to": back.to,
        "first": back.first,
        "before": back.before,
        "songCount": back.song_count,
        "songs": songs,
        "artists": artists,
        "hours": hours,
    })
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

fn hour(heard: &HeardHour) -> Value {
    json!({"at": heard.at, "seconds": heard.seconds})
}
