use super::*;

#[test]
fn only_another_file_at_the_path_is_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("klangd");
    std::fs::write(&path, "one").unwrap();
    let program = Program::at(&path).unwrap();
    assert!(!program.changed());

    std::fs::remove_file(&path).unwrap();
    assert!(!program.changed(), "no file is nothing to start");
    std::fs::write(dir.path().join("new"), "another one").unwrap();
    std::fs::rename(dir.path().join("new"), &path).unwrap();
    let changed = program.changed();
    assert!(changed);
}

#[test]
fn the_kernels_word_for_a_gone_file_is_no_part_of_the_path() {
    let gone = Path::new("/a/klangd (deleted)");
    assert_eq!(without_deleted(gone), Path::new("/a/klangd"));
    assert_eq!(without_deleted(Path::new("/a/b")), Path::new("/a/b"));
}
