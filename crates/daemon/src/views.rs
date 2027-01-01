//! The player's values as the JSON the QML pages read. Names are camelCase for QML.

use klang_player::connect::{Check, Checks, Problem};
use klang_player::history::{Heard, Missing};
use klang_player::{
    AirState, Denied, Device, Format, HaptikStatus, Headphone, HeadphoneProfile, Held, NotAlone,
    Opened, OutputDevice, Sharing, Tempo,
};
use klang_player::{
    Album, Artist, ArtistInfo, Begun, Genre, Guest, Handover, History, Hits, InternetRadio, Listed,
    Made, OnAir, Person, Playlist, Queue, Reason, Release, Rest, RulesPage, Song, Sound, Station,
    Status, Undo, What, days_from_civil, today,
};
use klang_player::{
    KeptStation, RadioDirectory, RadioFound, RadioKind, RadioOrigin, RadioPlace, RadioStation,
    RadioWire,
};
use serde_json::{Value, json};

use crate::lang::Lang;

mod diary;
mod head;
mod lookback;
mod path;
mod song_pages;

pub(crate) use diary::diary;
pub(crate) use lookback::look_back;
pub(crate) use song_pages::{fine_wave, grid, lyrics, wave};

fn people(people: &[Person]) -> Vec<Value> {
    let named = |p: &Person| json!({"id": p.id, "name": p.name});
    people.iter().map(named).collect()
}

pub(crate) fn song(song: &Song) -> Value {
    let mut value = json!({
        "id": song.id,
        "title": song.title,
        "artist": song.artist,
        "album": song.album,
        "albumId": song.album_id,
        "year": song.year,
        "genre": song.genre,
        "genres": song.genres,
        "artists": people(&song.artists),
        "albumArtists": people(&song.album_artists),
        "contributors": song.contributors.iter().map(|c| json!({
            "role": c.role,
            "subRole": c.sub_role,
            "id": c.person.id,
            "name": c.person.name,
        })).collect::<Vec<_>>(),
        "duration": song.duration_s,
        "track": song.track,
        "disc": song.disc,
        "bpm": song.bpm,
        "plays": song.play_count,
        "starred": song.starred,
        "rating": song.rating,
        "cover": song.cover,
        "file": json!({
            "format": (!song.suffix.is_empty()).then_some(&song.suffix),
            "bitrate": song.bit_rate,
            "rate": song.sampling_rate,
            "depth": song.bit_depth,
            "channels": song.channels,
        }),
        "loudness": song.gain.map(|gain| json!({
            "trackGain": gain.track_db,
            "trackPeak": gain.track_peak,
            "albumGain": gain.album_db,
            "albumPeak": gain.album_peak,
        })),
    });
    add_classic(&mut value, song);
    value
}

/// Work and movement of a classical song; other songs, the most, have no such keys.
fn add_classic(value: &mut Value, song: &Song) {
    let movements = song.movements.iter();
    let movements =
        movements.map(|one| json!({"name": one.name, "number": one.number, "count": one.count}));
    add_said(
        value,
        [
            ("works", json!(song.works)),
            ("movements", movements.collect()),
        ],
    );
}

pub(crate) fn sound(sound: &Sound) -> Value {
    let mut value = song(&sound.song);
    value["energy"] = json!(sound.energy);
    value["valence"] = json!(sound.valence);
    value["bpm"] = json!(sound.bpm);
    value
}

pub(crate) fn album(album: &Album, songs: &[Song]) -> Value {
    let mut value = json!({
        "id": album.id,
        "name": album.name,
        "artist": album.artist,
        "artistId": album.artist_id,
        "year": album.year,
        "genre": album.genre,
        "duration": album.duration_s,
        "plays": album.play_count,
        "lastDays": album.played.as_deref().and_then(days_since),
        "starred": album.starred,
        "rating": album.rating,
        "cover": album.cover,
        "songs": songs.iter().map(song).collect::<Vec<_>>(),
    });
    add_release(&mut value, &album.release);
    value
}

/// The keys of what the release says; what it does not say has none.
fn add_release(value: &mut Value, of: &Release) {
    let discs = of.disc_titles.iter();
    let discs = discs.map(|one| json!({"disc": one.disc, "title": one.title}));
    let fields = [
        ("version", json!(of.version)),
        ("types", json!(of.types)),
        ("labels", json!(of.labels)),
        ("originalYear", json!(of.original_year)),
        ("releaseYear", json!(of.year)),
        ("discs", discs.collect()),
        ("genres", json!(of.genres)),
        ("moods", json!(of.moods)),
        ("compilation", json!(of.compilation)),
    ];
    add_said(value, fields);
}

/// Each field under its key, if it says something.
fn add_said<const N: usize>(value: &mut Value, fields: [(&str, Value); N]) {
    for (key, field) in fields.into_iter().filter(|(_, field)| says(field)) {
        value[key] = field;
    }
}

fn says(field: &Value) -> bool {
    match field {
        Value::Null => false,
        Value::Bool(set) => *set,
        Value::String(text) => !text.is_empty(),
        Value::Array(entries) => !entries.is_empty(),
        _ => true,
    }
}

/// {id, notes}: the notes on album `id` as plain text, "" if there are none.
pub(crate) fn album_notes(id: &str, notes: &str) -> Value {
    json!({"id": id, "notes": notes})
}

/// Albums as a list shows them: without their songs.
pub(crate) fn albums(albums: &[Album]) -> Value {
    albums.iter().map(|one| album(one, &[])).collect()
}

/// The outputs to choose from: [{id, name, isDefault, channels, exclusive}], `exclusive`
/// saying the card can be had alone.
pub(crate) fn outputs(outputs: &[OutputDevice]) -> Value {
    outputs
        .iter()
        .map(|one| {
            json!({"id": one.id, "name": one.name, "isDefault": one.is_default,
                "channels": one.channels, "exclusive": one.alone})
        })
        .collect()
}

/// The genres by name: [{name, albums}], `albums` being how many albums the genre has.
pub(crate) fn genres(genres: &[Genre]) -> Value {
    genres
        .iter()
        .map(|one| json!({"name": one.name, "albums": one.album_count}))
        .collect()
}

/// {heard, added}, each as in `albums`.
pub(crate) fn lately(heard: &[Album], added: &[Album]) -> Value {
    json!({"heard": albums(heard), "added": albums(added)})
}

/// Albums as in `albums`, each with its `reason`.
pub(crate) fn picks(picks: &[(Reason, Album)]) -> Value {
    let one = |(reason, picked): &(Reason, Album)| {
        let mut value = album(picked, &[]);
        value["reason"] = json!(match reason {
            Reason::Often => "often",
            Reason::LongAgo => "longAgo",
            Reason::Barely => "barely",
        });
        value
    };
    picks.iter().map(one).collect()
}

/// {id, name, count, cover, starred, rating}; `count` is the number of albums.
fn artist(artist: &Artist) -> Value {
    json!({
        "id": artist.id,
        "name": artist.name,
        "count": artist.album_count,
        "cover": artist.cover,
        "starred": artist.starred,
        "rating": artist.rating,
    })
}

/// What an artist's page shows; the info and the top songs stay empty if the server has none.
#[derive(Default)]
pub(crate) struct ArtistPage {
    pub(crate) artist: Artist,
    pub(crate) albums: Vec<Album>,
    pub(crate) info: ArtistInfo,
    pub(crate) top: Vec<Song>,
}

impl ArtistPage {
    /// How much the page has to show: an artist only on others' albums still has songs.
    pub(crate) fn shown(&self) -> usize {
        let bio = usize::from(!self.info.biography.is_empty());
        self.albums.len() + self.top.len() + self.info.similar.len() + bio
    }
}

/// An artist with their `albums`, `bio` (plain text), `similar` ([{id, name, cover}]) and
/// `top` songs. The picture is `cover`.
pub(crate) fn artist_page(page: &ArtistPage) -> Value {
    let mut value = artist(&page.artist);
    let similar = page.info.similar.iter();
    value["albums"] = albums(&page.albums);
    value["bio"] = json!(page.info.biography);
    value["similar"] = similar
        .map(|one| json!({"id": one.id, "name": one.name, "cover": one.cover}))
        .collect();
    value["top"] = page.top.iter().map(song).collect();
    value
}

/// {id, name, comment, owner, count, duration, cover, readonly}; `count` is the number of songs.
fn playlist(list: &Playlist) -> Value {
    json!({
        "id": list.id,
        "name": list.name,
        "comment": list.comment,
        "owner": list.owner,
        "count": list.song_count,
        "duration": list.duration_s,
        "cover": list.cover,
        "readonly": list.readonly,
    })
}

pub(crate) fn playlists(lists: &[Playlist]) -> Value {
    lists.iter().map(playlist).collect()
}

/// A playlist with its `songs`.
pub(crate) fn playlist_page(of: &Playlist, songs_of: &[Song]) -> Value {
    let mut value = playlist(of);
    value["songs"] = songs_of.iter().map(song).collect();
    value
}

/// {id, songs}: what would fit the playlist `id`.
pub(crate) fn suggestions(id: &str, songs: &[Song]) -> Value {
    json!({"id": id, "songs": songs.iter().map(song).collect::<Vec<_>>()})
}

/// {id, name, editable, bpm, rules}; `rules` null for a playlist to be made or one whose
/// rules klang cannot express (`editable` false).
pub(crate) fn rules(id: &str, page: &RulesPage) -> Value {
    json!({
        "id": id,
        "name": page.name,
        "editable": page.editable,
        "bpm": page.bpm,
        "plain": page.plain,
        "rules": page.rules,
    })
}

/// {songs, albums, artists}, each best first.
pub(crate) fn hits(found: &Hits) -> Value {
    json!({
        "songs": found.songs.iter().map(song).collect::<Vec<_>>(),
        "albums": albums(&found.albums),
        "artists": found.artists.iter().map(artist).collect::<Vec<_>>(),
    })
}

/// {by, unread, rows}, `by` and `unread` as for "Looking back"; one row per album heard in
/// a year: {year, albumId, hours, state, album, artist, songs,
/// trackIds, reason}. `state` is ok, gone (the server no longer has the album), failed
/// (`reason` says why) or others (the small albums of a year together, without an id); `songs` are best first, `trackIds` in the album's order.
pub(crate) fn history(history: &History<Heard>) -> Value {
    let rows: Vec<Value> = history.rows.iter().map(heard).collect();
    json!({"by": lookback::by(history.by), "unread": history.unread, "rows": rows})
}

fn heard(row: &Heard) -> Value {
    let mut value = json!({
        "year": row.share.year,
        "albumId": row.share.album_id,
        "hours": row.share.hours,
        "state": "ok",
        "reason": "",
        "album": "",
        "artist": "",
        "songs": [],
        "trackIds": [],
    });
    match &row.album {
        Ok(found) => {
            value["album"] = json!(found.album.name);
            value["artist"] = json!(found.album.artist);
            value["songs"] = found.best.iter().map(song).collect();
            value["trackIds"] = found.tracks.iter().map(|song| json!(song.id)).collect();
        }
        Err(Missing::Gone) => value["state"] = json!("gone"),
        Err(Missing::Others) => value["state"] = json!("others"),
        Err(Missing::Failed(why)) => {
            value["state"] = json!("failed");
            value["reason"] = json!(why);
        }
    }
    value
}

fn made(made: &Made) -> Value {
    match made {
        Made::Gapless => json!({"by": "gapless"}),
        Made::Crossfade { why } => json!({"by": "crossfade", "why": why}),
        Made::Server {
            style,
            tempo_from,
            tempo_to,
        } => json!({
            "by": "server",
            "style": style.name(),
            "tempoFrom": tempo_from,
            "tempoTo": tempo_to,
        }),
        Made::Here => json!({"by": "here"}),
        Made::HereShifted { semitones } => json!({"by": "here", "semitones": semitones}),
    }
}

/// {from: {id, title}, to: {id, title}, path: [[t, from, to]]}: the second of each song
/// heard `t` seconds into the mix; see `klang_player::Handover`.
fn mix(mix: &Handover) -> Value {
    let named = |song: &Song| json!({"id": song.id, "title": song.title});
    let path: Vec<[f64; 3]> = mix.path.iter().map(|p| [p.t, p.from_s, p.to_s]).collect();
    json!({"from": named(&mix.from), "to": named(&mix.to), "path": path})
}

/// {kind: "off" | "after" | "song", left: seconds until the fade or null}.
fn sleep(rest: Rest) -> Value {
    match rest {
        Rest::Off => json!({"kind": "off", "left": null}),
        Rest::Left(left) => json!({"kind": "after", "left": left}),
        Rest::SongEnd => json!({"kind": "song", "left": null}),
    }
}

pub(crate) fn status(status: &Status) -> Value {
    json!({
        "song": status.song.as_ref().map(song),
        "next": status.next.as_ref().map(|(next, how)| {
            json!({"song": song(next), "made": made(how), "mix": status.coming.as_ref().map(mix)})
        }),
        "mixed": status.mixed.as_ref().map(mix),
        "position": status.position_s,
        "ahead": status.ahead_s,
        "length": status.length_s,
        "paused": status.paused,
        "scene": status.scene,
        "ambience": status.ambience,
        "rests": status.rests,
        "station": status.station.map(Station::id),
        "onAir": status.on_air.as_ref().map(on_air),
        "airWaits": status.air_waits.as_ref().map(on_air),
        "sleep": sleep(status.sleep),
        "tempo": status.tempo.map(Tempo::percent),
        "repeat": status.queue.repeat().name(),
        "guests": status.takes_guests,
        "undo": undo(status.undo.as_deref()),
        "mixing": status.mixing,
        "skipWaits": status.skip_waits,
        "layout": serde_json::to_value(status.layout).unwrap_or(Value::Null),
        "binaural": status.binaural,
        "output": status.output.as_ref().map(opened),
        "path": status.path.as_ref().map(path::path),
        "notExclusive": status.not_alone.map(not_alone),
        "eqFor": status.eq_device.as_ref().map(|device| json!({"id": device.id, "name": device.name})),
        "haptik": status.haptik.as_ref().map(haptik),
        "head": head::head(&status.head),
        "voices": status.voices.iter().map(|(id, level, heard)| json!({"id": id, "level": level, "heard": heard})).collect::<Vec<_>>(),
    })
}

/// "busy" | "reserved" | "no-card" | "taken" | "failed": why the card is not open alone.
fn not_alone(why: NotAlone) -> &'static str {
    match why {
        NotAlone::Denied(Denied::Busy) => "busy",
        NotAlone::Denied(Denied::Reserved) => "reserved",
        NotAlone::Denied(Denied::NoCard) => "no-card",
        NotAlone::Taken => "taken",
        NotAlone::Failed => "failed",
    }
}

/// {id, held: "asked" | "fallback", sharing: "shared" | "exclusive", rate (Hz),
/// format: "f32" | "i32" | "i24" | "i16"}: the output open and whether it is the chosen one.
fn opened(open: &Opened) -> Value {
    let held = match open.held {
        Held::Asked => "asked",
        Held::Fallback => "fallback",
    };
    let sharing = match open.sharing {
        Sharing::Shared => "shared",
        Sharing::Exclusive => "exclusive",
    };
    let format = match open.format {
        Format::F32 => "f32",
        Format::I32 => "i32",
        Format::I24 => "i24",
        Format::I16 => "i16",
    };
    json!({"id": open.id, "held": held, "sharing": sharing, "rate": open.rate, "format": format})
}

/// [{id, name, cover, homePage}]: without the addresses.
pub(crate) fn radios(radios: &[InternetRadio]) -> Value {
    let one = |radio: &InternetRadio| json!({"id": radio.id, "name": radio.name, "cover": radio.cover, "homePage": radio.home_page});
    Value::from(radios.iter().map(one).collect::<Vec<_>>())
}

/// [{id, name, country, kind: "town"|"area", lat, lon, stations}], the most stations first.
/// A "town" is a point on the globe, an "area" only a country, state or region.
pub(crate) fn places(directory: &RadioDirectory, lang: Lang) -> Value {
    let one = |place: &RadioPlace| {
        let german = place.german.as_deref().filter(|_| lang == Lang::German);
        let kind = match place.kind {
            RadioKind::Town => "town",
            RadioKind::Country | RadioKind::State | RadioKind::Region => "area",
        };
        json!({
            "id": place.id,
            "name": german.unwrap_or(&place.name),
            "country": place.country,
            "kind": kind,
            "lat": place.lat,
            "lon": place.lon,
            "stations": place.stations.len(),
        })
    };
    Value::from(directory.places.iter().map(one).collect::<Vec<_>>())
}

/// {id, stations: [{id, name, tags, codec, bitrate, secure}]}: without the addresses; the
/// encrypted ones first, each half as the list has them, the busiest first.
pub(crate) fn place(directory: &RadioDirectory, place: &RadioPlace) -> Value {
    let listed = place.stations.iter().map(|&i| &directory.stations[i]);
    let mut stations: Vec<&RadioStation> = listed.collect();
    stations.sort_by_key(|station| station.wire != RadioWire::Secure);

    let stations: Vec<Value> = stations.into_iter().map(station_row).collect();
    json!({"id": place.id, "stations": stations})
}

fn station_row(station: &RadioStation) -> Value {
    let tags: Vec<&str> = station.tags.split(',').map(str::trim).collect();
    let tags: Vec<&str> = tags.into_iter().filter(|tag| !tag.is_empty()).collect();
    json!({
        "id": station.id,
        "name": station.name,
        "tags": tags,
        "codec": station.codec,
        "bitrate": station.bitrate,
        "secure": station.wire == RadioWire::Secure,
    })
}

/// {text, places: [id], stations: [{.., placeId}]}: what a search for `text` found, the
/// stations as in `place`.
pub(crate) fn place_hits(directory: &RadioDirectory, text: &str, found: &RadioFound) -> Value {
    let places = found.places.iter().map(|&i| &directory.places[i].id);
    let station = |&i: &usize| {
        let station = &directory.stations[i];
        let mut json = station_row(station);
        json["placeId"] = json!(directory.places[station.place].id);
        json
    };
    let stations: Vec<Value> = found.stations.iter().map(station).collect();
    json!({"text": text, "places": places.collect::<Vec<_>>(), "stations": stations})
}

/// {text, hits: [{id, vendor, model, profiles: [{author, details, preamp, bands, cut,
/// unknown}]}]}: `cut` bands had no room, `unknown` kinds klang's equalizer lacks.
pub(crate) fn headphones(text: &str, hits: &[Headphone]) -> Value {
    let profile = |profile: &HeadphoneProfile| {
        json!({
            "author": profile.author,
            "details": profile.details,
            "preamp": profile.preamp_db,
            "bands": profile.bands,
            "cut": profile.cut,
            "unknown": profile.unknown,
        })
    };
    let hit = |one: &Headphone| {
        json!({
            "id": one.id,
            "vendor": one.vendor,
            "model": one.model,
            "profiles": one.profiles.iter().map(profile).collect::<Vec<_>>(),
        })
    };

    json!({"text": text, "hits": hits.iter().map(hit).collect::<Vec<_>>()})
}

/// [{id, kept, ids, name, placeId, place, country, gone}] as `kept` has them. Against `list`
/// an entry is the station `Directory::first_of` says: it takes its names and ids, `kept`
/// stays the id it is dropped by, and two entries of one station are one row. One the list
/// no longer has is `gone`. Without a list the file's names stand. `ids`: what the window may
/// meet the station by, those the list has for it now.
pub(crate) fn kept(kept: &[KeptStation], list: Option<&RadioDirectory>, lang: Lang) -> Value {
    let german = lang == Lang::German;
    // The stations an entry has its own id at: its row is theirs, not one's that only another
    // id leads there, so that dropping the row drops what it shows.
    let own = |kept: &KeptStation| list?.first_of([kept.id.as_str()]).map(|s| s.id);
    let owned: Vec<String> = kept.iter().filter_map(own).collect();
    let mut rows: Vec<Value> = Vec::new();
    // (station, entry) of the entries without a row of their own.
    let mut folded: Vec<(String, &str)> = Vec::new();
    for kept in kept {
        let place = kept.place_german.as_ref().filter(|_| german);
        let mut row = json!({
            "id": kept.id,
            "kept": kept.id,
            "ids": [kept.id],
            "name": kept.name,
            "placeId": kept.place_id,
            "place": place.unwrap_or(&kept.place),
            "country": kept.country,
            "gone": list.is_some(),
        });
        let found = list.and_then(|list| list.first_of(kept.ids()).map(|s| (list, s)));
        if let Some((list, station)) = found {
            let taken = own(kept).is_none() && owned.contains(&station.id);
            if taken || rows.iter().any(|row| row["id"] == station.id.as_str()) {
                folded.push((station.id.clone(), &kept.id));
                continue;
            }
            let place = &list.places[station.place];
            let name = place.german.as_ref().filter(|_| german);
            let ids: Vec<&String> = std::iter::once(&station.id).chain(&station.also).collect();
            row["id"] = json!(station.id);
            row["ids"] = json!(ids);
            row["name"] = json!(station.name);
            row["placeId"] = json!(place.id);
            row["place"] = json!(name.unwrap_or(&place.name));
            row["country"] = json!(place.country);
            row["gone"] = json!(false);
        }
        rows.push(row);
    }
    also(&mut rows, folded);
    Value::from(rows)
}

/// Names at each row, as `also`, the other entries kept of its station: they move with it.
fn also(rows: &mut [Value], folded: Vec<(String, &str)>) {
    for (station, id) in folded {
        let Some(row) = rows.iter_mut().find(|row| row["id"] == station.as_str()) else {
            continue;
        };
        match row["also"].as_array_mut() {
            Some(also) => also.push(id.into()),
            None => row["also"] = json!([id]),
        }
    }
}

/// {id, name, cover, homePage, state, title, song, why, station, placeId, held, behind,
/// marks}; `why` is "" while all is well. `held`: seconds on tape, 0 without one; `behind`:
/// seconds behind live; `marks`: [{at, title}], `at` seconds after the oldest held.
fn on_air(air: &OnAir) -> Value {
    let state = match air.state {
        AirState::Connecting => "connecting",
        AirState::Playing => "playing",
        AirState::Buffering => "buffering",
        AirState::Retrying => "retrying",
        AirState::Paused => "paused",
        AirState::Failed => "failed",
    };
    let (station, place) = match &air.origin {
        RadioOrigin::Server => (None, None),
        RadioOrigin::Listed { place } => (Some(&air.id), Some(place)),
    };
    let tape = air.tape.as_ref();
    let marks: Vec<Value> = tape
        .iter()
        .flat_map(|tape| &tape.marks)
        .map(|mark| json!({ "at": mark.at_s, "title": mark.title }))
        .collect();
    json!({
        "held": tape.map_or(0.0, |tape| tape.held_s),
        "behind": tape.map_or(0.0, |tape| tape.behind_s),
        "marks": marks,
        "id": air.id,
        "name": air.name,
        "cover": air.cover,
        "homePage": air.home_page,
        "state": state,
        "title": air.title,
        "song": air.song.as_ref().map(song),
        "why": air.why,
        "station": station,
        "placeId": place,
    })
}

/// {playing: key or null, waits: seconds or null, entries: [{key, broken, next, guest, song}]}, in
/// playing order. `guest`: null, or why the DJ chose the song (`Guest::name`).
pub(crate) fn queue(queue: &Queue) -> Value {
    let entries: Vec<Value> = queue
        .entries()
        .iter()
        .map(|entry| {
            let guest = entry.guest.map(Guest::name);
            json!({"key": entry.key, "broken": entry.broken, "next": entry.next, "guest": guest, "song": song(&entry.song)})
        })
        .collect();
    json!({"playing": queue.playing(), "waits": queue.waits(), "entries": entries})
}

/// What a queue is: its kind, the song it is named after, how many songs (`songs` only).
fn named(what: What<'_>) -> (&'static str, Option<&Song>, Option<usize>) {
    match what {
        What::Album(of) => ("album", Some(of), None),
        What::Radio(after) => ("radio", Some(after), None),
        What::Songs(count) => ("songs", None, Some(count)),
    }
}

/// {kind, count, named} of the queue an undo brings back, or null.
fn undo(undo: Option<&Undo>) -> Value {
    let Some(undo) = undo else {
        return Value::Null;
    };
    let (kind, named, count) = named(undo.what());
    json!({"kind": kind, "count": count, "named": named.map(song)})
}

/// The stations on the dial: [{id, kind: "mix"|"decade"|"mood", songs?}]; the window names
/// them.
pub(crate) fn stations(listed: &[Listed]) -> Value {
    let one = |listed: &Listed| {
        let kind = match listed.station {
            Station::Mixed | Station::Loved | Station::Fresh | Station::Dusty => "mix",
            Station::Decade(_) => "decade",
            Station::Mood(_) => "mood",
        };
        let mut value = json!({"id": listed.station.id(), "kind": kind});
        if let Some(songs) = listed.songs {
            value["songs"] = json!(songs);
        }
        value
    };
    listed.iter().map(one).collect()
}

/// The queues laid aside: [{id, kind, count, named, song, position, from?, changed?}]. `named` is the song its
/// name comes from (one of the album, the radio's first), none for `songs`; `song` the one it
/// waits at. `from` (a device) and `changed` (Unix seconds): only for one from the server.
pub(crate) fn begun(begun: &[Begun]) -> Value {
    let one = |begun: &Begun| {
        let (kind, named, count) = named(begun.what());
        let mut value = json!({
            "id": begun.id,
            "kind": kind,
            "count": count,
            "named": named.map(song),
            "song": begun.song().map(song),
            "position": begun.position_s(),
        });
        if let Some(device) = begun.device() {
            value["from"] = json!(device);
            value["changed"] = json!(begun.saved_at());
        }
        value
    };
    begun.iter().map(one).collect()
}

fn haptik(status: &HaptikStatus) -> Value {
    match status {
        HaptikStatus::Connecting => json!({"state": "connecting"}),
        HaptikStatus::Connected => json!({"state": "connected"}),
        HaptikStatus::Disconnected { why, retry_in } => {
            json!({"state": "disconnected", "why": why, "retryIn": retry_in.as_secs()})
        }
    }
}

/// The devices Intiface lists: [{index, name, now}].
pub(crate) fn devices(devices: &[Device]) -> Value {
    let devices: Vec<Value> = devices
        .iter()
        .map(|device| json!({"index": device.index, "name": device.name, "now": device.now}))
        .collect();
    Value::from(devices)
}

/// One server's answer: {state: ok|off|failed|checking, problem, detail}; `ok` with
/// `readable`, the address asked over http, and `https`, the address it leads to (null: none). The app puts
/// `problem` (missing, bad-address, unreachable, timed-out, rejected, answer) into words.
fn check(check: &Check) -> Value {
    let (problem, detail) = match check {
        Check::Ok => return json!({"state": "ok"}),
        Check::Readable { url, https } => {
            return json!({"state": "ok", "readable": url, "https": https});
        }
        Check::Off => return json!({"state": "off"}),
        Check::Failed(Problem::Missing) => ("missing", String::new()),
        Check::Failed(Problem::BadAddress) => ("bad-address", String::new()),
        Check::Failed(Problem::Unreachable) => ("unreachable", String::new()),
        Check::Failed(Problem::TimedOut) => ("timed-out", String::new()),
        Check::Failed(Problem::Rejected) => ("rejected", String::new()),
        Check::Failed(Problem::Answer(detail)) => ("answer", detail.clone()),
    };
    json!({"state": "failed", "problem": problem, "detail": detail})
}

/// {navidrome, audiomuse, player}: each server, and whether the player (sound device) opened.
pub(crate) fn checks(checks: &Checks, player: Option<&String>) -> Value {
    json!({
        "navidrome": check(&checks.navidrome),
        "audiomuse": check(&checks.audiomuse),
        "player": player.map_or(json!({"state": "ok"}), |why| json!({"state": "failed", "problem": "answer", "detail": why})),
    })
}

pub(crate) fn checking() -> Value {
    let asking = json!({"state": "checking"});
    json!({"navidrome": asking, "audiomuse": asking, "player": asking})
}

/// The demo has no servers to ask; only the player can fail.
pub(crate) fn demo_checks(player: Option<&String>) -> Value {
    checks(
        &Checks {
            navidrome: Check::Ok,
            audiomuse: Check::Ok,
        },
        player,
    )
}

/// Days from an ISO date (`2026-11-20` or `2026-11-20T…`) to today.
fn days_since(iso: &str) -> Option<i64> {
    let date = iso.get(..10)?;
    let mut parts = date.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    Some((today() - days_from_civil(year, month, day)).max(0))
}

#[cfg(test)]
mod tests;
