//! The bytes a decoder needs before it can join a connection in the middle: Ogg's header
//! pages (anew with every title), FLAC's metadata, a WAV's header. MP3 and AAC need none.
//!
//! ```text
//!  connection: [head|audio pages ………][head|audio ………]      Ogg: one head per title
//!  join here:                                 ▲             gets the second head, then
//!                                                           the next whole page
//! ```

use std::sync::Arc;

/// A head longer than this is none klang keeps.
const HEAD_MOST: usize = 256 * 1024;
const OGG: &[u8] = b"OggS";
/// Bytes of an Ogg page before its segment table.
const PAGE_FIXED: usize = 27;
/// The flag of a title's first page.
const BEGINS: u8 = 0x02;
/// The granule position of a page that ends no packet.
const NO_GRANULE: u64 = u64::MAX;
const FLAC: &[u8] = b"fLaC";
/// The bit of a FLAC metadata block's header that marks the last one.
const LAST_BLOCK: u8 = 0x80;
const WAV: &[u8] = b"RIFF";
/// Where the chunks of a WAV begin, and where `fmt ` has its block size.
const CHUNKS_AT: usize = 12;
const BLOCK_AT: usize = 12;

/// A head, and where on the tape it begins.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Head {
    pub(super) at: u64,
    pub(super) bytes: Arc<Vec<u8>>,
    /// Where a reader may join behind it.
    pub(super) join: Join,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Join {
    /// At the next page.
    Page,
    /// At a whole frame of so many bytes, counted from the head's end.
    Frame(u64),
    Anywhere,
}

impl Head {
    /// Bytes of memory it takes.
    pub(super) fn cost(&self) -> u64 {
        (size_of::<Head>() + self.bytes.len()) as u64
    }

    pub(super) fn end(&self) -> u64 {
        self.at + self.bytes.len() as u64
    }
}

/// Finds the heads of one connection while its bytes come in.
#[derive(Debug)]
pub(super) enum Scan {
    /// The first bytes have not said what it is.
    Unknown(Vec<u8>),
    Ogg(Pages),
    /// One head at the start of the connection, still being gathered.
    Once(Vec<u8>),
    /// Nothing more to find.
    Done,
}

#[derive(Debug, Default)]
pub(super) struct Pages {
    /// Where on the tape `buf` begins.
    at: u64,
    buf: Vec<u8>,
    /// The head being gathered.
    head: Option<(u64, Vec<u8>)>,
}

impl Scan {
    pub(super) fn new() -> Scan {
        Scan::Unknown(Vec::new())
    }

    /// The next bytes of the connection, which begins at `start` on the tape; the heads
    /// they complete.
    pub(super) fn feed(&mut self, start: u64, bytes: &[u8]) -> Vec<Head> {
        match self {
            Scan::Unknown(first) => {
                first.extend_from_slice(bytes);
                if first.len() < FLAC.len() {
                    return Vec::new();
                }
                let first = std::mem::take(first);
                *self = Scan::of(start, &first);
                self.feed(start, &first)
            }
            Scan::Ogg(pages) => pages.feed(bytes),
            Scan::Once(all) => {
                all.extend_from_slice(bytes);
                let Some((length, join)) = whole_head(all) else {
                    if all.len() > HEAD_MOST {
                        *self = Scan::Done;
                    }
                    return Vec::new();
                };
                let mut head = std::mem::take(all);
                head.truncate(length);
                *self = Scan::Done;
                vec![Head {
                    at: start,
                    bytes: Arc::new(head),
                    join,
                }]
            }
            Scan::Done => Vec::new(),
        }
    }

    fn of(start: u64, first: &[u8]) -> Scan {
        if first.starts_with(OGG) {
            return Scan::Ogg(Pages {
                at: start,
                ..Pages::default()
            });
        }
        if first.starts_with(FLAC) || first.starts_with(WAV) {
            return Scan::Once(Vec::new());
        }
        Scan::Done
    }
}

/// The length of the FLAC or WAV head at the start of `bytes`, once it is all there.
fn whole_head(bytes: &[u8]) -> Option<(usize, Join)> {
    if bytes.starts_with(FLAC) {
        let mut at = FLAC.len();
        loop {
            let block = bytes.get(at..at + 4)?;
            let length = u32::from_be_bytes([0, block[1], block[2], block[3]]) as usize;
            at += 4 + length;
            if block[0] & LAST_BLOCK != 0 {
                return (bytes.len() >= at).then_some((at, Join::Anywhere));
            }
        }
    }

    let mut at = CHUNKS_AT;
    let mut frame = 1;
    loop {
        let chunk = bytes.get(at..at + 8)?;
        let length = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as usize;
        at += 8;
        if &chunk[..4] == b"data" {
            return Some((at, Join::Frame(frame)));
        }
        if &chunk[..4] == b"fmt " {
            let block = bytes.get(at + BLOCK_AT..at + BLOCK_AT + 2)?;
            frame = u64::from(u16::from_le_bytes([block[0], block[1]])).max(1);
        }
        // Chunks are padded to an even length.
        at = at.checked_add(length + length % 2)?;
    }
}

impl Pages {
    fn feed(&mut self, bytes: &[u8]) -> Vec<Head> {
        self.buf.extend_from_slice(bytes);
        let mut found = Vec::new();
        let mut used = 0;
        loop {
            let rest = &self.buf[used..];
            // Junk between two pages: on to the next one.
            if rest.len() >= OGG.len() && !rest.starts_with(OGG) {
                used += next_page(rest).unwrap_or(rest.len() - OGG.len() + 1);
                continue;
            }
            let Some(length) = page_length(rest) else {
                break;
            };
            let page = &self.buf[used..used + length];
            let at = self.at + used as u64;
            found.extend(Pages::page(&mut self.head, at, page));
            used += length;
        }
        self.buf.drain(..used);
        self.at += used as u64;
        found
    }

    /// Gathers the pages of a title up to its first page of audio.
    fn page(head: &mut Option<(u64, Vec<u8>)>, at: u64, page: &[u8]) -> Option<Head> {
        let begins = page[5] & BEGINS != 0;
        let granule = u64::from_le_bytes(page[6..14].try_into().unwrap_or_default());
        if begins && head.is_none() {
            *head = Some((at, Vec::new()));
        }
        let (_, gathered) = head.as_mut()?;
        if granule == 0 || granule == NO_GRANULE {
            gathered.extend_from_slice(page);
            if gathered.len() > HEAD_MOST {
                *head = None;
            }
            return None;
        }
        let (at, bytes) = head.take()?;
        Some(Head {
            at,
            bytes: Arc::new(bytes),
            join: Join::Page,
        })
    }
}

/// The whole page at the start of `bytes`, once it is all there.
fn page_length(bytes: &[u8]) -> Option<usize> {
    let segments = usize::from(*bytes.get(PAGE_FIXED - 1)?);
    let table = bytes.get(PAGE_FIXED..PAGE_FIXED + segments)?;
    let body: usize = table.iter().map(|&length| usize::from(length)).sum();
    let length = PAGE_FIXED + segments + body;

    (bytes.len() >= length).then_some(length)
}

/// Where the next page begins in `bytes`.
pub(super) fn next_page(bytes: &[u8]) -> Option<usize> {
    bytes.windows(OGG.len()).position(|window| window == OGG)
}
