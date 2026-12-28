//! ICY metadata, which a station puts between the audio every `interval` bytes:
//!
//! ```text
//!  [ interval audio bytes ][ L ][ L × 16 bytes "StreamTitle='…';" + zeros ][ audio … ]
//! ```

use std::mem;

/// The length byte counts in these.
const BLOCK: usize = 16;
const TITLE_KEY: &[u8] = b"StreamTitle='";
const TITLE_END: &[u8] = b"';";
/// Characters of a title at most.
const TITLE_MOST: usize = 512;

pub(crate) enum Part<'a> {
    Audio(&'a [u8]),
    /// The connection's first title, or one other than the one before; empty: the station
    /// names none.
    Title(String),
}

/// Where the next byte belongs.
enum Next {
    /// Audio, of which so many bytes are left.
    Audio(usize),
    Length,
    /// Metadata, of which so many bytes are left.
    Meta(usize),
}

/// Takes the metadata out of a stream that arrives in pieces of any size.
pub(crate) struct Icy {
    /// Audio bytes between two blocks; 0: the stream has none.
    interval: usize,
    next: Next,
    meta: Vec<u8>,
    title: Option<String>,
}

impl Icy {
    pub(crate) fn new(interval: usize) -> Icy {
        Icy {
            interval,
            next: Next::Audio(interval),
            meta: Vec::new(),
            title: None,
        }
    }

    pub(crate) fn feed(&mut self, mut chunk: &[u8], mut take: impl FnMut(Part)) {
        if self.interval == 0 {
            take(Part::Audio(chunk));
            return;
        }
        while !chunk.is_empty() {
            match self.next {
                Next::Audio(left) => {
                    let (audio, rest) = chunk.split_at(left.min(chunk.len()));
                    take(Part::Audio(audio));
                    chunk = rest;
                    self.next = match left - audio.len() {
                        0 => Next::Length,
                        left => Next::Audio(left),
                    };
                }
                Next::Length => {
                    let length = usize::from(chunk[0]) * BLOCK;
                    chunk = &chunk[1..];
                    self.next = match length {
                        0 => Next::Audio(self.interval),
                        length => Next::Meta(length),
                    };
                }
                Next::Meta(left) => {
                    let (meta, rest) = chunk.split_at(left.min(chunk.len()));
                    self.meta.extend_from_slice(meta);
                    chunk = rest;
                    if meta.len() < left {
                        self.next = Next::Meta(left - meta.len());
                        continue;
                    }
                    self.next = Next::Audio(self.interval);
                    self.read_meta(&mut take);
                }
            }
        }
    }

    fn read_meta(&mut self, take: &mut impl FnMut(Part)) {
        let meta = mem::take(&mut self.meta);
        let Some(title) = title(&meta) else {
            return;
        };
        if self.title.as_ref() != Some(&title) {
            self.title = Some(title.clone());
            take(Part::Title(title));
        }
    }
}

/// The title in a metadata block; it may hold apostrophes itself.
fn title(meta: &[u8]) -> Option<String> {
    let from = find(meta, TITLE_KEY)? + TITLE_KEY.len();
    let rest = &meta[from..];
    let end = find(rest, TITLE_END)
        .or_else(|| rest.iter().rposition(|&byte| byte == b'\''))
        .unwrap_or(rest.len());

    Some(text(&rest[..end], TITLE_MOST))
}

fn find(all: &[u8], part: &[u8]) -> Option<usize> {
    all.windows(part.len()).position(|window| window == part)
}

/// A station's text as UTF-8 or, where it is none, Latin-1; without control characters,
/// `most` characters at most.
pub(crate) fn text(bytes: &[u8], most: usize) -> String {
    let decoded = match std::str::from_utf8(bytes) {
        Ok(utf8) => utf8.to_string(),
        Err(_) => bytes.iter().map(|&byte| char::from(byte)).collect(),
    };
    let kept: String = decoded
        .chars()
        .filter(|c| !c.is_control())
        .take(most)
        .collect();

    kept.trim().to_string()
}
