//! What a real player tells a real Navidrome of the songs it plays, and what the history
//! then shows: that of `tools/navidrome.sh`, which runs this (`tools/navidrome.sh test`).
//! A song counts once heard past half of it (4 min at most). Every test plays songs of its
//! own, in real time, and counts from what the server had before.
//!
//! ```text
//!  Player ──▶ Relay (cuts the line, sees what is asked) ──▶ Navidrome
//!                                        Client (straight) ──▶ reads the counts
//! ```

use klang_player::PlainYes;
use std::sync::atomic::Ordering;
use std::thread::sleep;
use std::time::Duration;

use klang_player::{Chooser, Context, Edit, Library, Repeat, RunKind, Song};

mod server;

use server::{Desk, now_s, settings, url};

/// For a report on its way to arrive, and for one too many to show.
const SETTLE: Duration = Duration::from_secs(3);
/// How far the server's time may lie from the moment the test saw the song end.
const NEAR_S: i64 = 4;

/// A radio that brings one song: a random one could be another test's.
struct Brings(Option<Song>);

impl Chooser for Brings {
    fn radio(&self) -> bool {
        true
    }

    fn next(&mut self, _context: &Context) -> Option<Song> {
        self.0.take()
    }
}

/// What these tests ask of a desk beyond playing.
trait Counting {
    fn ends(&self, song: &Song);
    fn plays(&self, song: &Song) -> Vec<i64>;
    fn play_count(&self, song: &Song) -> u32;
    fn counted(&self, song: &Song, before: u32, times: u32);
    fn in_history(&self, song: &Song) -> Vec<(i64, RunKind)>;
    fn has_history(&self);
}

impl Counting for Desk {
    /// Waits until `song` is over.
    fn ends(&self, song: &Song) {
        self.until(&format!("{} ends", song.title), |status| {
            status.song.as_ref().is_none_or(|s| s.id != song.id)
        });
    }

    /// The plays of `song` the server counted since this desk opened.
    fn plays(&self, song: &Song) -> Vec<i64> {
        let plays = self.server.scrobbled(self.began, now_s()).unwrap();
        let of_song = plays.iter().filter(|play| play.song_id == song.id);
        of_song.map(|play| play.at).collect()
    }

    fn play_count(&self, song: &Song) -> u32 {
        self.server.song(&song.id).unwrap().play_count
    }

    /// `song` counted `times` since `before`, in both of the server's ways of telling.
    fn counted(&self, song: &Song, before: u32, times: u32) {
        sleep(SETTLE);
        let plays = self.plays(song);
        let more = self.play_count(song) - before;
        assert_eq!(
            (more, plays.len()),
            (times, times as usize),
            "{}: playCount and /api/scrobble, {plays:?}",
            song.title
        );
    }

    /// One play of a song no other test counts: an empty list would prove nothing.
    fn has_history(&self) {
        let song = self.song("Short 050");
        self.server
            .scrobble(&song.id, klang_navidrome::Scrobble::Played)
            .unwrap();
    }

    /// The times `song` stands at in the history klang shows.
    fn in_history(&self, song: &Song) -> Vec<(i64, RunKind)> {
        let spans = [(self.began, now_s() + 1)];
        // As the service does before it asks: the yes to a sign-in over http.
        self.player
            .library()
            .allow_plain_login(&PlainYes::plays(&self.relay.url));
        let diary = self.player.library().diary(&spans, &|| true).unwrap();
        assert_eq!(diary.missing, None);
        let runs = diary.days.iter().flat_map(|day| &day.runs);
        let songs = runs.flat_map(|run| run.songs.iter().map(|one| (one, run.kind)));
        let of_song = songs.filter(|(one, _)| one.song.id == song.id);
        of_song.map(|(one, kind)| (one.at, kind)).collect()
    }
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_song_heard_to_its_end_counts_once_and_is_in_the_history() {
    let desk = Desk::new();
    let song = desk.song("Cider");
    let before = desk.play_count(&song);

    desk.put_on(&[&song]);
    desk.hears(&song, 1.0);
    desk.ends(&song);
    let ended = now_s();

    desk.counted(&song, before, 1);
    let at = desk.plays(&song)[0];
    assert!((at - ended).abs() <= NEAR_S, "{at}, ended {ended}");
    assert_eq!(desk.in_history(&song), [(at, RunKind::Song)]);
    assert_eq!(desk.relay.line.scrobbles.load(Ordering::SeqCst), 1);
    // Where it was told what plays, that counted nothing.
    assert!(desk.relay.line.reports.load(Ordering::SeqCst) > 0);
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_skip_past_half_counts_and_one_before_does_not() {
    let desk = Desk::new();
    let (long, short, last) = (desk.song("Frost"), desk.song("Ladder"), desk.song("Atrium"));
    let before = [desk.play_count(&long), desk.play_count(&short)];

    desk.put_on(&[&long, &short, &last]);
    desk.hears(&long, f64::from(long.duration_s) / 2.0 + 1.5);
    desk.player.skip();
    desk.hears(&short, 3.0);
    desk.player.skip();
    desk.hears(&last, 1.0);
    desk.player.stop();

    desk.counted(&long, before[0], 1);
    desk.counted(&short, before[1], 0);
    assert_eq!(desk.in_history(&long).len(), 1);
    assert_eq!(desk.in_history(&short), []);
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn seeking_back_and_forth_counts_one_play() {
    let desk = Desk::new();
    let song = desk.song("Windfall");
    let before = desk.play_count(&song);

    desk.put_on(&[&song]);
    desk.hears(&song, 14.0);
    desk.player.seek(1.0);
    desk.until("back", |status| status.position_s < 10.0);
    desk.player.seek(15.0);
    desk.hears(&song, 15.0);
    desk.player.seek(2.0);
    desk.until("back again", |status| status.position_s < 10.0);
    desk.ends(&song);

    desk.counted(&song, before, 1);
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn pauses_count_nothing_and_the_song_once() {
    let desk = Desk::new();
    let song = desk.song("Bare Branch");
    let before = desk.play_count(&song);

    desk.put_on(&[&song]);
    for at in [4.0, 15.0] {
        desk.hears(&song, at);
        desk.player.pause();
        desk.until("paused", |status| status.paused);
        desk.counted(&song, before, 0);
        desk.player.resume();
    }
    desk.ends(&song);

    desk.counted(&song, before, 1);
    assert!(desk.relay.line.reports.load(Ordering::SeqCst) >= 4);
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_repeated_song_counts_once_a_round() {
    let desk = Desk::new();
    let song = desk.song("Crease");
    let before = desk.play_count(&song);

    desk.put_on(&[&song]);
    desk.player.edit(Edit::Repeat(Repeat::One));
    // The next round blends in some seconds before the end.
    desk.hears(&song, 12.0);
    desk.until("round two", |status| status.position_s < 5.0);
    desk.player.edit(Edit::Repeat(Repeat::Off));
    desk.hears(&song, 12.0);
    desk.ends(&song);

    desk.counted(&song, before, 2);
    assert_eq!(desk.in_history(&song).len(), 2);
}

/// What ends while the server is away is told once it answers, with the time it was heard.
#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_play_that_ends_while_the_server_is_away_is_sent_later() {
    let desk = Desk::new();
    let (song, next) = (desk.song("Quay Lights"), desk.song("Stairwell"));
    let before = [desk.play_count(&song), desk.play_count(&next)];
    desk.has_history();

    desk.put_on(&[&song, &next]);
    desk.hears(&song, 12.0);
    desk.relay.cut();
    // The first song fades out some seconds into the next: its report is due before this.
    desk.hears(&next, 12.0);
    let away = now_s();
    desk.relay.mend();
    desk.ends(&next);

    desk.counted(&next, before[1], 1);
    desk.counted(&song, before[0], 1);
    let at = desk.plays(&song)[0];
    assert!(at <= away, "{at} is not when it was heard: {away}");
}

/// The same after klang was closed in between.
#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_play_not_told_is_sent_after_a_restart() {
    let desk = Desk::new();
    let song = desk.song("Salt Static");
    let before = desk.play_count(&song);
    desk.has_history();

    desk.put_on(&[&song]);
    desk.hears(&song, 14.0);
    desk.relay.cut();
    desk.ends(&song);
    sleep(SETTLE);
    let desk = desk.again();

    desk.counted(&song, before, 1);
}

/// The report arrived and only the answer did not: the server's list says so.
#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_play_whose_answer_got_lost_is_not_sent_twice() {
    let desk = Desk::new();
    let (song, next) = (desk.song("Last Ferry"), desk.song("Night Drive"));
    let before = [desk.play_count(&song), desk.play_count(&next)];

    desk.put_on(&[&song, &next]);
    desk.relay.lose_answers();
    desk.hears(&next, 12.0);
    desk.relay.mend();
    desk.ends(&next);

    desk.counted(&next, before[1], 1);
    desk.counted(&song, before[0], 1);
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_song_the_radio_chose_is_told_as_radio() {
    let desk = Desk::new();
    let (first, chosen) = (desk.song("Kite Weather"), desk.song("Skylight"));

    let radio = Brings(Some(chosen.clone()));
    desk.player.put_on_endless(first.clone(), Box::new(radio));
    desk.hears(&first, 17.0);
    desk.player.skip();
    desk.hears(&chosen, f64::from(chosen.duration_s) * 0.8);
    desk.ends(&chosen);
    desk.player.stop();
    sleep(SETTLE);

    let kinds =
        |song: &Song| -> Vec<RunKind> { desk.in_history(song).iter().map(|one| one.1).collect() };
    assert_eq!(kinds(&chosen), [RunKind::Radio]);
    // The song a radio is put on at is the radio's too.
    assert_eq!(kinds(&first), [RunKind::Radio]);
}

/// More songs than one bundle holds, through the library that puts the history together. It
/// keeps no list of names, so every song is asked for.
#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn the_history_of_hundreds_of_songs_is_whole() {
    let desk = Desk::new();
    let found = desk.server.search("Many Small Things", 5).unwrap();
    let album = found.albums.first().expect("the long album");
    // Not those `tests/live.rs` counts apart, though it runs before this.
    let songs = desk.server.album(&album.id).unwrap().1;
    let songs = &songs[100..350];
    for song in songs {
        desk.server
            .scrobble(&song.id, klang_navidrome::Scrobble::Played)
            .unwrap();
    }

    let settings = settings(&url());
    let cache = tempfile::tempdir().unwrap();
    let log = cache.path().join("history.yaml");
    let library = Library::open(&settings, cache.path(), log).unwrap();
    library.allow_plain_login(&PlainYes::plays(&url()));
    let diary = library
        .diary(&[(desk.began, now_s() + 1)], &|| true)
        .unwrap();

    assert_eq!((diary.unread, diary.gone), (0, 0));
    let runs = diary.days.iter().flat_map(|day| &day.runs);
    let heard = runs.flat_map(|run| &run.songs);
    let heard: std::collections::HashSet<&str> = heard.map(|one| one.song.id.as_str()).collect();
    let lost = songs
        .iter()
        .filter(|song| !heard.contains(song.id.as_str()));
    assert_eq!(lost.count(), 0, "of {}", songs.len());
}
