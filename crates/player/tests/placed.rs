//! A song placed among others by how it sounds.

#![cfg(feature = "demo")]

use std::path::Path;

use klang_player::Library;

/// Placed alone, every song was the calmest and saddest there is.
#[test]
fn a_song_is_placed_among_the_others() {
    let world = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../demo/world.json"
    ));
    let dir = tempfile::tempdir().unwrap();
    let library = Library::demo(world, dir.path()).unwrap();
    let all = library.catalog(usize::MAX).unwrap();
    let loudest = all.iter().find(|sound| sound.energy == 1.0).unwrap();

    let some = library.catalog_with(5, loudest.song.clone()).unwrap();

    let own: Vec<_> = some
        .iter()
        .filter(|sound| sound.song.id == loudest.song.id)
        .collect();
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].energy, 1.0);
    assert!(some.len() >= 5, "{} songs", some.len());
}
