//! The queue of another device, listed among those laid aside.

use super::*;
use crate::core::Kept;

fn foreign(ids: &[&str], from: &str) -> Kept {
    Kept {
        at: Some(0),
        position_s: 63.5,
        songs: ids.iter().map(|id| song(id)).collect(),
        from: Some(from.to_string()),
        ..Kept::default()
    }
}

fn listed(run: &Run) -> Vec<Option<String>> {
    let begun = run.core.begun();
    begun.iter().map(|one| one.kept().from.clone()).collect()
}

#[test]
fn only_the_latest_of_another_device_is_listed_and_the_queue_stays() {
    let mut run = Run::new();
    run.step(Input::PutOn {
        songs: vec![song("a")],
        at: 0,
        guests: Guests::Never,
    });
    let queue = run.core.queue();

    run.step(Input::FromServer(foreign(&["b"], "handy")));
    run.step(Input::FromServer(foreign(&["c"], "laptop")));

    assert_eq!(listed(&run), [Some("laptop".to_string())]);
    assert_eq!(run.core.queue(), queue);
}

#[test]
fn a_full_list_keeps_its_five_beside_it() {
    let mut run = Run::new();
    let own = ["a", "b", "c", "d", "e"].map(|id| Kept {
        from: None,
        ..foreign(&[id], "")
    });
    run.step(Input::LayAside(own.to_vec()));
    run.step(Input::FromServer(foreign(&["f"], "handy")));

    assert_eq!(run.core.begun().len(), 6);
}

#[test]
fn an_own_place_of_the_same_songs_stays_also_over_a_restart() {
    let mut run = Run::new();
    let own = Kept {
        from: None,
        ..foreign(&["a"], "")
    };
    run.step(Input::LayAside(vec![own]));
    run.step(Input::FromServer(foreign(&["a"], "handy")));
    let kept = run
        .core
        .begun()
        .iter()
        .map(|one| one.kept().clone())
        .collect();
    assert_eq!(listed(&run), [Some("handy".to_string()), None]);

    let mut again = Run::new();
    again.step(Input::LayAside(kept));
    assert_eq!(listed(&again), [Some("handy".to_string()), None]);
}
