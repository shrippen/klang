use std::time::{Duration, Instant};

use super::*;

/// (title, artist, album)
const SONGS: [[&str; 3]; 8] = [
    ["Für Elise", "Ludwig van Beethoven", "Klavierstücke"],
    ["Nebelhorn", "Die Küstenwache", "Hafen"],
    ["Nebel", "Rammstein", "Mutter"],
    ["Don't Stop Me Now", "Queen", "Jazz"],
    ["Halo", "Beyoncé", "I Am"],
    ["Nebelhorn Reprise", "Die Küstenwache", "Hafen"],
    ["Hafenkante", "Küstenkinder", "Am Nebelhorn"],
    ["Ace of Spades", "Motörhead", "Ace of Spades"],
];

/// The titles found, best first.
fn found(text: &str) -> Vec<&'static str> {
    let index = Index::new(SONGS);
    let Some(query) = Query::new(text) else {
        return Vec::new();
    };
    let hits = index.search(&query, SONGS.len());

    hits.into_iter().map(|(_, place)| SONGS[place][0]).collect()
}

#[test]
fn typos_are_forgiven_by_the_length_of_the_word() {
    // 4 to 7 letters: one; a swap is one.
    assert_eq!(found("beethoven fur elsie"), ["Für Elise"]);
    assert_eq!(found("quen stop"), ["Don't Stop Me Now"]);
    // 8 and more: two.
    assert!(found("betohoven").contains(&"Für Elise"));
    assert!(found("nebelhon").contains(&"Nebelhorn"));
    // Up to 3: none.
    assert_eq!(found("jaz"), ["Don't Stop Me Now"]);
    assert!(found("jzz").is_empty());
    // Two typos in a short word are too many.
    assert!(found("qeun").len() <= 1);
    assert!(found("xqzn").is_empty());
}

#[test]
fn umlauts_and_accents_come_as_they_are_typed() {
    for typed in ["für elise", "fur elise", "fuer elise", "FÜR ELISE"] {
        assert_eq!(found(typed).first(), Some(&"Für Elise"), "{typed}");
    }
    assert_eq!(found("beyonce"), ["Halo"]);
    assert_eq!(found("motoerhead"), ["Ace of Spades"]);
    assert_eq!(found("motorhead"), ["Ace of Spades"]);
    assert_eq!(found("dont stop"), ["Don't Stop Me Now"]);
    assert_eq!(found("don't stop"), ["Don't Stop Me Now"]);
}

#[test]
fn words_come_in_any_order_from_any_field() {
    assert_eq!(found("elise beethov"), ["Für Elise"]);
    assert_eq!(found("mutter rammst nebel"), ["Nebel"]);
    // Every word must fit.
    assert!(found("nebel beethoven").is_empty());
}

#[test]
fn exact_stands_before_start_part_and_typo() {
    assert_eq!(
        found("nebel"),
        ["Nebel", "Nebelhorn", "Nebelhorn Reprise", "Hafenkante"]
    );
    // The whole name first, a longer one next, an album last.
    assert_eq!(
        found("nebelhorn"),
        ["Nebelhorn", "Nebelhorn Reprise", "Hafenkante"]
    );
    // "kant" is inside "Hafenkante" and one typo from nothing better.
    assert_eq!(found("kante"), ["Hafenkante"]);
}

#[test]
fn a_typo_hit_stands_behind_every_exact_one() {
    let items = [["Hosen", "", ""], ["Rosen", "", ""], ["Rosenrot", "", ""]];
    let index = Index::new(items);
    let query = Query::new("rosen").unwrap();
    let places: Vec<usize> = index.search(&query, 3).iter().map(|hit| hit.1).collect();

    assert_eq!(places, [1, 2, 0]);
}

#[test]
fn nothing_typed_is_no_query() {
    assert!(Query::new("").is_none());
    assert!(Query::new("  - ").is_none());
}

#[test]
fn only_so_many_come() {
    let index = Index::new(SONGS);
    let query = Query::new("nebel").unwrap();
    assert_eq!(index.search(&query, 2).len(), 2);
    assert!(index.search(&query, 0).is_empty());
}

/// Words of a made-up library, the same every run.
fn word(mut seed: u64) -> String {
    const PARTS: [&str; 24] = [
        "ne", "bel", "horn", "ka", "ri", "so", "lu", "ten", "mar", "vi", "da", "schü", "ge", "ro",
        "an", "el", "tri", "po", "wa", "min", "zu", "fe", "st", "ha",
    ];
    let mut out = String::new();
    for _ in 0..=seed % 3 + 1 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        out.push_str(PARTS[(seed >> 33) as usize % PARTS.len()]);
    }

    out
}

/// The memory of this process, MiB.
fn resident() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find(|line| line.starts_with("VmRSS:"));
    let kib = line.and_then(|line| line.split_whitespace().nth(1));

    kib.and_then(|kib| kib.parse().ok()).unwrap_or(0) / 1024
}

/// 200 000 songs: each letter typed is answered in time. The limit holds in release only.
#[test]
#[expect(clippy::print_stdout, reason = "the measured times are what it says")]
fn a_letter_typed_is_answered_in_time() {
    const COUNT: u64 = 200_000;
    const LIMIT: Duration = Duration::from_millis(30);

    let before = resident();
    let building = Instant::now();
    let index = Index::new((0..COUNT).map(|i| {
        let title = format!("{} {} {i}", word(i * 7), word(i * 13 + 1));
        let artist = format!("{} {}", word(i / 20 * 3 + 2), word(i / 20 * 5 + 3));
        let album = format!("{} {}", word(i / 10 * 11 + 4), word(i / 10 * 17 + 5));
        [title, artist, album]
    }));
    let built = building.elapsed();

    let mut slowest = Duration::ZERO;
    let typed = "nebelhron schuten marvi";
    for end in 1..=typed.len() {
        let Some(query) = Query::new(&typed[..end]) else {
            continue;
        };
        let asked = Instant::now();
        let hits = index.search(&query, 12);
        let took = asked.elapsed();
        slowest = slowest.max(took);
        println!("{:>24} {took:>10.1?} {} hits", &typed[..end], hits.len());
    }
    println!(
        "{COUNT} songs: {} words, index built in {built:.1?}, +{} MiB, slowest letter {slowest:.1?}",
        index.vocabulary.words.len(),
        resident().saturating_sub(before),
    );
    if !cfg!(debug_assertions) {
        assert!(slowest < LIMIT, "{slowest:?}");
    }
}
