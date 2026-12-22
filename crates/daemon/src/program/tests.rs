use super::*;

#[test]
fn only_another_file_at_the_path_is_a_change() {
    let dir = std::env::temp_dir().join(format!("klang-program-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("klangd");
    std::fs::write(&path, "one").unwrap();
    let program = Program::at(&path).unwrap();
    assert!(!program.changed());

    std::fs::remove_file(&path).unwrap();
    assert!(!program.changed(), "no file is nothing to start");
    std::fs::write(dir.join("new"), "another one").unwrap();
    std::fs::rename(dir.join("new"), &path).unwrap();
    let changed = program.changed();
    let _ = std::fs::remove_dir_all(dir);
    assert!(changed);
}

#[test]
fn the_kernels_word_for_a_gone_file_is_no_part_of_the_path() {
    let gone = Path::new("/a/klangd (deleted)");
    assert_eq!(without_deleted(gone), Path::new("/a/klangd"));
    assert_eq!(without_deleted(Path::new("/a/b")), Path::new("/a/b"));
}
