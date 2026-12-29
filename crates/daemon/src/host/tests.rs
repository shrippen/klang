use std::cell::RefCell;
use std::sync::mpsc::channel;

use klang_wire::{Show, ToService, send};

use super::*;
use crate::core::{Core, Scratch};
use crate::service::serve;

const LINGER_TEST: Duration = Duration::from_secs(100);
const MINI: Show = Show::Mini { at: Some((3, 4)) };

fn at(start: Instant, seconds: u64) -> Instant {
    start + Duration::from_secs(seconds)
}

#[test]
fn without_a_first_window_it_ends_after_the_first_wait() {
    let start = Instant::now();
    let clock = Clock::new(Duration::ZERO, start);
    assert_eq!(clock.end(), Some(start + FIRST_WINDOW_WAIT));
}

#[test]
fn an_open_window_stops_the_clock() {
    let start = Instant::now();
    let mut clock = Clock::new(LINGER_TEST, start);
    clock.came();
    assert_eq!(clock.end(), None);
}

/// From the later of "the window left" and "silence began".
#[test]
fn the_linger_counts_from_the_later_of_leaving_and_silence() {
    let start = Instant::now();
    let mut clock = Clock::new(LINGER_TEST, start);
    clock.came();
    clock.left(at(start, 10));
    assert_eq!(clock.end(), Some(at(start, 110)));

    clock.sound(Sounding::On, at(start, 20));
    assert_eq!(clock.end(), None, "a song is heard");
    clock.sound(Sounding::Off, at(start, 500));
    assert_eq!(clock.end(), Some(at(start, 600)));

    // A window that comes and goes counts anew.
    clock.came();
    assert_eq!(clock.end(), None);
    clock.left(at(start, 700));
    assert_eq!(clock.end(), Some(at(start, 800)));
}

#[test]
fn no_linger_ends_with_the_window_though_a_song_plays() {
    let start = Instant::now();
    let mut clock = Clock::new(Duration::ZERO, start);
    clock.came();
    clock.sound(Sounding::On, at(start, 1));
    clock.left(at(start, 2));
    assert_eq!(clock.end(), Some(at(start, 2)));
}

#[test]
fn what_is_no_number_leaves_the_linger() {
    assert_eq!(seconds("20"), Duration::from_secs(20));
    assert_eq!(seconds("0"), Duration::ZERO);
    assert_eq!(seconds("soon"), LINGER);
}

#[test]
fn the_window_gets_the_token_of_the_click_or_none() {
    let token = |token: Option<&str>| {
        let command = Command::new(WINDOW_PROGRAM);
        let token = token.map(String::from);
        let command = window_command(command, World::Demo, token, Show::Window);
        let set = command.get_envs().find(|(name, _)| *name == TOKEN_VAR);
        set.map(|(_, value)| value.map(|value| value.to_string_lossy().into_owned()))
    };
    assert_eq!(token(Some("t1")), Some(Some("t1".to_string())));
    assert_eq!(token(None), Some(None), "an inherited one stays");
}

#[test]
fn a_mini_is_started_as_one_beside_the_click() {
    let args = |show: Show| {
        let command = Command::new(WINDOW_PROGRAM);
        let command = window_command(command, World::Person, None, show);
        let args = command.get_args();
        args.map(|arg| arg.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let at = Some((1900, -5));
    assert_eq!(args(Show::Window), "");
    assert_eq!(args(Show::Mini { at: None }), "--mini");
    assert_eq!(args(Show::Mini { at }), "--mini --at 1900,-5");
}

/// Two programs at once would be a second window: it opens the big one.
#[test]
fn a_second_click_before_the_first_window_starts_no_other() {
    let dir = tempfile::tempdir().unwrap();
    let scratch = dir.path().to_path_buf();
    let service = serve(move || Core::scratch(&scratch, Scratch::Servers), |_| {}).unwrap();
    let (events, _heard) = channel();
    let started = RefCell::new(Vec::new());
    let start = |_, show| started.borrow_mut().push(show);
    let mut host = Host::new(&service, &events, None, Box::new(start));

    let mini = Show::Mini { at: None };
    host.told(Notice::Raise(None, mini));
    host.told(Notice::Raise(None, mini));
    // "Open window" meanwhile is not the same wish.
    host.told(Notice::Raise(None, Show::Window));
    drop(host);
    drop(service);
    assert_eq!(started.into_inner(), [mini, Show::Window]);
}

/// Seats a window, lets `during` happen, and lets it leave: the tokens a window was started
/// with, and what the host does next.
fn closing(during: impl FnOnce(&mut Host)) -> (Vec<(Option<String>, Show)>, Next) {
    let dir = tempfile::tempdir().unwrap();
    let scratch = dir.path().to_path_buf();
    let service = serve(move || Core::scratch(&scratch, Scratch::Servers), |_| {}).unwrap();
    let (events, _heard) = channel();
    let started = RefCell::new(Vec::new());
    let start = |token, show| started.borrow_mut().push((token, show));
    let mut host = Host::new(&service, &events, None, Box::new(start));

    let (_window, theirs) = UnixStream::pair().unwrap();
    assert_eq!(host.arrived(theirs), Next::Serve);
    during(&mut host);
    let next = host.seated(Seated::Left);
    drop(host);
    drop(service);
    (started.into_inner(), next)
}

fn click(host: &mut Host) {
    host.told(Notice::Raise(Some("t1".into()), MINI));
}

#[test]
fn a_click_the_closing_window_never_answered_starts_another() {
    let (started, _) = closing(click);
    assert_eq!(started, [(Some("t1".to_string()), MINI)]);
}

#[test]
fn a_click_the_window_answered_starts_none() {
    let (started, _) = closing(|host| {
        click(host);
        host.seated(Seated::Raised);
    });
    assert_eq!(started, []);
}

#[test]
fn an_old_click_starts_none() {
    let (started, _) = closing(|host| {
        host.asked = Some((None, MINI, Instant::now() - ANSWER_WAIT));
    });
    assert_eq!(started, []);
}

#[test]
fn a_window_that_quits_is_not_started_again() {
    let (started, next) = closing(|host| {
        click(host);
        host.seated(Seated::Quit);
    });
    assert_eq!((started, next), (Vec::new(), Next::End(End::Done)));
}

#[test]
fn a_window_that_waits_takes_the_place_of_one_that_was_clicked() {
    let (_waiting, theirs) = UnixStream::pair().unwrap();
    let (started, _) = closing(|host| {
        click(host);
        host.arrived(theirs);
    });
    assert_eq!(started, []);
}

/// A window of a newer protocol is served by nobody older.
#[test]
fn a_window_that_asks_it_to_make_way_ends_it_for_a_new_one() {
    let dir = tempfile::tempdir().unwrap();
    let scratch = dir.path().to_path_buf();
    let service = serve(move || Core::scratch(&scratch, Scratch::Servers), |_| {}).unwrap();
    let (events, heard) = channel();
    let mut host = Host::new(&service, &events, None, Box::new(|_, _| {}));

    let (mut window, theirs) = UnixStream::pair().unwrap();
    assert_eq!(host.arrived(theirs), Next::Serve);
    send(&mut window, &ToService::MakeWay).unwrap();
    // The window stays: only its word can end the service.
    let until = Instant::now() + ANSWER_WAIT;
    let mut next = Next::Serve;
    while next == Next::Serve && Instant::now() < until {
        if let Ok(Event::Seated(what)) = heard.recv_timeout(Duration::from_millis(100)) {
            next = host.seated(what);
        }
    }
    drop(host);
    drop(service);
    assert_eq!(next, Next::End(End::Replaced));
}
