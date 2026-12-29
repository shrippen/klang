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

fn run(replies: Vec<(&'static str, Vec<u8>)>, into: &Path) -> Result<Came, Failure> {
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
    let into = room.path().join("home/collection");
    let replies = good();
    let sizes: u64 = replies.iter().map(|r| r.1.len() as u64).sum();
    let address = server(replies);
    let mut got = 0;

    let stop = AtomicBool::new(false);
    let came = fetch(&packs(&address), &into, LIMITS, &stop, &mut |n| got = n).unwrap();

    assert_eq!(
        came,
        Came {
            folder: into.clone(),
            how: How::Fetched
        }
    );
    let expected = [
        "presets/Dancer/a.milk",
        "presets/b.MILK",
        "textures/textures/t.jpg",
    ];
    assert_eq!(files(&into), expected);
    assert_eq!(got, sizes);
    // nothing beside it is left
    assert_eq!(
        std::fs::read_dir(room.path().join("home")).unwrap().count(),
        1
    );
}

/// Nobody answers there: whatever succeeds with it has not asked.
const NOBODY: &str = "http://127.0.0.1:1";

fn again(into: &Path) -> Result<Came, Failure> {
    let stop = AtomicBool::new(false);
    fetch(&packs(NOBODY), into, LIMITS, &stop, &mut |_| {})
}

#[test]
fn what_is_there_whole_is_not_fetched_again() {
    let room = tempfile::tempdir().unwrap();
    let into = room.path().join("collection");
    run(good(), &into).unwrap();
    std::fs::write(into.join("presets/mine.milk"), "mine").unwrap();
    std::fs::remove_file(into.join("presets/b.MILK")).unwrap();
    let before = files(room.path());

    let came = again(&into).unwrap();

    assert_eq!(
        came,
        Came {
            folder: into,
            how: How::There
        }
    );
    assert_eq!(files(room.path()), before);
}

#[test]
fn a_name_taken_by_something_else_is_left_alone() {
    let room = tempfile::tempdir().unwrap();
    let into = room.path().join("collection");
    std::fs::create_dir_all(into.join("presets")).unwrap();
    std::fs::write(into.join("presets/mine.milk"), "mine").unwrap();
    std::fs::write(room.path().join("collection-2"), "a file").unwrap();

    let came = run(good(), &into).unwrap();

    assert_eq!(came.folder, room.path().join("collection-3"));
    assert_eq!(came.how, How::Fetched);
    assert_eq!(files(&into), ["presets/mine.milk"]);
    // and that one counts from now on
    assert_eq!(again(&into).unwrap().folder, came.folder);
}

#[test]
fn a_home_that_is_a_link_stays_one() {
    let room = tempfile::tempdir().unwrap();
    let disk = room.path().join("disk");
    std::fs::create_dir(&disk).unwrap();
    let home = room.path().join("home");
    std::os::unix::fs::symlink(&disk, &home).unwrap();

    run(good(), &home.join("collection")).unwrap();

    assert_eq!(std::fs::read_link(&home).unwrap(), disk);
    assert!(disk.join("collection/presets/b.MILK").exists());
}

#[test]
fn only_its_own_temporary_folder_goes() {
    let cases = [(good(), true), (vec![("404 Not Found", Vec::new())], false)];
    for (replies, comes) in cases {
        let room = tempfile::tempdir().unwrap();
        let others = [".download-1-1/x", "collection.old/x", "collection.part/x"];
        for other in others {
            let path = room.path().join(other);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "other").unwrap();
        }

        let came = run(replies, &room.path().join("collection"));

        assert_eq!(came.is_ok(), comes);
        let left = files(room.path());
        let left: Vec<&str> = left
            .iter()
            .map(String::as_str)
            .filter(|f| !f.starts_with("collection/"))
            .collect();
        assert_eq!(left, others);
        let folders = std::fs::read_dir(room.path()).unwrap().count();
        assert_eq!(folders, others.len() + usize::from(comes));
    }
}

/// Another download, of the demo's service say, is done while this one still loads.
#[test]
fn a_collection_that_came_meanwhile_is_kept() {
    let room = tempfile::tempdir().unwrap();
    let into = room.path().join("collection");
    let address = server(good());
    let stop = AtomicBool::new(false);
    let theirs = || {
        std::fs::create_dir_all(into.join("presets")).unwrap();
        std::fs::create_dir_all(into.join("textures")).unwrap();
        std::fs::write(into.join("presets/theirs.milk"), "t").unwrap();
        std::fs::write(into.join("textures/theirs.jpg"), "t").unwrap();
    };

    let came = fetch(&packs(&address), &into, LIMITS, &stop, &mut |_| theirs()).unwrap();

    assert_eq!(came.how, How::There);
    assert_eq!(files(room.path()).len(), 2);
}

/// One pack with `bytes`, whose content sum is that of `files`.
fn lone(bytes: Vec<u8>, content: &[(&str, &str)], limits: Limits) -> Result<Came, Failure> {
    let room = tempfile::tempdir().unwrap();
    let into = room.path().join("collection");
    let address = server(vec![("200 OK", bytes)]);
    let [presets, _] = packs_of(&address, content, &[]);
    let stop = AtomicBool::new(false);

    let came = fetch(&[presets], &into, limits, &stop, &mut |_| {});

    if came.is_err() {
        assert_eq!(files(room.path()), Vec::<String>::new());
    }
    came
}

/// Paths and contents a sum is made of.
type Content<'a> = Vec<(&'a str, &'a str)>;

/// Each case brings the content sum that would fit without the rule it is for: only the rule
/// refuses it.
#[test]
fn a_bad_archive_is_refused_though_its_content_fits() {
    let large = "a".repeat(1001);
    let third = "a".repeat(900);
    let many: Vec<String> = (0..11).map(|n| format!("{n}.milk")).collect();
    let cases: [(&str, Vec<u8>, Content); 9] = [
        // no ".." between slashes: only `enclosed_name` sees where this leads
        (
            "out by backslashes",
            archive(&[file("top\\..\\..\\evil.milk", "e")]),
            vec![],
        ),
        (
            "out of the folder",
            archive(&[file("top/../../evil.milk", "e")]),
            vec![],
        ),
        (
            "up past the top folder",
            archive(&[file("top/../evil.milk", "e")]),
            vec![],
        ),
        (
            "absolute",
            archive(&[file("/tmp/evil.milk", "e")]),
            vec![("evil.milk", "e")],
        ),
        (
            "a link",
            archive(&[Entry::Link("top/a.milk", "/etc/passwd")]),
            vec![("a.milk", "/etc/passwd")],
        ),
        (
            "a file too large",
            archive(&[Entry::File("top/a.milk", large.clone().into())]),
            vec![("a.milk", &large)],
        ),
        (
            "too much together",
            archive(&[
                Entry::File("top/a.milk", third.clone().into()),
                Entry::File("top/b.milk", third.clone().into()),
                Entry::File("top/c.milk", third.clone().into()),
            ]),
            vec![("a.milk", &third), ("b.milk", &third), ("c.milk", &third)],
        ),
        (
            "too many",
            archive(
                &many
                    .iter()
                    .map(|n| Entry::File(format!("top/{n}").leak(), vec![]))
                    .collect::<Vec<_>>(),
            ),
            many.iter().map(|n| (n.as_str(), "")).collect(),
        ),
        ("no zip", b"<html>".to_vec(), vec![]),
    ];
    for (what, bytes, content) in cases {
        let end = lone(bytes, &content, LIMITS);
        assert_eq!(end, Err(Failure::Archive), "{what}");
    }

    let twice = archive(&[file("top/a.milk", "a"), file("other/a.milk", "a")]);
    assert_eq!(
        lone(twice, &[("a.milk", "a")], LIMITS),
        Err(Failure::Archive)
    );

    let small = Limits {
        archive: 100,
        ..LIMITS
    };
    let long = archive(&[file("top/a.milk", "a")]);
    assert_eq!(lone(long, &[("a.milk", "a")], small), Err(Failure::Archive));
}

#[test]
fn a_refusal_and_no_server_are_told_apart() {
    let room = tempfile::tempdir().unwrap();
    let into = room.path().join("milkdrop");
    let refused = run(vec![("404 Not Found", Vec::new())], &into);
    assert_eq!(refused, Err(Failure::Refused));
    // the folder the collections lie in stays
    assert!(room.path().exists());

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
