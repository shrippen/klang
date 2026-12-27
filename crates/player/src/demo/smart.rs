//! The demo's smart playlists: rules worked out on its own songs.

use std::cmp::Ordering;
use std::sync::PoisonError;

use klang_navidrome::{Condition, Field, Match, Op, Order, Rules, SmartList, Song, Sort, Value};

use super::{Demo, MOST_PLAYED, PLAYLIST_LEN, fnv};
use crate::date::{parse_day, today};

impl Demo {
    /// A playlist's name and rules; a plain one has none.
    pub(crate) fn smart_list(&self, id: &str) -> Option<SmartList> {
        let (playlist, _) = self.playlist(id)?;
        let rules = self
            .rules_of(id)
            .or_else(|| (id == MOST_PLAYED).then(most_played));

        Some(SmartList {
            name: playlist.name,
            rules,
        })
    }

    pub(crate) fn create_smart(&self, name: &str, rules: &Rules) {
        let id = self.new_list(name);
        self.keep_rules(&id, rules);
    }

    /// `None` for a playlist that is unknown or has no rules.
    pub(crate) fn update_smart(&self, id: &str, name: &str, rules: &Rules) -> Option<()> {
        self.smart_list(id)?.rules?;
        self.keep_rules(id, rules);
        self.keep_name(id, name);

        Some(())
    }

    pub(super) fn rules_of(&self, id: &str) -> Option<Rules> {
        let rules = self.rules.lock().unwrap_or_else(PoisonError::into_inner);
        rules.get(id).cloned()
    }

    fn keep_rules(&self, id: &str, new: &Rules) {
        let mut rules = self.rules.lock().unwrap_or_else(PoisonError::into_inner);
        rules.insert(id.to_string(), new.clone());
    }

    /// The songs the rules take, in their order.
    pub(super) fn matching(&self, rules: &Rules) -> Vec<Song> {
        let today = today();
        let holds = |song: &Song| {
            let mut each = rules.conditions.iter().map(|one| takes(one, song, today));
            match rules.all {
                Match::All => each.all(|held| held),
                Match::Any => each.any(|held| held),
            }
        };
        let mut songs: Vec<Song> = self
            .tracks
            .iter()
            .map(|track| self.song_now(&track.song))
            .filter(|song| holds(song))
            .collect();

        songs.sort_by(|a, b| {
            let by = compare(rules.sort, a, b);
            let by = match rules.order {
                Order::Asc => by,
                Order::Desc => by.reverse(),
            };
            by.then_with(|| a.id.cmp(&b.id))
        });
        if let Some(limit) = rules.limit {
            songs.truncate(limit as usize);
        }

        songs
    }
}

/// The rules of the demo's own smart playlist.
fn most_played() -> Rules {
    Rules {
        conditions: vec![Condition {
            field: Field::PlayCount,
            op: Op::MoreThan,
            value: Value::Number(0),
            to: None,
        }],
        sort: Sort::PlayCount,
        order: Order::Desc,
        limit: Some(PLAYLIST_LEN as u32),
        ..Rules::default()
    }
}

/// Whether the song holds the condition. Every demo song counts as added just now.
fn takes(one: &Condition, song: &Song, today: i64) -> bool {
    match &one.value {
        Value::Text(wanted) => text_holds(one, wanted, song),
        Value::Number(wanted) => number_holds(one, *wanted, song, today),
        Value::Flag(wanted) => song.starred == *wanted,
    }
}

fn text_holds(one: &Condition, wanted: &str, song: &Song) -> bool {
    let found = match one.field {
        Field::Genre => song.genre.as_deref().unwrap_or_default(),
        Field::Artist => &song.artist,
        Field::Album => &song.album,
        _ => &song.title,
    };
    let (found, wanted) = (found.to_lowercase(), wanted.to_lowercase());

    match one.op {
        Op::Contains => found.contains(&wanted),
        Op::IsNot => found != wanted,
        _ => found == wanted,
    }
}

fn number_holds(one: &Condition, wanted: u32, song: &Song, today: i64) -> bool {
    let found = match one.field {
        Field::Year => song.year.unwrap_or_default(),
        Field::Bpm => song.bpm.unwrap_or_default(),
        Field::Stars => u32::from(song.rating),
        Field::PlayCount => song.play_count,
        Field::LastPlayed => return played_holds(one.op, wanted, song, today),
        _ => return true,
    };

    match one.op {
        Op::Range => (wanted..=one.to.unwrap_or(wanted)).contains(&found),
        Op::AtLeast => found >= wanted,
        // 0 stands for "not said".
        Op::AtMost => (1..=wanted).contains(&found),
        Op::MoreThan => found > wanted,
        _ => found < wanted,
    }
}

/// A song never played was not played in the last days.
fn played_holds(op: Op, days: u32, song: &Song, today: i64) -> bool {
    let day = song
        .played
        .as_deref()
        .and_then(|at| at.get(..10))
        .and_then(parse_day);
    let recent = day.is_some_and(|day| today - day <= i64::from(days));

    recent == (op == Op::InTheLast)
}

fn compare(sort: Sort, a: &Song, b: &Song) -> Ordering {
    match sort {
        Sort::Title => a.title.cmp(&b.title),
        Sort::Artist => a.artist.cmp(&b.artist),
        Sort::Album => a.album.cmp(&b.album),
        Sort::Year => a.year.cmp(&b.year),
        Sort::Random => fnv(&a.id).cmp(&fnv(&b.id)),
        Sort::PlayCount => a.play_count.cmp(&b.play_count),
        Sort::LastPlayed => a.played.cmp(&b.played),
        Sort::Added => a.id.cmp(&b.id),
        Sort::Stars => a.rating.cmp(&b.rating),
        Sort::Bpm => a.bpm.cmp(&b.bpm),
    }
}

#[cfg(test)]
mod tests;
