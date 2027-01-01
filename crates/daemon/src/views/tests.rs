use klang_player::DiscTitle;
use klang_player::history::{Found, YearShare};
use klang_player::{
    Change, Contributor, Denied, FadeStyle, FileFormat, Format, HeardBy, History, Movement,
    NotAlone, Origin, OutputDevice, ReplayGain, Samples, Sharing, SoundPath, Transcode,
};

use super::*;

#[test]
fn a_server_mix_reports_its_style_and_tempos() {
    let how = Made::Server {
        style: FadeStyle::EqBlend,
        tempo_from: Some(124.3),
        tempo_to: None,
    };
    assert_eq!(
        super::made(&how),
        json!({"by": "server", "style": "eq_blend", "tempoFrom": 124.3, "tempoTo": null})
    );
}

fn heard(album: &str, found: Result<Found, Missing>) -> Heard {
    let share = YearShare {
        year: 2025,
        album_id: album.into(),
        hours: 2.5,
    };
    Heard {
        share,
        album: found,
    }
}

fn track(id: &str, plays: u32) -> Song {
    Song {
        id: id.into(),
        play_count: plays,
        ..Song::default()
    }
}

fn own(rows: Vec<Heard>) -> History<Heard> {
    History {
        rows,
        by: HeardBy::default(),
        unread: 0,
    }
}

/// The names come from the album, the songs best first, the track ids in album order.
#[test]
fn a_history_row_carries_name_songs_and_tracks() {
    let found = Found {
        album: Album {
            name: "Night".into(),
            artist: "Ann".into(),
            ..Album::default()
        },
        best: vec![track("b", 3), track("a", 0)],
        tracks: vec![track("a", 0), track("b", 3)],
    };
    let row = &super::history(&own(vec![heard("x", Ok(found))]))["rows"][0];

    assert_eq!(row["state"], "ok");
    assert_eq!(row["album"], "Night");
    assert_eq!(row["artist"], "Ann");
    assert_eq!(row["hours"], 2.5);
    assert_eq!(row["songs"][0]["id"], "b");
    assert_eq!(row["trackIds"], json!(["a", "b"]));
}

/// A missing album says gone or failed with the reason, not just an empty name.
#[test]
fn a_missing_album_says_why() {
    let told = super::history(&own(vec![
        heard("x", Err(Missing::Gone)),
        heard("y", Err(Missing::Failed("timed out".into()))),
    ]));
    let rows = &told["rows"];

    assert_eq!(rows[0]["state"], "gone");
    assert_eq!(rows[1]["state"], "failed");
    assert_eq!(rows[1]["reason"], "timed out");
    assert_eq!(rows[1]["songs"], json!([]));
}

/// A page links each person by id and shows the instrument after the name.
#[test]
fn songs_carry_people_and_genres() {
    let who = |id: &str, name: &str| Person {
        id: id.into(),
        name: name.into(),
    };
    let song = Song {
        genres: vec!["Pop".into()],
        artists: vec![who("a1", "Ann")],
        album_artists: vec![who("a2", "Bo")],
        contributors: vec![Contributor {
            role: "performer".into(),
            sub_role: Some("synth".into()),
            person: who("a3", "Cy"),
        }],
        ..Song::default()
    };
    let value = super::song(&song);

    assert_eq!(value["genres"], json!(["Pop"]));
    assert_eq!(value["artists"], json!([{"id": "a1", "name": "Ann"}]));
    assert_eq!(value["albumArtists"][0]["name"], "Bo");
    assert_eq!(
        value["contributors"][0],
        json!({"role": "performer", "subRole": "synth", "id": "a3", "name": "Cy"})
    );
}

#[test]
fn a_song_carries_work_and_movement_only_if_it_has_them() {
    let bare = super::song(&Song::default());
    assert!(bare.get("works").is_none() && bare.get("movements").is_none());

    let song = Song {
        works: vec!["Fifth".into()],
        movements: vec![Movement {
            name: "Andante".into(),
            number: Some(2),
            count: None,
        }],
        ..Song::default()
    };
    let value = super::song(&song);

    assert_eq!(value["works"], json!(["Fifth"]));
    assert_eq!(
        value["movements"],
        json!([{"name": "Andante", "number": 2, "count": null}])
    );
}

#[test]
fn the_status_says_where_two_songs_meet() {
    let song = |id: &str| Song {
        id: id.into(),
        title: id.to_uppercase(),
        ..Song::default()
    };
    let mix = klang_player::Handover {
        from: song("a"),
        to: song("b"),
        path: vec![klang_player::Meeting {
            t: 0.0,
            from_s: 190.0,
            to_s: 4.0,
        }],
    };
    let status = Status {
        next: Some((song("b"), Made::Here)),
        coming: Some(mix.clone()),
        mixed: Some(mix),
        ..Status::default()
    };

    let told = super::status(&status);

    let met = json!({"from": {"id": "a", "title": "A"}, "to": {"id": "b", "title": "B"},
        "path": [[0.0, 190.0, 4.0]]});
    assert_eq!(told["next"]["mix"], met);
    assert_eq!(told["mixed"], met);
    assert_eq!(super::status(&Status::default())["mixed"], Value::Null);

    let moved = Status {
        next: Some((song("b"), Made::HereShifted { semitones: -1 })),
        ..Status::default()
    };
    let made = &super::status(&moved)["next"]["made"];
    assert_eq!(made, &json!({"by": "here", "semitones": -1}));
}

#[test]
fn the_status_says_whether_points_can_be_heard_binaurally() {
    let status = Status {
        binaural: true,
        ..Status::default()
    };
    assert_eq!(super::status(&status)["binaural"], true);
}

#[test]
fn the_status_says_what_output_is_open() {
    let status = Status {
        output: Some(Opened {
            id: "alsa:default".into(),
            held: Held::Fallback,
            sharing: Sharing::Shared,
            rate: 48_000,
            format: Format::F32,
        }),
        ..Status::default()
    };
    let told = super::status(&status);
    assert_eq!(
        told["output"],
        json!({"id": "alsa:default", "held": "fallback", "sharing": "shared", "rate": 48000, "format": "f32"})
    );
    assert_eq!(super::status(&Status::default())["output"], Value::Null);
}

/// The names are those `signalpath.js` reads.
#[test]
fn the_status_says_the_way_of_the_sound() {
    let path = SoundPath {
        origin: Origin::Song,
        file: FileFormat {
            codec: "FLAC",
            samples: Samples::Int(24),
            channels: 2,
            rate: 96_000,
        },
        transfer: Transcode::default(),
        volume: 0.5,
        correction: 1.0,
        curve_makeup: 4.5,
        changes: vec![Change::Limiter, Change::SleepTimer],
    };
    let status = Status {
        path: Some(path),
        ..Status::default()
    };

    assert_eq!(
        super::status(&status)["path"],
        json!({"origin": "song", "volume": 0.5, "levelDb": 0.0, "curveMakeupDb": 4.5, "changes": ["limiter", "sleep"],
            "file": {"codec": "FLAC", "samples": "int", "bits": 24, "channels": 2, "rate": 96000},
            "transfer": {"format": "original", "kbps": Transcode::default().kbps}})
    );
    assert_eq!(super::status(&Status::default())["path"], Value::Null);
}

#[test]
fn the_status_says_why_the_card_is_not_open_alone() {
    let told = |not_alone| {
        let status = Status {
            not_alone,
            ..Status::default()
        };
        super::status(&status)["notExclusive"].clone()
    };
    assert_eq!(told(None), Value::Null);
    for (why, word) in [
        (NotAlone::Denied(Denied::Busy), "busy"),
        (NotAlone::Denied(Denied::Reserved), "reserved"),
        (NotAlone::Denied(Denied::NoCard), "no-card"),
        (NotAlone::Taken, "taken"),
        (NotAlone::Failed, "failed"),
    ] {
        assert_eq!(told(Some(why)), word);
    }
}

#[test]
fn the_outputs_say_which_can_be_had_alone() {
    let one = |id: &str, alone| OutputDevice {
        id: id.into(),
        name: "Card".into(),
        is_default: false,
        channels: 2,
        alone,
    };
    let told = super::outputs(&[
        one("alsa:front:CARD=USB,DEV=0", true),
        one("alsa:pipewire", false),
    ]);
    assert_eq!(told[0]["exclusive"], true);
    assert_eq!(told[1]["exclusive"], false);
}

/// The artist page carries what the info and the top songs add.
#[test]
fn an_artist_page_carries_bio_similar_and_top_songs() {
    let page = ArtistPage {
        info: ArtistInfo {
            biography: "Bio".into(),
            similar: vec![Artist {
                id: "a2".into(),
                name: "Bo".into(),
                ..Artist::default()
            }],
        },
        top: vec![Song {
            id: "s1".into(),
            ..Song::default()
        }],
        ..ArtistPage::default()
    };
    let value = super::artist_page(&page);

    assert_eq!(value["bio"], "Bio");
    assert_eq!(value["similar"][0]["name"], "Bo");
    assert_eq!(value["similar"][0]["cover"], Value::Null);
    assert_eq!(value["top"][0]["id"], "s1");
    assert_eq!(value["albums"], json!([]));
}

#[test]
fn a_song_carries_its_file_and_loudness() {
    let bare = super::song(&Song::default());
    assert_eq!(bare["file"]["format"], Value::Null);
    assert_eq!(bare["file"]["rate"], Value::Null);
    assert_eq!(bare["loudness"], Value::Null);

    let full = Song {
        suffix: "flac".into(),
        bit_rate: Some(900),
        sampling_rate: Some(44100),
        bit_depth: Some(16),
        channels: Some(2),
        gain: Some(ReplayGain {
            track_db: Some(-7.3),
            track_peak: Some(0.98),
            ..ReplayGain::default()
        }),
        ..Song::default()
    };
    let value = super::song(&full);
    assert_eq!(value["file"]["format"], "flac");
    assert_eq!(value["file"]["bitrate"], 900);
    assert_eq!(value["file"]["rate"], 44100);
    assert_eq!(value["file"]["depth"], 16);
    assert_eq!(value["file"]["channels"], 2);
    assert_eq!(
        value["loudness"]["trackPeak"]
            .as_f64()
            .map(|p| (p * 100.0).round()),
        Some(98.0)
    );
    assert_eq!(value["loudness"]["albumGain"], Value::Null);
}

/// A page asks `app.cover` with this id; none stays null, not an empty string.
#[test]
fn songs_and_albums_carry_their_cover_id() {
    let with = Song {
        cover: Some("al-1".into()),
        ..Song::default()
    };
    assert_eq!(super::song(&with)["cover"], "al-1");
    assert_eq!(super::song(&Song::default())["cover"], Value::Null);

    let album = Album {
        cover: Some("al-1".into()),
        ..Album::default()
    };
    assert_eq!(super::album(&album, &[])["cover"], "al-1");
}

#[test]
fn an_album_carries_what_its_release_says() {
    let album = Album {
        release: Release {
            version: "Deluxe Edition".into(),
            types: vec!["EP".into()],
            labels: vec!["Tidewater".into()],
            original_year: Some(1998),
            year: Some(2016),
            disc_titles: vec![DiscTitle {
                disc: 2,
                title: "Live".into(),
            }],
            genres: vec!["Ambient".into()],
            moods: vec!["calm".into()],
            compilation: true,
        },
        ..Album::default()
    };
    let value = super::album(&album, &[]);

    assert_eq!(value["version"], "Deluxe Edition");
    assert_eq!(value["types"], json!(["EP"]));
    assert_eq!(value["labels"], json!(["Tidewater"]));
    assert_eq!(
        (&value["originalYear"], &value["releaseYear"]),
        (&json!(1998), &json!(2016))
    );
    assert_eq!(value["discs"], json!([{"disc": 2, "title": "Live"}]));
    assert_eq!(value["genres"], json!(["Ambient"]));
    assert_eq!(value["moods"], json!(["calm"]));
    assert_eq!(value["compilation"], true);
}

/// What the server does not say has no key at all.
#[test]
fn a_plain_album_carries_no_release_keys() {
    let value = super::album(&Album::default(), &[]);
    let keys = [
        "version",
        "types",
        "labels",
        "originalYear",
        "releaseYear",
        "discs",
        "genres",
        "moods",
        "compilation",
    ];

    assert!(keys.iter().all(|key| value.get(key).is_none()), "{value}");
}

#[test]
fn album_notes_name_their_album() {
    let value = super::album_notes("al-1", "Words");
    assert_eq!(value, json!({"id": "al-1", "notes": "Words"}));
}
