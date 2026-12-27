use klang_wire::{Page, Property};
use serde_json::Value;

use super::*;

/// What `property` was last set to.
fn told(updates: &[Update], page: Page) -> Value {
    let found = updates.iter().rev().find_map(|update| match update {
        Update::Set { property, value } if *property == Property::Page(page) => {
            Some(value.text().to_string())
        }
        _ => None,
    });

    serde_json::from_str(&found.expect("told")).unwrap()
}

#[test]
fn the_rules_of_a_smart_list_are_told() {
    let (mut core, dir) = demo_core("rules-load");

    core.load_rules(Some("most-played".into()));
    let updates = poll_reports(&mut core, 1);

    let page = told(&updates, Page::Rules);
    assert_eq!(page["id"], "most-played");
    assert_eq!(page["editable"], true);
    assert_eq!(page["rules"]["conditions"][0]["field"], "playCount");
    assert_eq!(reports(&updates)[0].outcome, Outcome::Ok);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn saved_rules_make_a_playlist_and_bad_ones_fail() {
    let (mut core, dir) = demo_core("rules-save");
    let rules = r#"{"conditions":[{"field":"year","op":"atLeast","value":1}],"limit":3}"#;

    core.save_rules(None, "Newest", rules.into());
    let saved = poll_reports(&mut core, 1);
    core.load_playlists();
    let listed = poll_reports(&mut core, 1);
    core.save_rules(None, "Bad", "{}".into());
    let bad = poll_reports(&mut core, 1);

    assert_eq!(reports(&saved)[0].outcome, Outcome::Ok);
    let lists = told(&listed, Page::Playlists);
    let made = lists.as_array().unwrap().last().unwrap();
    assert_eq!(
        (made["name"].as_str(), made["count"].as_u64()),
        (Some("Newest"), Some(3))
    );
    assert!(matches!(reports(&bad)[0].outcome, Outcome::Failed(_)));
    let _ = std::fs::remove_dir_all(dir);
}

/// The yes to a readable sign-in is one setting like the others, and says for which server.
#[test]
fn the_yes_to_a_plain_sign_in_is_kept() {
    let (mut core, dir) = demo_core("rules-plain");

    core.set_setting("navidrome.plain_login", "\"http://navi.lan\"")
        .unwrap();

    assert_eq!(core.settings.get().navidrome.plain_login, "http://navi.lan");
    let _ = std::fs::remove_dir_all(dir);
}
