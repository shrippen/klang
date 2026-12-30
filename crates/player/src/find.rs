//! Search over names, as somebody types them: half words, any order, one or two typos,
//! umlauts and accents as they come. Pure: no server, no file.
//!
//! ```text
//!   item: title │ artist │ album ──words──▶ one vocabulary + each item's word numbers
//!   typed: "elise fur" ──▶ per typed word: a class for every word of the vocabulary
//!                      ──▶ per item: the best class of each typed word; all must have one
//! ```

use std::collections::HashMap;

use klang_radiobrowser::{searched, words};

/// Fields an item is found by, the name first.
pub(crate) const FIELDS: usize = 3;

/// How well a typed word fits a word of a name; smaller is better, 0 is not at all.
const NONE: u8 = 0;
const EXACT: u8 = 1;
const START: u8 = 2;
const PART: u8 = 3;
const TYPO: u8 = 4;

/// Shorter typed words are not looked for inside a word: "an" is in half of all.
const PART_FROM: usize = 3;
/// Typed words up to this length must be spelled right.
const NO_TYPO_UP_TO: usize = 3;
/// Typed words up to this length may have one typo, longer ones two.
const ONE_TYPO_UP_TO: usize = 7;
/// Typed words beyond this many are not looked at.
const MOST_WORDS: usize = 8;
/// Threads that share the vocabulary, and the words from which a second one is worth it.
const MOST_THREADS: usize = 4;
const ONE_THREAD: usize = 8192;
/// A token is the word's number and the field it stands in.
const FIELD_BITS: u32 = 2;

/// How an item fits, ordered best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Score {
    /// The worst class among the typed words: anything with a typo stands behind.
    worst: u8,
    /// False: the name is exactly what was typed.
    partly: bool,
    /// Classes and fields summed: the name counts before artist and album.
    sum: u16,
    /// Words of the name: the shorter one is meant more likely.
    length: u16,
}

impl Score {
    /// Only a typo away in at least one word.
    pub(crate) fn guessed(self) -> bool {
        self.worst == TYPO
    }
}

/// What was typed, ready to compare.
pub(crate) struct Query(Vec<Typed>);

/// One typed word: folded, and with its umlauts written out where it has any.
struct Typed(Vec<Vec<char>>);

impl Query {
    /// None: nothing to look for.
    pub(crate) fn new(text: &str) -> Option<Query> {
        let text = plain(text);
        let spelled = text.split_whitespace().flat_map(|part| {
            let folded = words(part);
            let written = searched(part);
            // "für" is `fur fuer`: the second half belongs to the same words.
            let written = words(&written).split_off(folded.len());
            let mut written = written.into_iter();
            folded.into_iter().map(move |word| {
                let mut forms = vec![word.chars().collect::<Vec<char>>()];
                forms.extend(written.next().map(|other| other.chars().collect()));
                Typed(forms)
            })
        });
        let typed: Vec<Typed> = spelled.take(MOST_WORDS).collect();

        (!typed.is_empty()).then_some(Query(typed))
    }
}

/// Without apostrophes: "dont" finds "Don't".
fn plain(text: &str) -> String {
    text.replace(['\'', '’'], "")
}

/// One word of the vocabulary: where it lies in `Vocabulary`.
struct Word {
    /// Where it ends in `text` and `chars`.
    text_end: u32,
    chars_end: u32,
    /// The letters it has, to rule it out quickly.
    letters: u64,
}

/// Every word of every name once, in one piece: read through for each letter typed.
#[derive(Default)]
struct Vocabulary {
    words: Vec<Word>,
    text: String,
    chars: Vec<char>,
}

impl Vocabulary {
    /// The new word's number.
    fn add(&mut self, word: &str) -> u32 {
        let start = self.chars.len();
        self.chars.extend(word.chars());
        self.text.push_str(word);
        self.words.push(Word {
            text_end: self.text.len() as u32,
            chars_end: self.chars.len() as u32,
            letters: letters(&self.chars[start..]),
        });

        self.words.len() as u32 - 1
    }

    /// The classes of the words from `first` on for one typed word, into `classes`.
    fn class_from(&self, first: usize, typed: &Forms, classes: &mut [u8]) {
        let before = first.checked_sub(1).map(|at| &self.words[at]);
        let mut text = before.map_or(0, |word| word.text_end as usize);
        let mut chars = before.map_or(0, |word| word.chars_end as usize);
        let mut rows = Rows::default();
        for (word, out) in self.words[first..].iter().zip(classes) {
            let ends = (word.text_end as usize, word.chars_end as usize);
            let spelled = Spelled {
                text: &self.text[text..ends.0],
                chars: &self.chars[chars..ends.1],
                letters: word.letters,
            };
            (text, chars) = ends;
            let fits = typed.iter().map(|form| class(form, &spelled, &mut rows));
            *out = fits.filter(|class| *class != NONE).min().unwrap_or(NONE);
        }
    }
}

/// A word of the vocabulary, or one form of a typed word.
struct Spelled<'a> {
    text: &'a str,
    chars: &'a [char],
    letters: u64,
}

/// The forms of one typed word.
type Forms<'a> = [Spelled<'a>];

fn letters(chars: &[char]) -> u64 {
    chars
        .iter()
        .fold(0, |mask, c| mask | 1 << (u32::from(*c) % u64::BITS))
}

struct Item {
    /// Where its tokens end in `Index::tokens`.
    end: u32,
    name_words: u16,
}

/// The names of many items, ready to search.
pub(crate) struct Index {
    vocabulary: Vocabulary,
    tokens: Vec<u32>,
    items: Vec<Item>,
}

impl Index {
    /// Each item by its fields, the name first; an empty one is none.
    pub(crate) fn new<S: AsRef<str>>(items: impl IntoIterator<Item = [S; FIELDS]>) -> Index {
        let mut index = Index {
            vocabulary: Vocabulary::default(),
            tokens: Vec::new(),
            items: Vec::new(),
        };
        let mut numbers: HashMap<String, u32> = HashMap::new();
        for fields in items {
            index.add(&fields, &mut numbers);
        }
        index.tokens.shrink_to_fit();

        index
    }

    fn add<S: AsRef<str>>(&mut self, fields: &[S; FIELDS], numbers: &mut HashMap<String, u32>) {
        let mut name_words = 0;
        for (field, text) in fields.iter().enumerate() {
            let text = plain(text.as_ref());
            if field == 0 {
                name_words = words(&text).len() as u16;
            }
            for word in words(&searched(&text)) {
                let number = *numbers
                    .entry(word)
                    .or_insert_with_key(|word| self.vocabulary.add(word));
                self.tokens.push(number << FIELD_BITS | field as u32);
            }
        }
        let end = self.tokens.len() as u32;
        self.items.push(Item { end, name_words });
    }

    /// The items that fit every typed word, best first, up to `most`: each with its place
    /// in what was given to `new`.
    pub(crate) fn search(&self, query: &Query, most: usize) -> Vec<(Score, usize)> {
        let classes: Vec<Vec<u8>> = query.0.iter().map(|typed| self.classes(typed)).collect();
        let mut hits = Vec::new();
        let mut start = 0;
        for (place, item) in self.items.iter().enumerate() {
            let tokens = &self.tokens[start..item.end as usize];
            start = item.end as usize;
            if let Some(score) = score(&classes, tokens, item.name_words) {
                hits.push((score, place));
            }
        }

        if most < hits.len() {
            hits.select_nth_unstable(most);
            hits.truncate(most);
        }
        hits.sort_unstable();

        hits
    }

    /// What it holds in memory, for measuring.
    #[cfg(test)]
    pub(crate) fn bytes(&self) -> usize {
        let words = &self.vocabulary;
        words.words.len() * size_of::<Word>()
            + words.text.len()
            + words.chars.len() * size_of::<char>()
            + self.tokens.len() * size_of::<u32>()
            + self.items.len() * size_of::<Item>()
    }

    /// The class of every word of the vocabulary for one typed word, on several cores:
    /// this is what takes the time of a letter typed.
    fn classes(&self, typed: &Typed) -> Vec<u8> {
        let texts: Vec<String> = typed.0.iter().map(|form| form.iter().collect()).collect();
        let forms = typed.0.iter().zip(&texts).map(|(chars, text)| Spelled {
            text,
            chars,
            letters: letters(chars),
        });
        let forms: Vec<Spelled> = forms.collect();

        let mut classes = vec![NONE; self.vocabulary.words.len()];
        let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
        let share = classes
            .len()
            .div_ceil(cores.min(MOST_THREADS))
            .max(ONE_THREAD);
        std::thread::scope(|scope| {
            let mut shares = classes.chunks_mut(share).enumerate();
            let own = shares.next();
            for (nth, chunk) in shares {
                let forms = &forms;
                scope.spawn(move || self.vocabulary.class_from(nth * share, forms, chunk));
            }
            if let Some((_, chunk)) = own {
                self.vocabulary.class_from(0, &forms, chunk);
            }
        });

        classes
    }
}

/// How an item with these tokens fits; none if a typed word is nowhere in it.
fn score(classes: &[Vec<u8>], tokens: &[u32], name_words: u16) -> Option<Score> {
    let mut score = Score {
        worst: EXACT,
        partly: usize::from(name_words) != classes.len(),
        sum: 0,
        length: name_words,
    };
    for of_word in classes {
        let fits = tokens.iter().filter_map(|token| {
            let class = of_word[(token >> FIELD_BITS) as usize];
            let field = (token & ((1 << FIELD_BITS) - 1)) as u8;
            (class != NONE).then_some((class, field))
        });
        let (class, field) = fits.min()?;
        score.worst = score.worst.max(class);
        score.partly |= class != EXACT || field != 0;
        score.sum += u16::from(class << FIELD_BITS | field);
    }

    Some(score)
}

fn class(typed: &Spelled, word: &Spelled, rows: &mut Rows) -> u8 {
    let typos = typos(typed.chars.len());
    // Each typo explains at most one letter the word does not have.
    let missing = (typed.letters & !word.letters).count_ones() as usize;
    if missing > typos {
        return NONE;
    }
    if missing == 0 {
        if word.text == typed.text {
            return EXACT;
        }
        if word.text.starts_with(typed.text) {
            return START;
        }
        if typed.chars.len() >= PART_FROM && word.text.contains(typed.text) {
            return PART;
        }
    }
    if typos == 0 || word.chars.len() + typos < typed.chars.len() {
        return NONE;
    }
    match rows.near(typed.chars, word.chars, typos) {
        true => TYPO,
        false => NONE,
    }
}

/// How many typos a typed word of this length may have.
fn typos(length: usize) -> usize {
    match length {
        n if n <= NO_TYPO_UP_TO => 0,
        n if n <= ONE_TYPO_UP_TO => 1,
        _ => 2,
    }
}

/// The rows of an edit distance, kept to be used again. A swap of neighbours is one edit.
#[derive(Default)]
struct Rows([Vec<usize>; 3]);

impl Rows {
    /// Whether `typed` is within `typos` edits of `word`, or of a start of it that is at
    /// least as long: "nebelhrn" of "nebelhorn", "nbel" of "nebelhorn".
    fn near(&mut self, typed: &[char], word: &[char], typos: usize) -> bool {
        let reach = word.len().min(typed.len() + typos);
        let [before, last, row] = &mut self.0;
        last.clear();
        last.extend(0..=reach);
        before.clear();
        before.resize(reach + 1, 0);
        for (i, &t) in typed.iter().enumerate() {
            row.clear();
            row.push(i + 1);
            for (j, &w) in word[..reach].iter().enumerate() {
                let mut edits = (last[j] + usize::from(t != w))
                    .min(last[j + 1] + 1)
                    .min(row[j] + 1);
                if i > 0 && j > 0 && t == word[j - 1] && typed[i - 1] == w {
                    edits = edits.min(before[j - 1] + 1);
                }
                row.push(edits);
            }
            // Every way further goes through this row or the one before.
            if row.iter().chain(last.iter()).all(|&edits| edits > typos) {
                return false;
            }
            std::mem::swap(before, last);
            std::mem::swap(last, row);
        }

        let whole = reach == word.len() && last[reach] <= typos;
        let start = last.iter().skip(typed.len()).any(|&edits| edits <= typos);
        whole || start
    }
}

#[cfg(test)]
mod tests;
