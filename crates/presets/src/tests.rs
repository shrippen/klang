use std::io::{BufRead, BufReader, Cursor, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use sha2::{Digest, Sha256};

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::*;

const LIMITS: Limits = Limits {
    archive: 1 << 20,
    file: 1000,
    total: 2000,
    entries: 10,
};

enum Entry {
    File(&'static str, Vec<u8>),
    Link(&'static str, &'static str),
}

fn file(name: &'static str, text: &str) -> Entry {
    Entry::File(name, text.into())
}

fn archive(entries: &[Entry]) -> Vec<u8> {
    let mut made = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for entry in entries {
        match entry {
            Entry::File(name, bytes) => {
                made.start_file(*name, options).unwrap();
                made.write_all(bytes).unwrap();
            }
            Entry::Link(name, to) => made.add_symlink(*name, *to, options).unwrap(),
        }
    }
    let bytes = made.finish().unwrap().into_inner();
    assert!(ZipArchive::new(Cursor::new(&bytes)).is_ok());
    bytes
}

/// Answers one request per reply, in order; gives the address.
fn server(replies: Vec<(&'static str, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for (status, body) in replies {
            let mut stream = listener.accept().unwrap().0;
            let mut asked = BufReader::new(&stream);
            let mut line = String::new();
            while line != "\r\n" {
                line.clear();
                asked.read_line(&mut line).unwrap();
            }
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            // The asker may have given up by now.
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    address
}

/// The content sum as `sha256sum` over the files in order of their paths makes it.
fn sum(files: &[(&str, &str)]) -> String {
    let hex = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes));
    let mut files = files.to_vec();
    files.sort();
    let lines: String = files
        .iter()
        .map(|(path, text)| format!("{}  {path}\n", hex(text.as_bytes())))
        .collect();
    hex(lines.as_bytes())
}

/// What `good` brings.
const PRESETS: &[(&str, &str)] = &[("Dancer/a.milk", "a"), ("b.MILK", "b")];
const TEXTURES: &[(&str, &str)] = &[("textures/t.jpg", "t")];

fn packs_of(address: &str, presets: &[(&str, &str)], textures: &[(&str, &str)]) -> [Pack; 2] {
    let pack = |name: &str, to, keep, files| Pack {
        url: format!("{address}/{name}"),
        to,
        keep,
        sha256: sum(files),
    };
    [
        pack("p", "presets", &["milk"], presets),
        pack("t", "textures", &["jpg"], textures),
    ]
}

fn packs(address: &str) -> [Pack; 2] {
    packs_of(address, PRESETS, TEXTURES)
}

fn good() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "200 OK",
            archive(&[
                file("top-abc/Dancer/a.milk", "a"),
                file("top-abc/b.MILK", "b"),
                file("top-abc/run.sh", "x"),
            ]),
        ),
        ("200 OK", archive(&[file("top-def/textures/t.jpg", "t")])),
    ]
}

fn run(replies: Vec<(&'static str, Vec<u8>)>, into: &Path) -> Result<(), Failure> {
    let address = server(replies);
    let stop = AtomicBool::new(false);
    fetch(&packs(&address), into, LIMITS, &stop, &mut |_| {})
}

/// Every file below `folder`, sorted.
fn files(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut open = vec![folder.to_path_buf()];
    while let Some(at) = open.pop() {
        for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
            match entry.path().is_dir() {
                true => open.push(entry.path()),
                false => found.push(
                    entry
                        .path()
                        .strip_prefix(folder)
                        .unwrap()
                        .display()
                        .to_string(),
                ),
            }
        }
    }
    found.sort();
    found
}

#[test]
fn the_packs_land_in_their_folders() {
    let room = tempfile::tempdir().unwrap();
    let into = room.path().join("milkdrop");
    std::fs::create_dir_all(into.join("presets")).unwrap();
    std::fs::write(into.join("presets/old.milk"), "old").unwrap();
    let replies = good();
    let sizes: u64 = replies.iter().map(|r| r.1.len() as u64).sum();
    let address = server(replies);
    let mut got = 0;

    let stop = AtomicBool::new(false);
    fetch(&packs(&address), &into, LIMITS, &stop, &mut |n| got = n).unwrap();

    // without a note of its own making, what lay there is not klang's to remove
    let expected = [
        "klang-files.yaml",
        "presets/Dancer/a.milk",
        "presets/b.MILK",
        "presets/old.milk",
        "textures/textures/t.jpg",
    ];
    assert_eq!(files(&into), expected);
    assert_eq!(got, sizes);
    // nothing beside it is left
    assert_eq!(std::fs::read_dir(room.path()).unwrap().count(), 1);
}

#[test]
fn a_bad_archive_changes_nothing() {
    let cases: [(&str, Vec<u8>); 9] = [
        (
            "up past the top folder",
            archive(&[file("top/../evil.milk", "e")]),
        ),
        (
            "out of the folder",
            archive(&[file("top/../../evil.milk", "e")]),
        ),
        ("absolute", archive(&[file("/tmp/evil.milk", "e")])),
        (
            "a link",
            archive(&[Entry::Link("top/a.milk", "/etc/passwd")]),
        ),
        (
            "a file too large",
            archive(&[Entry::File("top/a.milk", vec![b'a'; 1001])]),
        ),
        (
            "too much together",
            archive(&[
                Entry::File("top/a.milk", vec![b'a'; 900]),
                Entry::File("top/b.milk", vec![b'b'; 900]),
                Entry::File("top/c.milk", vec![b'c'; 900]),
            ]),
        ),
        (
            "too many",
            archive(
                &(0..11)
                    .map(|_| Entry::File(NAMES.next(), vec![]))
                    .collect::<Vec<_>>(),
            ),
        ),
        (
            "twice",
            archive(&[file("top/a.milk", "a"), file("other/a.milk", "b")]),
        ),
        ("no zip", b"<html>".to_vec()),
    ];
    for (what, bytes) in cases {
        let room = tempfile::tempdir().unwrap();
        let into = room.path().join("milkdrop");
        std::fs::create_dir_all(&into).unwrap();
        std::fs::write(into.join("old.milk"), "old").unwrap();

        assert_eq!(
            run(vec![("200 OK", bytes)], &into),
            Err(Failure::Archive),
            "{what}"
        );

        assert_eq!(files(room.path()), ["milkdrop/old.milk"], "{what}");
    }
}

/// Names for a full archive.
struct Names;
const NAMES: Names = Names;
impl Names {
    fn next(&self) -> &'static str {
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        format!("top/{n}.milk").leak()
    }
}

#[test]
fn a_refusal_and_no_server_are_told_apart() {
    let room = tempfile::tempdir().unwrap();
    let into = room.path().join("milkdrop");
    let refused = run(vec![("404 Not Found", Vec::new())], &into);
    assert_eq!(refused, Err(Failure::Refused));

    let nobody = packs("http://127.0.0.1:1");
    let stop = AtomicBool::new(false);
    let gone = fetch(&nobody, &into, LIMITS, &stop, &mut |_| {});
    assert_eq!(gone, Err(Failure::Unreachable));
    assert!(files(room.path()).is_empty() && !into.exists());
}

#[test]
fn a_failure_of_the_second_pack_leaves_nothing() {
    let room = tempfile::tempdir().unwrap();
    let into = room.path().join("milkdrop");
    let mut replies = good();
    replies[1] = ("500 Internal Server Error", Vec::new());

    assert_eq!(run(replies, &into), Err(Failure::Refused));
    assert_eq!(std::fs::read_dir(room.path()).unwrap().count(), 0);
}

#[test]
fn stopped_leaves_nothing() {
    let room = tempfile::tempdir().unwrap();
    let into = room.path().join("milkdrop");
    let address = server(good());
    let stop = AtomicBool::new(false);

    let end = fetch(&packs(&address), &into, LIMITS, &stop, &mut |_| {
        stop.store(true, Ordering::Relaxed);
    });

    assert_eq!(end, Err(Failure::Stopped));
    assert_eq!(std::fs::read_dir(room.path()).unwrap().count(), 0);
}

#[test]
fn a_full_disk_is_named() {
    let full = std::io::Error::from(std::io::ErrorKind::StorageFull);
    assert_eq!(write_failure(&full), Failure::Full);
    let other = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
    assert_eq!(write_failure(&other), Failure::Write);
}

/// Another state of the collection: `a` is gone, `b` has changed, `c` is new.
fn later(into: &Path) -> Result<(), Failure> {
    let replies = vec![
        (
            "200 OK",
            archive(&[file("top/b.MILK", "b2"), file("top/c.milk", "c")]),
        ),
        ("200 OK", archive(&[file("top/textures/t.jpg", "t")])),
    ];
    let address = server(replies);
    let packs = packs_of(&address, &[("b.MILK", "b2"), ("c.milk", "c")], TEXTURES);
    fetch(&packs, into, LIMITS, &AtomicBool::new(false), &mut |_| {})
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn a_new_fetch_replaces_only_what_it_made() {
    let room = tempfile::tempdir().unwrap();
    let into = room.path().join("milkdrop");
    run(good(), &into).unwrap();
    std::fs::write(into.join("notes.txt"), "mine").unwrap();
    std::fs::create_dir_all(into.join("presets/Own")).unwrap();
    std::fs::write(into.join("presets/Own/mine.milk"), "mine").unwrap();
    // changed by hand, and one at a path the collection brings later
    std::fs::write(into.join("presets/Dancer/a.milk"), "edited").unwrap();
    std::fs::write(into.join("presets/c.milk"), "my c").unwrap();
    std::os::unix::fs::symlink("/nowhere", into.join("presets/link.milk")).unwrap();

    later(&into).unwrap();

    assert_eq!(read(&into.join("notes.txt")), "mine");
    assert_eq!(read(&into.join("presets/Own/mine.milk")), "mine");
    assert_eq!(read(&into.join("presets/Dancer/a.milk")), "edited");
    assert_eq!(read(&into.join("presets/c.milk")), "my c");
    assert_eq!(read(&into.join("presets/b.MILK")), "b2");
    let link = std::fs::read_link(into.join("presets/link.milk")).unwrap();
    assert_eq!(link, Path::new("/nowhere"));
}

#[test]
fn what_it_made_and_nobody_touched_goes() {
    let room = tempfile::tempdir().unwrap();
    let into = room.path().join("milkdrop");
    run(good(), &into).unwrap();

    later(&into).unwrap();

    let expected = [
        "klang-files.yaml",
        "presets/b.MILK",
        "presets/c.milk",
        "textures/textures/t.jpg",
    ];
    assert_eq!(files(&into), expected);
}

#[test]
fn a_folder_set_aside_by_a_crash_comes_back() {
    let room = tempfile::tempdir().unwrap();
    let aside = room.path().join("milkdrop.old");
    std::fs::create_dir_all(&aside).unwrap();
    std::fs::write(aside.join("mine.milk"), "mine").unwrap();
    let into = room.path().join("milkdrop");

    run(good(), &into).unwrap();

    assert_eq!(read(&into.join("mine.milk")), "mine");
    assert!(!aside.exists());
}

#[test]
fn another_content_than_the_pinned_one_is_refused() {
    let cases = [
        ("changed", vec![("Dancer/a.milk", "A"), ("b.MILK", "b")]),
        ("renamed", vec![("Dancer/z.milk", "a"), ("b.MILK", "b")]),
        ("one missing", vec![("b.MILK", "b")]),
        ("one more", [PRESETS, &[("x.milk", "x")]].concat()),
    ];
    for (what, expected) in cases {
        let room = tempfile::tempdir().unwrap();
        let into = room.path().join("milkdrop");
        let address = server(good());
        let packs = packs_of(&address, &expected, TEXTURES);
        let stop = AtomicBool::new(false);

        let end = fetch(&packs, &into, LIMITS, &stop, &mut |_| {});

        assert_eq!(end, Err(Failure::Archive), "{what}");
        assert!(!into.exists(), "{what}");
    }
}
