//! Which picture has which layer. Pure bookkeeping: `album.rs` holds the textures.

use std::collections::{BTreeMap, BTreeSet};

use crate::picture::{IDS, Refused};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Colour,
    Ink,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// `fine`: where its fine copy is, for one of those kept sharp.
    Colour {
        small: u32,
        fine: Option<u32>,
    },
    Ink {
        layer: u32,
    },
}

impl Held {
    fn sort(self) -> Sort {
        match self {
            Self::Colour { .. } => Sort::Colour,
            Self::Ink { .. } => Sort::Ink,
        }
    }
}

/// The layers of one texture, at most `most`.
pub struct Layers {
    most: u32,
    free: BTreeSet<u32>,
    /// One above the highest ever taken: how many the texture needs.
    high: u32,
}

impl Layers {
    fn new(most: u32) -> Self {
        Self {
            most,
            free: BTreeSet::new(),
            high: 0,
        }
    }

    fn take(&mut self) -> Option<u32> {
        if let Some(layer) = self.free.pop_first() {
            return Some(layer);
        }
        (self.high < self.most).then(|| {
            self.high += 1;
            self.high - 1
        })
    }

    fn give(&mut self, layer: u32) {
        self.free.insert(layer);
    }

    pub fn high(&self) -> u32 {
        self.high
    }
}

/// A fine copy that changed its layer (`to`) or lost it (None).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    pub id: u32,
    pub from: u32,
    pub to: Option<u32>,
}

pub struct Places {
    held: BTreeMap<u32, Held>,
    small: Layers,
    ink: Layers,
    /// Whose fine copy lies in each fine layer.
    fine: Vec<Option<u32>>,
    /// The ids seen close, nearest first, each once.
    close: Vec<u32>,
}

impl Places {
    pub fn new(small: u32, ink: u32) -> Self {
        Self {
            held: BTreeMap::new(),
            small: Layers::new(small),
            ink: Layers::new(ink),
            fine: Vec::new(),
            close: Vec::new(),
        }
    }

    pub fn held(&self, id: u32) -> Option<Held> {
        self.held.get(&id).copied()
    }

    pub fn small(&self) -> &Layers {
        &self.small
    }

    pub fn ink(&self) -> &Layers {
        &self.ink
    }

    /// Fine layers in use: up to the last one taken.
    pub fn fine_high(&self) -> u32 {
        let last = self.fine.iter().rposition(Option::is_some);
        last.map_or(0, |at| at as u32 + 1)
    }

    /// Room for `id`, with a fine copy if there is one of `count` to be had. Also says whose
    /// fine copy had to go for it.
    pub fn admit(
        &mut self,
        id: u32,
        sort: Sort,
        count: u32,
    ) -> Result<(Held, Option<u32>), Refused> {
        if id >= IDS {
            return Err(Refused::BadId);
        }
        let held = match self.held(id) {
            Some(held) if held.sort() == sort => held,
            _ => self.fresh(id, sort)?,
        };
        let Held::Colour { small, fine: None } = held else {
            return Ok((held, None));
        };
        let (fine, gone) = self.sharpen(id, count);
        let held = Held::Colour { small, fine };
        self.held.insert(id, held);
        Ok((held, gone))
    }

    /// New layers for `id`; what it had of the other sort goes, but only if this works.
    fn fresh(&mut self, id: u32, sort: Sort) -> Result<Held, Refused> {
        let held = match sort {
            Sort::Colour => {
                let small = self.small.take().ok_or(Refused::Full)?;
                Held::Colour { small, fine: None }
            }
            Sort::Ink => {
                let layer = self.ink.take().ok_or(Refused::Full)?;
                Held::Ink { layer }
            }
        };
        self.forget(id);
        self.held.insert(id, held);
        Ok(held)
    }

    /// A fine layer for `id`: a free one, or, when it is close, one of a picture that is not.
    fn sharpen(&mut self, id: u32, count: u32) -> (Option<u32>, Option<u32>) {
        // Fewer than before are only taken away by `shrink`, which tells whose.
        let count = count as usize;
        if self.fine.len() < count {
            self.fine.resize(count, None);
        }
        let near = &self.close[..self.close.len().min(count)];
        let layers = &self.fine[..count];
        let free = layers.iter().position(Option::is_none);
        let spared = || {
            near.contains(&id).then_some(())?;
            layers
                .iter()
                .position(|of| of.is_some_and(|other| !near.contains(&other)))
        };
        let Some(at) = free.or_else(spared) else {
            return (None, None);
        };
        let gone = self.fine[at].replace(id);
        if let Some(Held::Colour { fine, .. }) = gone.and_then(|g| self.held.get_mut(&g)) {
            *fine = None;
        }
        (Some(at as u32), gone)
    }

    /// The ids that hold letters.
    pub fn letters(&self) -> Vec<u32> {
        let ink = self
            .held
            .iter()
            .filter(|(_, held)| held.sort() == Sort::Ink);
        ink.map(|(&id, _)| id).collect()
    }

    pub fn forget(&mut self, id: u32) {
        match self.held.remove(&id) {
            Some(Held::Colour { small, fine }) => {
                self.small.give(small);
                if let Some(of) = fine.and_then(|at| self.fine.get_mut(at as usize)) {
                    *of = None;
                }
            }
            Some(Held::Ink { layer }) => self.ink.give(layer),
            None => {}
        }
    }

    pub fn see(&mut self, close: &[u32]) {
        if self.close == close {
            return;
        }
        let mut seen = BTreeSet::new();
        self.close = close
            .iter()
            .copied()
            .filter(|id| seen.insert(*id))
            .collect();
    }

    /// Keeps only `count` fine layers, those of the close pictures first. Lists every holder
    /// if there were more.
    pub fn shrink(&mut self, count: u32) -> Vec<Moved> {
        if self.fine.len() <= count as usize {
            return Vec::new();
        }
        let rank = |id: &u32| {
            self.close
                .iter()
                .position(|c| c == id)
                .unwrap_or(usize::MAX)
        };
        let mut holders: Vec<(u32, u32)> = (0..)
            .zip(&self.fine)
            .filter_map(|(at, of)| of.map(|id| (id, at)))
            .collect();
        holders.sort_by_key(|(id, _)| rank(id));

        self.fine = vec![None; count as usize];
        let mut moved = Vec::new();
        for (place, (id, from)) in holders.into_iter().enumerate() {
            let to = (place < count as usize).then_some(place as u32);
            if let Some(to) = to {
                self.fine[to as usize] = Some(id);
            }
            if let Some(Held::Colour { fine, .. }) = self.held.get_mut(&id) {
                *fine = to;
            }
            moved.push(Moved { id, from, to });
        }
        moved
    }

    /// Close pictures the app is to hand in (again): not there, or without a fine copy.
    pub fn wanted(&self, count: u32) -> Vec<u32> {
        let near = self.close.iter().take(count as usize).copied();
        near.filter(|&id| {
            let sharp = matches!(
                self.held(id),
                Some(Held::Colour { fine: Some(_), .. } | Held::Ink { .. })
            );
            id < IDS && !sharp
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fine(places: &Places, id: u32) -> Option<u32> {
        match places.held(id) {
            Some(Held::Colour { fine, .. }) => fine,
            _ => None,
        }
    }

    #[test]
    fn the_close_get_the_fine_layers() {
        let mut places = Places::new(8, 2);
        for id in 0..4 {
            places.admit(id, Sort::Colour, 2).expect("room");
        }
        assert_eq!(
            [0, 1, 2].map(|id| fine(&places, id)),
            [Some(0), Some(1), None]
        );

        places.see(&[3, 1, 3, 2]);
        assert_eq!(places.wanted(2), [3]);
        let (_, gone) = places.admit(3, Sort::Colour, 2).expect("room");
        assert_eq!((gone, fine(&places, 3)), (Some(0), Some(0)));
        // Not among the nearest two: it takes nothing from them.
        let (_, gone) = places.admit(2, Sort::Colour, 2).expect("room");
        assert_eq!((gone, fine(&places, 2)), (None, None));

        let moved = places.shrink(1);
        assert_eq!((fine(&places, 3), fine(&places, 1)), (Some(0), None));
        assert_eq!(moved.len(), 2);
    }

    /// The quality fell and a picture comes before the next frame: nobody loses a layer
    /// unseen.
    #[test]
    fn a_picture_after_a_plainer_quality() {
        let mut places = Places::new(8, 2);
        for id in 0..3 {
            places.admit(id, Sort::Colour, 3).expect("room");
        }
        places.admit(3, Sort::Colour, 1).expect("room");
        assert_eq!([2, 3].map(|id| fine(&places, id)), [Some(2), None]);
        let moved = places.shrink(1);
        assert_eq!(moved.len(), 3);
        assert_eq!([0, 2].map(|id| fine(&places, id)), [Some(0), None]);
    }

    #[test]
    fn layers_run_out_and_come_back() {
        let mut places = Places::new(2, 1);
        for id in [5, 6] {
            places.admit(id, Sort::Colour, 0).expect("room");
        }
        assert_eq!(places.admit(7, Sort::Colour, 0), Err(Refused::Full));
        places.admit(5, Sort::Ink, 0).expect("room");
        places.admit(7, Sort::Colour, 0).expect("the layer 5 left");
        // A refused change leaves what was there.
        assert_eq!(places.admit(6, Sort::Ink, 0), Err(Refused::Full));
        assert!(matches!(places.held(6), Some(Held::Colour { .. })));
        assert_eq!(places.admit(IDS, Sort::Ink, 0), Err(Refused::BadId));
        assert_eq!(places.small().high(), 2);
    }
}
