use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::http::{Method, Reply, Request, Transport};
use crate::wire::labelled;
use crate::*;

const TOKEN: &str = "s3cret";
const BASE: &str = "http://muse.test";

const HEALTH: &str = include_str!("../tests/fixtures/health.json");
const CLAP: &str = include_str!("../tests/fixtures/clap-search.json");
const SIMILAR: &str = include_str!("../tests/fixtures/similar-tracks.json");
const SCORE: &str = include_str!("../tests/fixtures/score.json");
const SCORE_MOODS: &str = include_str!("../tests/fixtures/score-moods.json");
const SCORE_FULL: &str = include_str!("../tests/fixtures/score-full.json");
const SCORE_SPARSE: &str = include_str!("../tests/fixtures/score-sparse.json");
const FADE: &str = include_str!("../tests/fixtures/smart-fade.json");
const FADE_UNKNOWN: &str = include_str!("../tests/fixtures/smart-fade-unknown.json");
const FOUND: &str = include_str!("../tests/fixtures/find-path.json");
const TRANSITION: &str = include_str!("../tests/fixtures/transition.json");
const TRANSITION_EQ: &str = include_str!("../tests/fixtures/transition-eq-blend.json");

const SIMILAR_PATH: &str = "/api/similar_tracks";
const FADE_PATH: &str = "/api/recording_search/smart_fade";
const TRANSITION_PATH: &str = "/api/recording_search/transition";
const SCORE_PATH: &str = "/external/get_score";
const FIND_PATH: &str = "/api/find_path";

#[derive(Clone, Default)]
struct Fake {
    /// Key: the path, or `path|first query value` for one song.
    routes: Arc<Mutex<Vec<(String, u16, String)>>>,
    sent: Arc<Mutex<Vec<Request>>>,
    down: Option<Error>,
}

impl Fake {
    fn route(self, key: &str, status: u16, body: &str) -> Fake {
        self.routes
            .lock()
            .unwrap()
            .push((key.to_string(), status, body.to_string()));

        self
    }

    fn client(&self) -> Client {
        Client::with_transport(BASE, TOKEN, Box::new(self.clone())).unwrap()
    }

    fn sent(&self) -> Vec<Request> {
        self.sent.lock().unwrap().clone()
    }
}

impl Transport for Fake {
    fn send(&self, request: &Request) -> Result<Reply, Error> {
        if let Some(error) = &self.down {
            return Err(error.clone());
        }

        self.sent.lock().unwrap().push(request.clone());
        let after_scheme = request.url.split_once("://").unwrap().1;
        let path = &after_scheme[after_scheme.find('/').unwrap()..];
        let first = request
            .query
            .first()
            .map(|pair| pair.1.as_str())
            .unwrap_or_default();
        let by_song = format!("{path}|{first}");
        let routes = self.routes.lock().unwrap();
        let found = routes
            .iter()
            .find(|route| route.0 == by_song)
            .or_else(|| routes.iter().find(|route| route.0 == path));
        let (status, body) = found.map_or((404, String::new()), |route| (route.1, route.2.clone()));

        Ok(Reply {
            status,
            body: body.into_bytes(),
        })
    }
}

#[test]
fn health_asks_the_health_endpoint() {
    let fake = Fake::default().route("/api/health", 200, HEALTH);
    fake.client().health().unwrap();

    assert_eq!(fake.sent()[0].url, "http://muse.test/api/health");
    assert_eq!(Fake::default().client().health(), Err(Error::Status(404)));
}

#[test]
fn health_checks_the_token_with_a_song_lookup() {
    // The health endpoint may answer without the token; a score lookup needs it.
    let wrong_token = Fake::default()
        .route("/api/health", 200, HEALTH)
        .route(SCORE_PATH, 401, "");
    assert_eq!(wrong_token.client().health(), Err(Error::Rejected));

    let unknown_song = Fake::default()
        .route("/api/health", 200, HEALTH)
        .route(SCORE_PATH, 404, "");
    assert_eq!(unknown_song.client().health(), Ok(()));
}

#[test]
fn similar_gives_ids_with_distance_and_none_for_unknown_songs() {
    let fake = Fake::default().route(SIMILAR_PATH, 200, SIMILAR);
    let found = fake.client().similar("a b", 20).unwrap();

    assert_eq!(
        found,
        [
            Neighbour {
                id: "t1".into(),
                distance: 0.12
            },
            Neighbour {
                id: "t2".into(),
                distance: 0.3
            }
        ]
    );
    let query = &fake.sent()[0].query;
    assert_eq!(
        query,
        &[
            ("item_id".to_string(), "a b".to_string()),
            ("n".to_string(), "20".to_string())
        ]
    );

    assert_eq!(Fake::default().client().similar("a", 5), Ok(Vec::new()));
}

#[test]
fn text_search_posts_and_gives_ids_in_order() {
    let fake = Fake::default().route("/api/clap/search", 200, CLAP);

    assert_eq!(
        fake.client().search_text("calm piano", 7),
        Ok(vec!["b2".into(), "a1".into()])
    );
    let request = &fake.sent()[0];
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.body.as_deref(),
        Some(r#"{"limit":7,"query":"calm piano"}"#)
    );
    assert_eq!(request.timeout, Duration::from_secs(35));
}

#[test]
fn text_search_not_offered() {
    for status in [400, 404, 503] {
        let fake = Fake::default().route("/api/clap/search", status, "");
        assert_eq!(
            fake.client().search_text("x", 1),
            Err(Error::NotOffered),
            "{status}"
        );
    }
}

#[test]
fn score_splits_genres_and_moods_and_tolerates_nulls() {
    let fake = Fake::default()
        .route(SCORE_PATH, 200, SCORE_FULL)
        .route(&format!("{SCORE_PATH}|b"), 200, SCORE_MOODS)
        .route(&format!("{SCORE_PATH}|c"), 200, SCORE)
        .route(&format!("{SCORE_PATH}|d"), 200, SCORE_SPARSE)
        .route(&format!("{SCORE_PATH}|gone"), 404, "");
    let ids: Vec<String> = ["a", "b", "c", "d", "gone"]
        .iter()
        .map(|id| id.to_string())
        .collect();
    let scores = fake.client().scores(&ids).unwrap();

    // The unanalysed song is left out; the rest keeps its order.
    assert_eq!(
        scores
            .iter()
            .map(|score| score.id.as_str())
            .collect::<Vec<_>>(),
        ["a", "b", "c", "d"]
    );

    let full = &scores[0];
    assert_eq!(full.tempo, Some(125.));
    assert_eq!(full.energy, Some(0.2));
    assert_eq!(full.key.as_deref(), Some("D#"));
    assert_eq!(full.scale.as_deref(), Some("minor"));
    assert_eq!(
        full.genres,
        [("metal".to_string(), 0.6), ("rock".to_string(), 0.4)]
    );
    assert_eq!(
        full.moods,
        [("danceable".to_string(), 0.59), ("sad".to_string(), 0.56)]
    );
    assert_eq!(scores[1].moods.len(), 6);

    // `tempo: null`, and nothing at all.
    assert_eq!(scores[2].tempo, None);
    assert_eq!(scores[2].key, None);
    assert_eq!(
        scores[3],
        Score {
            id: "d".into(),
            ..Score::default()
        }
    );
}

#[test]
fn labelled_values_keep_order_and_skip_junk() {
    assert_eq!(
        labelled("metal:0.647, heavy metal:0.542,broken,:0.3,x:nan?"),
        [
            ("metal".to_string(), 0.647),
            ("heavy metal".to_string(), 0.542)
        ]
    );
    assert!(labelled("").is_empty());
}

#[test]
fn transition_asks_fades_then_maps_the_plan() {
    let fake = Fake::default()
        .route(FADE_PATH, 200, FADE)
        .route(TRANSITION_PATH, 200, TRANSITION);
    let planned = fake.client().transition("a", "b").unwrap();
    let plan = &planned.plan;

    let sent = fake.sent();
    assert_eq!(sent[0].method, Method::Post);
    assert_eq!(
        sent[0].body.as_deref(),
        Some(r#"{"item_ids":["a","b"],"keep_order":true}"#)
    );
    assert_eq!(sent[0].timeout, Duration::from_secs(30));
    assert_eq!(sent[1].method, Method::Get);
    assert_eq!(sent[1].timeout, Duration::from_secs(90));
    let query: Vec<(&str, &str)> = sent[1]
        .query
        .iter()
        .map(|p| (p.0.as_str(), p.1.as_str()))
        .collect();
    assert_eq!(
        query,
        [
            ("from_id", "a"),
            ("to_id", "b"),
            ("out", "200.25"),
            ("in", "12.5")
        ]
    );

    assert_eq!(
        (plan.start, plan.length, plan.entry, plan.step),
        (190.2, 15.4, 30.1, 0.05)
    );
    assert_eq!(
        (
            plan.bands.high_hz,
            plan.bands.mid_hz,
            plan.bands.mid_q,
            plan.bands.bass_hz
        ),
        (4000., 1000., 0.7, 200.)
    );
    assert_eq!(plan.outgoing.volume, [1.0, 0.5]);
    assert_eq!(plan.outgoing.bass_db, [0.0, -3.0]);
    assert_eq!(plan.outgoing.highpass_hz, None);
    assert_eq!(plan.incoming.volume, [0.0, 0.5]);
    assert_eq!(plan.incoming.highpass_hz, Some(vec![100.0, 200.0]));
    assert_eq!(planned.style, FadeStyle::BeatMix);
    assert_eq!((planned.tempo_from, planned.tempo_to), (Some(124.0), None));
}

#[test]
fn a_server_answer_gives_its_style_and_tempos() {
    let ask = |body: &str| {
        let fake = Fake::default()
            .route(FADE_PATH, 200, FADE)
            .route(TRANSITION_PATH, 200, body);
        fake.client().transition("a", "b").unwrap()
    };

    let planned = ask(TRANSITION_EQ);
    assert_eq!(planned.style, FadeStyle::EqBlend);
    assert_eq!((planned.tempo_from, planned.tempo_to), (None, Some(101.5)));
    assert_eq!(planned.plan.incoming.highpass_hz, None);

    let named = |name: &str| ask(&TRANSITION_EQ.replace("eq_blend", name)).style;
    let all = [
        ("beat_mix", FadeStyle::BeatMix),
        ("beat_rise", FadeStyle::BeatRise),
        ("percussion_mix", FadeStyle::PercussionMix),
        ("eq_blend", FadeStyle::EqBlend),
        ("filter_rise", FadeStyle::FilterRise),
        ("vocal_handoff", FadeStyle::VocalHandoff),
        ("crossfade", FadeStyle::Crossfade),
    ];
    for (name, style) in all {
        assert_eq!(named(name), style, "{name}");
        assert_eq!(style.name(), name);
    }
    assert_eq!(named("spin_back"), FadeStyle::Other);

    let untyped = TRANSITION_EQ.replace(r#""type":"eq_blend","#, "");
    assert_eq!(ask(&untyped).style, FadeStyle::Other);
}

#[test]
fn a_null_style_or_info_keeps_the_plan() {
    let fake = |body: String| {
        Fake::default()
            .route(FADE_PATH, 200, FADE)
            .route(TRANSITION_PATH, 200, &body)
    };
    let info = info_object(TRANSITION_EQ);
    let nulled = TRANSITION_EQ
        .replace(r#""type":"eq_blend""#, r#""type":null"#)
        .replace(&info, r#""info":null"#);

    let planned = fake(nulled).client().transition("a", "b").unwrap();
    assert_eq!(planned.style, FadeStyle::Other);
    assert_eq!((planned.tempo_from, planned.tempo_to), (None, None));
}

/// The fixture's `"info":{…}` object, to replace it whole.
fn info_object(body: &str) -> String {
    let start = body.find(r#""info":{"#).unwrap();
    let end = start + body[start..].find('}').unwrap() + 1;
    body[start..end].to_string()
}

#[test]
fn transition_errors() {
    let ask = |fade: (u16, &str), plan: (u16, &str)| {
        let fake =
            Fake::default()
                .route(FADE_PATH, fade.0, fade.1)
                .route(TRANSITION_PATH, plan.0, plan.1);
        fake.client().transition("a", "b")
    };

    assert_eq!(
        ask((200, FADE_UNKNOWN), (200, TRANSITION)),
        Err(Error::Unknown)
    );
    assert_eq!(ask((404, ""), (200, TRANSITION)), Err(Error::NotOffered));
    assert_eq!(ask((503, ""), (200, TRANSITION)), Err(Error::NotOffered));
    assert_eq!(ask((401, ""), (200, TRANSITION)), Err(Error::Rejected));
    assert_eq!(ask((200, FADE), (400, "")), Err(Error::NoRoom));
    assert_eq!(ask((200, FADE), (500, "")), Err(Error::Status(500)));
    assert_eq!(ask((200, FADE), (200, "<html>")), Err(Error::Malformed));
}

#[test]
fn a_plan_with_ragged_curves_or_no_step_is_malformed() {
    let bad = |from: &str, to: &str| {
        let body = TRANSITION.replace(from, to);
        let fake = Fake::default()
            .route(FADE_PATH, 200, FADE)
            .route(TRANSITION_PATH, 200, &body);
        assert_eq!(
            fake.client().transition("a", "b"),
            Err(Error::Malformed),
            "{to}"
        );
    };

    bad(r#""volume":[1.0,0.5]"#, r#""volume":[1.0]"#);
    bad(r#""highpass_hz":[100.0,200.0]"#, r#""highpass_hz":[1.0]"#);
    bad(r#""step":0.05"#, r#""step":0"#);
    bad(r#""step":0.05"#, r#""step":-1.0"#);
}

/// A fake library where each song's neighbours are listed: `(id, [(neighbour, distance)])`.
fn library(songs: &[(&str, &[(&str, f32)])]) -> Fake {
    let mut fake = Fake::default();
    for (id, near) in songs {
        let body: Vec<String> = near
            .iter()
            .map(|(other, distance)| format!(r#"{{"item_id":"{other}","distance":{distance}}}"#))
            .collect();
        fake = fake.route(
            &format!("{SIMILAR_PATH}|{id}"),
            200,
            &format!("[{}]", body.join(",")),
        );
    }

    fake
}

#[test]
fn path_walks_towards_the_target_and_ends_on_it() {
    // Distances to `to` (from its own list): a .8, b .5, c .2.
    let fake = library(&[
        ("to", &[("a", 0.8), ("b", 0.5), ("c", 0.2), ("from", 0.9)]),
        ("from", &[("a", 0.1), ("x", 0.2)]),
        ("a", &[("b", 0.1), ("x", 0.3)]),
        ("b", &[("c", 0.1), ("from", 0.4)]),
        ("c", &[("to", 0.1)]),
    ]);

    let path = fake.client().path("from", "to", 4).unwrap();
    assert_eq!(path, ["a", "b", "c", "to"]);

    // Fewer steps, fewer songs; the target is always last.
    assert_eq!(
        fake.client().path("from", "to", 1),
        Ok(vec!["to".to_string()])
    );
    assert_eq!(fake.client().path("from", "to", 0), Ok(Vec::new()));
}

#[test]
fn path_ends_early_when_no_neighbour_is_closer() {
    let fake = library(&[("to", &[("a", 0.8)]), ("from", &[("x", 0.2)])]);

    assert_eq!(
        fake.client().path("from", "to", 5),
        Ok(vec!["to".to_string()])
    );
}

#[test]
fn path_asks_the_server_for_the_way() {
    let fake = Fake::default().route(FIND_PATH, 200, FOUND);

    let path = fake.client().path("from", "to", 9).unwrap();
    assert_eq!(path, ["a", "b", "to"]);

    // The server counts both ends.
    let sent = fake.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].query,
        [
            ("start_song_id", "from"),
            ("end_song_id", "to"),
            ("max_steps", "10")
        ]
        .map(|(key, value)| (key.to_string(), value.to_string()))
    );
}

#[test]
fn a_found_way_is_no_longer_than_asked_and_names_no_song_twice() {
    let body = r#"{"path":[{"item_id":"from"},{"item_id":"a"},{"item_id":"a"},{"item_id":"b"},{"item_id":"from"},{"item_id":"c"},{"item_id":"to"}]}"#;
    let fake = Fake::default().route(FIND_PATH, 200, body);

    assert_eq!(
        fake.client().path("from", "to", 9).unwrap(),
        ["a", "b", "c", "to"]
    );
    assert_eq!(
        fake.client().path("from", "to", 3).unwrap(),
        ["a", "b", "to"]
    );
}

/// AudioMuse-AI keeps the copies of a recording (album, best-of) under one id, and may
/// name another copy than the one asked for.
#[test]
fn the_ends_of_a_found_way_are_the_ones_asked_for() {
    let body = r#"{"path":[{"item_id":"from-copy"},{"item_id":"a"},{"item_id":"b"},{"item_id":"to-copy"}]}"#;
    let fake = Fake::default().route(FIND_PATH, 200, body);

    assert_eq!(
        fake.client().path("from", "to", 9).unwrap(),
        ["a", "b", "to"]
    );
}

#[test]
fn two_copies_of_one_recording_are_told_as_the_same_song() {
    let body = r#"{"error":"Start and end songs cannot be the same"}"#;
    let fake = Fake::default().route(FIND_PATH, 400, body);
    assert_eq!(fake.client().path("from", "to", 5), Err(Error::SameSong));

    let other = Fake::default().route(FIND_PATH, 400, r#"{"error":"max_steps"}"#);
    assert_eq!(
        other.client().path("from", "to", 5),
        Err(Error::Status(400))
    );
}

/// An instance without `find_path` that does not know an end has no way either.
#[test]
fn a_walk_from_or_to_an_unknown_song_is_no_way() {
    let no_target = library(&[("from", &[("x", 0.2)])]);
    assert_eq!(no_target.client().path("from", "to", 5), Err(Error::NoPath));

    let no_start = library(&[("to", &[("a", 0.8)])]);
    assert_eq!(no_start.client().path("from", "to", 5), Err(Error::NoPath));
}

#[test]
fn no_way_between_two_songs_is_told_apart_from_a_server_without_the_call() {
    let none = Fake::default().route(FIND_PATH, 404, r#"{"error":"No path found"}"#);
    assert_eq!(none.client().path("from", "to", 5), Err(Error::NoPath));

    let empty = Fake::default().route(FIND_PATH, 200, r#"{"path":[],"total_distance":0.0}"#);
    assert_eq!(empty.client().path("from", "to", 5), Err(Error::NoPath));

    let broken = Fake::default().route(FIND_PATH, 500, "");
    assert_eq!(
        broken.client().path("from", "to", 5),
        Err(Error::Status(500))
    );

    // A song is where it is: nothing to ask.
    let fake = Fake::default();
    assert_eq!(
        fake.client().path("to", "to", 5),
        Ok(vec!["to".to_string()])
    );
    assert!(fake.sent().is_empty());
}

#[test]
fn only_http_addresses_are_taken_and_a_trailing_slash_is_dropped() {
    for url in ["ftp://muse.test", "nonsense", ""] {
        assert!(matches!(Client::new(url, ""), Err(Error::BadUrl)), "{url}");
    }

    let fake = Fake::default().route("/api/health", 200, HEALTH);
    let client =
        Client::with_transport(" https://muse.test:8000/ ", "", Box::new(fake.clone())).unwrap();
    let _ = client.health();
    assert_eq!(fake.sent()[0].url, "https://muse.test:8000/api/health");
}

#[test]
fn the_token_is_sent_as_bearer_unless_empty() {
    let fake = Fake::default();
    let _ = fake.client().health();
    assert_eq!(fake.sent()[0].bearer, TOKEN);

    let open = Client::with_transport(BASE, "  ", Box::new(fake.clone())).unwrap();
    let _ = open.health();
    assert_eq!(fake.sent()[1].bearer, "");
}

#[test]
fn statuses_map_to_errors() {
    let ask = |status: u16| {
        Fake::default()
            .route("/api/health", status, "")
            .client()
            .health()
    };

    assert_eq!(ask(401), Err(Error::Rejected));
    assert_eq!(ask(403), Err(Error::Rejected));
    assert_eq!(ask(500), Err(Error::Status(500)));

    let bad = Fake::default().route(SIMILAR_PATH, 200, r#"{"results":[]}"#);
    assert_eq!(bad.client().similar("a", 1), Err(Error::Malformed));

    for error in [Error::Unreachable, Error::TimedOut] {
        let down = Fake {
            down: Some(error.clone()),
            ..Fake::default()
        };
        assert_eq!(down.client().health(), Err(error));
    }
}

#[test]
fn no_message_carries_the_address_or_the_token() {
    let errors = [
        Error::BadUrl,
        Error::Unreachable,
        Error::TimedOut,
        Error::Rejected,
        Error::Status(500),
        Error::Malformed,
        Error::NotOffered,
        Error::NoRoom,
        Error::Unknown,
    ];
    for error in errors {
        let message = error.to_string();
        assert!(
            !message.contains("muse.test") && !message.contains(TOKEN),
            "{message}"
        );
    }
}
