//! The DJ's modes: one entry each, saying what the servers are asked and which of their
//! songs fit. What is queued, taken out or left alone is the same for all (`dj.rs`).
//!
//! ```text
//!   DjMode ──▶ Mode { ask, why, beside, pick, block }
//!   A new one: a variant of `DjMode`, an entry here, a row in `qml/dj.js`.
//! ```

use klang_navidrome::Song;

use super::Wish;
use crate::core::Guest;
use crate::date::parse_day;
use crate::settings::DjMode;

/// Days without a play until a song counts as not heard for long.
const LONG_AGO_DAYS: i64 = 180;
/// A song played today or yesterday is no guest of the Discover DJ.
const LATELY_DAYS: i64 = 2;
/// Plays from which a song is a proven one.
const OFTEN_PLAYS: u32 = 5;
/// Stars from which a song is loved.
const LOVED_STARS: u8 = 4;
/// Years a song of the same time may be apart.
const ERA_YEARS: u32 = 3;
/// Songs a visit of the Mood DJ brings.
const MOOD_SONGS: usize = 3;

/// What the servers are asked, as data: `source.rs` carries it out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ask {
    /// What is heard with the song, else what sounds like it.
    Company,
    /// What sounds like it, nearest first.
    Sound,
    /// Songs of the artist of this name.
    Artist(String),
    /// Songs on a way by sound from it to the song of this id.
    Way(String),
    /// Nothing: no answer could fit.
    Nothing,
}

/// Which of the fitting songs are taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Take {
    /// Unheard and proven ones take turns, the first of the servers' order wins.
    Turns,
    /// The first ones of the servers' order.
    First,
    /// The one in the middle of the way.
    Middle,
}

/// Whether a guest may be by an artist it stands beside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Beside {
    Differs,
    Any,
}

pub(crate) struct Mode {
    pub(crate) ask: fn(&Wish) -> Ask,
    /// Why a song that passed the common rules may be a guest, on `day`.
    pub(super) why: fn(&Wish, &Song, i64) -> Option<Guest>,
    pub(super) beside: Beside,
    pub(crate) pick: Take,
    /// Songs one visit brings.
    pub(crate) block: usize,
}

const DISCOVER: Mode = Mode {
    ask: |_| Ask::Company,
    why: discovered,
    beside: Beside::Differs,
    pick: Take::Turns,
    block: 1,
};

const SIMILAR: Mode = Mode {
    ask: |_| Ask::Sound,
    why: |_, _, _| Some(Guest::Similar),
    beside: Beside::Differs,
    pick: Take::First,
    block: 1,
};

const SAME_ARTIST: Mode = Mode {
    ask: |wish| Ask::Artist(wish.like.artist.clone()),
    why: |wish, song, _| same_artist(&wish.like, song).then_some(Guest::SameArtist),
    beside: Beside::Any,
    pick: Take::First,
    block: 1,
};

const SAME_TIME: Mode = Mode {
    ask: |wish| match wish.like.year {
        Some(_) => Ask::Sound,
        None => Ask::Nothing,
    },
    why: |wish, song, _| {
        let apart = wish.like.year?.abs_diff(song.year?);
        (apart <= ERA_YEARS).then_some(Guest::SameTime)
    },
    beside: Beside::Differs,
    pick: Take::First,
    block: 1,
};

const BRIDGE: Mode = Mode {
    ask: |wish| Ask::Way(wish.after.id.clone()),
    why: |_, _, _| Some(Guest::Bridge),
    beside: Beside::Differs,
    pick: Take::Middle,
    block: 1,
};

const MOOD: Mode = Mode {
    ask: |_| Ask::Sound,
    why: |_, _, _| Some(Guest::Mood),
    beside: Beside::Differs,
    pick: Take::First,
    block: MOOD_SONGS,
};

/// The entry of `mode`.
pub(crate) fn of(mode: DjMode) -> &'static Mode {
    match mode {
        DjMode::Discover => &DISCOVER,
        DjMode::Similar => &SIMILAR,
        DjMode::SameArtist => &SAME_ARTIST,
        DjMode::SameTime => &SAME_TIME,
        DjMode::Bridge => &BRIDGE,
        DjMode::Mood => &MOOD,
    }
}

/// By the artists' ids where both songs have some: "Air feat. Beck" is by Air. Else by
/// the name shown.
fn same_artist(like: &Song, song: &Song) -> bool {
    let ids = |song: &Song| {
        let ids = song.artists.iter().map(|one| one.id.clone());
        ids.filter(|id| !id.is_empty()).collect::<Vec<_>>()
    };
    let (liked, theirs) = (ids(like), ids(song));
    if liked.is_empty() || theirs.is_empty() {
        return !song.artist.is_empty() && song.artist == like.artist;
    }

    theirs.iter().any(|id| liked.contains(id))
}

/// Never heard, not for long, or liked and known; none lately.
fn discovered(_: &Wish, song: &Song, day: i64) -> Option<Guest> {
    let last = song.played.as_deref().and_then(parse_day);
    if last.is_some_and(|last| day - last < LATELY_DAYS) {
        return None;
    }

    if song.play_count == 0 {
        return Some(Guest::NeverHeard);
    }
    if last.is_some_and(|last| day - last > LONG_AGO_DAYS) {
        return Some(Guest::LongAgo);
    }
    if song.starred || song.rating >= LOVED_STARS {
        return Some(Guest::Loved);
    }
    (song.play_count >= OFTEN_PLAYS).then_some(Guest::Often)
}
