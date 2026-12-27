use std::path::Path;

use klang_navidrome::{Condition, Field, Match, Op, Order, Rules, Sort, Value};

use super::super::Demo;

fn demo() -> Demo {
    let world = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/world.json");

    Demo::load(&world).expect("the world loads")
}

fn ids_of(demo: &Demo, id: &str) -> Vec<String> {
    let (_, songs) = demo.playlist(id).unwrap();
    songs.into_iter().map(|song| song.id).collect()
}

fn condition(field: Field, op: Op, value: Value) -> Condition {
    Condition {
        field,
        op,
        value,
        to: None,
    }
}

fn newest_first(limit: u32) -> Rules {
    Rules {
        conditions: vec![condition(Field::Year, Op::AtLeast, Value::Number(1))],
        sort: Sort::Year,
        order: Order::Desc,
        limit: Some(limit),
        ..Rules::default()
    }
}

#[test]
fn the_most_played_list_opens_with_rules_that_make_it() {
    let demo = demo();
    let before = ids_of(&demo, "most-played");

    let list = demo.smart_list("most-played").unwrap();
    let rules = list.rules.expect("a smart list");
    demo.update_smart("most-played", &list.name, &rules)
        .unwrap();

    assert_eq!(ids_of(&demo, "most-played"), before);
}

#[test]
fn a_plain_list_has_no_rules() {
    let demo = demo();

    assert_eq!(demo.smart_list("late-night").unwrap().rules, None);
    assert!(
        demo.update_smart("late-night", "x", &newest_first(3))
            .is_none()
    );
    assert!(demo.smart_list("nope").is_none());
}

#[test]
fn a_list_of_rules_is_filled_listed_changed_and_deleted() {
    let demo = demo();
    demo.create_smart("Newest", &newest_first(4));
    let made = demo.playlists().pop().unwrap();

    assert_eq!(
        (made.name.as_str(), made.song_count, made.readonly),
        ("Newest", 4, true)
    );
    let years: Vec<u32> = demo
        .playlist(&made.id)
        .unwrap()
        .1
        .iter()
        .map(|s| s.year.unwrap())
        .collect();
    assert!(years.is_sorted_by(|a, b| a >= b), "{years:?}");
    assert_eq!(
        demo.smart_list(&made.id).unwrap().rules,
        Some(newest_first(4))
    );

    demo.update_smart(&made.id, "Two", &newest_first(2))
        .unwrap();
    assert_eq!(demo.playlist(&made.id).unwrap().0.song_count, 2);
    assert_eq!(demo.playlist(&made.id).unwrap().0.name, "Two");

    demo.rename_playlist(&made.id, "Three").unwrap();
    assert_eq!(demo.smart_list(&made.id).unwrap().name, "Three");
    assert!(demo.add_to_playlist(&made.id, &[]).is_none());
    demo.delete_playlist(&made.id).unwrap();
    assert!(demo.smart_list(&made.id).is_none());
}

#[test]
fn all_or_one_of_the_conditions_must_hold() {
    let demo = demo();
    let genre = demo.random(1)[0].genre.clone().unwrap();
    let conditions = vec![
        condition(Field::Genre, Op::Is, Value::Text(genre.to_lowercase())),
        condition(Field::Loved, Op::Is, Value::Flag(true)),
    ];
    let count = |all: Match, name: &str| {
        let rules = Rules {
            all,
            conditions: conditions.clone(),
            ..Rules::default()
        };
        demo.create_smart(name, &rules);
        demo.playlists().pop().unwrap().song_count
    };

    let both = count(Match::All, "a");
    let either = count(Match::Any, "b");

    assert!(both <= either, "{both} {either}");
    assert!(either > 0);
}

/// As Navidrome does: a song without a year is not "at most" any.
#[test]
fn a_song_without_a_year_is_not_an_old_one() {
    let mut song = demo().tracks[0].song.clone();
    song.year = None;
    let old = condition(Field::Year, Op::AtMost, Value::Number(1990));

    assert!(!super::takes(&old, &song, 0));
    song.year = Some(1990);
    assert!(super::takes(&old, &song, 0));
}
