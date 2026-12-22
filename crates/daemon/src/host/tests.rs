use super::*;

const LINGER_TEST: Duration = Duration::from_secs(100);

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
        let command = window_command(command, World::Demo, token.map(String::from));
        let set = command.get_envs().find(|(name, _)| *name == TOKEN_VAR);
        set.map(|(_, value)| value.map(|value| value.to_string_lossy().into_owned()))
    };
    assert_eq!(token(Some("t1")), Some(Some("t1".to_string())));
    assert_eq!(token(None), Some(None), "an inherited one stays");
}
