//! The item without a bus: what it shows and what its clicks ask for.

use super::*;
use crate::mpris::Track;

fn playing(title: &str, artist: &str) -> Now {
    Now {
        playing: Playing::Yes,
        track: Some(Track {
            title: title.into(),
            artist: artist.into(),
            ..Track::default()
        }),
        can_play: true,
        can_skip: true,
        ..Now::default()
    }
}

fn item(lang: Lang, now: &Now) -> (Item, Receiver<Wish>) {
    let (ask, wishes) = channel();
    let mut item = Item::new(lang, ask);
    item.shown = Shown::of(now);
    (item, wishes)
}

/// Label and whether it can be pressed; "-" for a separator.
fn lines(item: &Item) -> Vec<(String, bool)> {
    let line = |entry: MenuItem<Item>| match entry {
        MenuItem::Standard(entry) => (entry.label, entry.enabled),
        _ => ("-".to_string(), false),
    };
    item.menu().into_iter().map(line).collect()
}

fn press(item: &mut Item, label: &str) {
    let found = item.menu().into_iter().find_map(|entry| match entry {
        MenuItem::Standard(entry) if entry.label == label => Some(entry),
        _ => None,
    });
    let entry = found.expect("no such entry");
    (entry.activate)(item);
}

fn owned(lines: &[(&str, bool)]) -> Vec<(String, bool)> {
    let own = |(label, on): &(&str, bool)| (label.to_string(), *on);
    lines.iter().map(own).collect()
}

#[test]
fn the_menu_names_the_song_and_is_german() {
    let (item, _wishes) = item(Lang::German, &playing("Ebbe", "Theo"));
    let wanted = [
        ("Ebbe – Theo", false),
        ("Fenster öffnen", true),
        ("-", false),
        ("Pause", true),
        ("Nächster Song", true),
        ("Voriger Song", true),
        ("-", false),
        ("Beenden", true),
    ];
    assert_eq!(lines(&item), owned(&wanted));
}

#[test]
fn without_a_song_only_the_window_and_the_end_can_be_had() {
    let (item, _wishes) = item(Lang::English, &Now::default());
    let wanted = [
        ("Open window", true),
        ("-", false),
        ("Play", false),
        ("Next", false),
        ("Previous", false),
        ("-", false),
        ("Quit", true),
    ];
    assert_eq!(lines(&item), owned(&wanted));
    assert_eq!(item.tool_tip().title, "klang");
    assert_eq!(item.icon_name(), ICON_PAUSED);
}

#[test]
fn the_tooltip_and_the_icon_follow_the_song() {
    let (item, _wishes) = item(Lang::English, &playing("a_b", ""));
    assert_eq!(item.tool_tip().title, "a_b");
    assert_eq!(item.icon_name(), ICON_PLAYING);
    assert_eq!(lines(&item)[0].0, "a__b", "read as an accelerator");
}

#[test]
fn clicks_and_entries_ask_for_what_they_say() {
    let (mut item, wishes) = item(Lang::English, &playing("Ebbe", "Theo"));
    item.activate(0, 0);
    item.secondary_activate(0, 0);
    for label in ["Open window", "Pause", "Next", "Previous", "Quit"] {
        press(&mut item, label);
    }
    item.shown.playing = Playing::Paused;
    press(&mut item, "Play");

    let asked: Vec<Wish> = wishes.try_iter().collect();
    let wanted = [
        Wish::Raise(None),
        Wish::PlayPause,
        Wish::Raise(None),
        Wish::Pause,
        Wish::Next,
        Wish::Back,
        Wish::Quit,
        Wish::Play,
    ];
    assert_eq!(asked, wanted);
}

#[test]
fn the_first_locale_set_names_the_language() {
    let lang = |set: &[(&str, &str)]| {
        Lang::of(|name| {
            let found = set.iter().find(|(var, _)| *var == name);
            found.map(|(_, value)| value.to_string())
        })
    };
    assert_eq!(lang(&[]), Lang::English);
    assert_eq!(lang(&[("LANG", "de_DE.UTF-8")]), Lang::German);
    let over = [("LC_MESSAGES", "en_GB.UTF-8"), ("LANG", "de_DE.UTF-8")];
    assert_eq!(lang(&over), Lang::English);
    let empty = [("LC_ALL", ""), ("LC_MESSAGES", "de_AT.UTF-8")];
    assert_eq!(lang(&empty), Lang::German);
}

#[test]
fn only_a_change_is_told() {
    let (shows, told) = channel();
    let mut panel = Panel {
        shows,
        wishes: channel().1,
        told: Shown::default(),
    };
    let mut now = playing("Ebbe", "Theo");
    panel.tell(&Now::default());
    panel.tell(&now);
    // Neither the position nor the volume is shown.
    now.position_s = 12.0;
    now.volume = 0.5;
    panel.tell(&now);
    now.playing = Playing::Paused;
    panel.tell(&now);

    let shown: Vec<Playing> = told.try_iter().map(|shown| shown.playing).collect();
    assert_eq!(shown, [Playing::Yes, Playing::Paused]);
}
