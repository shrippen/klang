//! How restless presets of known collections are, measured (`examples/measure.rs`).

use crate::Motion;

/// One record a preset: the hash of its content (`hash.rs`, little-endian) and its rank
/// among all that move, 0..=254, or `STILL`. Sorted by hash. A binary file, because 12,000 lines of
/// Rust or YAML would be neither read nor edited by anybody, and ten times as large. It
/// holds nothing of the presets' own text.
const TABLE: &[u8] = include_bytes!("known.bin");
const RECORD: usize = 9;
/// The rank byte of a preset that shows nothing or stands still; `measure.rs` writes it.
const STILL: u8 = u8::MAX;

pub(crate) fn motion(hash: u64) -> Motion {
    lookup(TABLE, hash).map_or(Motion::Unknown, meaning)
}

fn meaning(rank: u8) -> Motion {
    match rank {
        STILL => Motion::Still,
        _ => Motion::Measured(f32::from(rank) / f32::from(STILL - 1)),
    }
}

fn lookup(table: &[u8], hash: u64) -> Option<u8> {
    let (records, _) = table.as_chunks::<RECORD>();
    let key = |record: &[u8; RECORD]| {
        let (hash, _) = record.split_first_chunk().unwrap_or((&[0; 8], &[]));
        u64::from_le_bytes(*hash)
    };
    let at = records.binary_search_by_key(&hash, key).ok()?;
    Some(records[at][RECORD - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(records: &[(u64, u8)]) -> Vec<u8> {
        records
            .iter()
            .flat_map(|&(hash, rank)| hash.to_le_bytes().into_iter().chain([rank]))
            .collect()
    }

    #[test]
    fn finds_by_bisection() {
        let some = table(&[(1, 10), (5, 20), (0x0100, 30), (u64::MAX, 40)]);
        for (hash, rank) in [(1, 10), (5, 20), (0x0100, 30), (u64::MAX, 40)] {
            assert_eq!(lookup(&some, hash), Some(rank));
        }
        assert_eq!(lookup(&some, 0), None);
        assert_eq!(lookup(&some, 6), None);
        assert_eq!(lookup(&[], 1), None);
    }

    #[test]
    fn the_table_is_whole_and_sorted() {
        let (records, rest) = TABLE.as_chunks::<RECORD>();
        assert!(rest.is_empty());
        assert!(records.len() > 10_000, "{}", records.len());
        let hashes = records
            .iter()
            .map(|r| u64::from_le_bytes(r[..8].try_into().unwrap()));
        assert!(hashes.is_sorted_by(|a, b| a < b));
    }

    #[test]
    fn a_rank_or_the_mark() {
        assert_eq!(meaning(0), Motion::Measured(0.0));
        assert_eq!(meaning(254), Motion::Measured(1.0));
        assert_eq!(meaning(255), Motion::Still);
    }

    #[test]
    fn the_table_marks_what_shows_nothing() {
        let (records, _) = TABLE.as_chunks::<RECORD>();
        let still = records.iter().filter(|r| r[RECORD - 1] == STILL).count();
        // 390 of 12,315 in the last run
        assert!((300..500).contains(&still), "{still}");
    }
}
