//! A camera's middle in `settings.yaml` that this klang cannot read.

use super::*;

/// A later klang may keep more or less of a middle; the rest of the file still counts.
#[test]
fn a_camera_middle_not_understood_is_dropped_alone() {
    let (_dir, file) = file();
    let kept = "{ front: [1, 0, 0, 0], yaw: 5, pitch: -3 }";

    for odd in ["{ front: [1, 0, 0, 0], yaw: 5 }", "a-later-one", "~"] {
        let yaml = format!("notify: false\nhead: {{ middles: {{ A: {kept}, B: {odd} }} }}\n");
        std::fs::write(&file, yaml).unwrap();
        let settings = Settings::load(&file, KeyStore::Memory).expect(odd);

        assert!(!settings.notify);
        let names: Vec<&String> = settings.head.middles.keys().collect();
        assert_eq!(names, ["A"], "{odd}");
    }
}

#[test]
fn middles_of_another_shape_leave_the_file_readable() {
    let (_dir, file) = file();

    for odd in ["~", "[1]", "later"] {
        std::fs::write(
            &file,
            format!("notify: false\nhead: {{ middles: {odd} }}\n"),
        )
        .unwrap();
        let settings = Settings::load(&file, KeyStore::Memory).expect(odd);

        assert!(!settings.notify);
        assert!(settings.head.middles.is_empty(), "{odd}");
    }
}

/// A camera's name may be private too; and a save, which reads its text again, says nothing.
#[test]
fn a_middle_left_aside_is_logged_once_without_its_words() {
    let (_dir, file) = file();
    std::fs::write(&file, "head: { middles: { hunter2: t0ken } }\n").unwrap();
    crate::testlog::listen();

    let mut settings = Settings::load(&file, KeyStore::Memory).unwrap();
    settings.save(&file, KeyStore::Memory).unwrap();
    settings.save(&file, KeyStore::Memory).unwrap();

    let warned = crate::testlog::warnings();
    assert_eq!(
        warned,
        ["unknown value for a setting or a queue: left aside"]
    );
}
