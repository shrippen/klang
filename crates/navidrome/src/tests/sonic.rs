//! `findSonicPath`, the way between two songs.

use super::*;
use std::time::Duration;

const SONIC_PATH: &str = include_str!("../../tests/fixtures/sonicpath.json");

#[test]
fn a_sonic_path_asks_by_both_ends_and_gives_its_songs() {
    let fake = Fake::default().json("findSonicPath", SONIC_PATH);
    let songs = fake.client().sonic_path("s-1", "s-5", 6).unwrap();

    assert_eq!(fake.param("startSongId").as_deref(), Some("s-1"));
    assert_eq!(fake.param("endSongId").as_deref(), Some("s-5"));
    assert_eq!(fake.param("count").as_deref(), Some("6"));
    let ids: Vec<&str> = songs.iter().map(|song| song.id.as_str()).collect();
    assert_eq!(ids, ["s-1", "s-2", "s-5"]);
}

#[test]
fn a_server_says_whether_it_finds_sonic_paths() {
    let listed = r#"{"subsonic-response":{"status":"ok","openSubsonicExtensions":[
        {"name":"formPost","versions":[1]},{"name":"sonicSimilarity","versions":[1]}]}}"#;
    let fake = Fake::default().json("getOpenSubsonicExtensions", listed);
    assert_eq!(fake.client().finds_sonic_paths(), Ok(true));
    let fake = Fake::default().json("getOpenSubsonicExtensions", PING);
    assert_eq!(fake.client().finds_sonic_paths(), Ok(false));
    // A plain Subsonic server does not know the call.
    assert_eq!(Fake::default().client().finds_sonic_paths(), Ok(false));
}

/// Keeps the time limit of each request.
struct Timed(Fake, Arc<Mutex<Vec<Option<Duration>>>>);

impl Transport for Timed {
    fn send(&self, request: &Request) -> Result<Reply, crate::Undelivered> {
        self.1.lock().unwrap().push(request.timeout);
        self.0.send(request)
    }
}

/// A plugin takes up to 10 s; a caller in a hurry still has its way.
#[test]
fn a_sonic_path_has_a_longer_time_limit_of_its_own() {
    let limits = Arc::new(Mutex::new(Vec::new()));
    let fake = Fake::default()
        .json("findSonicPath", SONIC_PATH)
        .json("ping", PING);
    let config = Config {
        url: "http://navi.test".into(),
        user: USER.into(),
        password: PASSWORD.into(),
    };
    let client = Client::with_transport(&config, Box::new(Timed(fake, limits.clone()))).unwrap();

    client.sonic_path("s-1", "s-5", 6).unwrap();
    let hurried = client.within(Duration::from_secs(2));
    hurried.sonic_path("s-1", "s-5", 6).unwrap();
    client.ping().unwrap();

    let seconds = |s| Some(Duration::from_secs(s));
    assert_eq!(
        *limits.lock().unwrap(),
        [seconds(25), seconds(2), seconds(15)]
    );
}
