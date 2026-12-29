//! The ride's pictures on their way to the stage. Preparing one takes milliseconds, so it
//! is done on a thread of Qt's pool; the render thread only takes what is done.
//!
//! ```text
//!  order(id) ──► Order ──(pool: fill)──► post ──arrived()──► stage
//!                 a later order of the same id makes this one worthless
//! ```

use std::collections::HashMap;
use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use klang_buehne::picture::Picture;

/// What the pool's threads share with the item.
#[derive(Default)]
struct Post {
    /// The number of the last order for each id.
    last: HashMap<u32, u64>,
    /// Orders not yet filled or given up.
    open: u32,
    ready: Vec<(u32, Picture)>,
}

fn lock(post: &Mutex<Post>) -> MutexGuard<'_, Post> {
    post.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One picture to prepare, on any thread.
pub(crate) struct Order {
    post: Arc<Mutex<Post>>,
    id: u32,
    number: u64,
}

impl Order {
    fn stale(&self, post: &Post) -> bool {
        post.last.get(&self.id) != Some(&self.number)
    }

    /// Posts a picture prepared already, unless a later order came.
    pub(crate) fn post(self, picture: Picture) {
        self.give(Some(picture));
    }

    /// Prepares the picture of words from their coverage, a byte a pixel.
    pub(crate) fn ink(self, width: u32, height: u32, coverage: &[u8]) {
        if !self.stale(&lock(&self.post)) {
            self.give(Picture::ink(width, height, coverage));
        }
    }

    fn give(&self, picture: Option<Picture>) {
        let mut post = lock(&self.post);
        if !self.stale(&post) {
            post.ready.extend(picture.map(|p| (self.id, p)));
        }
    }

    /// Prepares the picture from straight RGBA and posts it, unless a later order came.
    pub(crate) fn fill(self, width: u32, height: u32, rgba: &[u8]) {
        if self.stale(&lock(&self.post)) {
            return;
        }
        self.give(Picture::colour(width, height, rgba));
    }
}

impl Drop for Order {
    fn drop(&mut self) {
        lock(&self.post).open -= 1;
    }
}

#[derive(Default)]
pub(crate) struct Pictures {
    post: Arc<Mutex<Post>>,
    /// The last of each id, for a stage that asks again.
    kept: HashMap<u32, Picture>,
}

impl Pictures {
    pub(crate) fn order(&mut self, id: u32) -> Order {
        let mut post = lock(&self.post);
        post.open += 1;
        post.ready.retain(|(other, _)| *other != id);
        let number = post.last.entry(id).or_default();
        *number += 1;
        Order {
            post: Arc::clone(&self.post),
            id,
            number: *number,
        }
    }

    /// Drops every picture but those of `stay`, kept, waiting or still being prepared.
    pub(crate) fn forget_all_but(&mut self, stay: &[u32]) {
        self.kept.retain(|id, _| stay.contains(id));

        let mut post = lock(&self.post);
        post.ready.retain(|(id, _)| stay.contains(id));
        // A later number makes an open order worthless.
        for (id, number) in &mut post.last {
            if !stay.contains(id) {
                *number += 1;
            }
        }
    }

    /// A picture is still to come or to be taken: look again.
    pub(crate) fn coming(&self) -> bool {
        let post = lock(&self.post);
        post.open > 0 || !post.ready.is_empty()
    }

    /// What was prepared since the last call.
    pub(crate) fn arrived(&mut self) -> Vec<(u32, Picture)> {
        let ready = mem::take(&mut lock(&self.post).ready);
        for (id, picture) in &ready {
            self.kept.insert(*id, picture.clone());
        }
        ready
    }

    /// Those of `wanted` that were here before: a new device has lost them.
    pub(crate) fn again(&self, wanted: &[u32]) -> Vec<(u32, Picture)> {
        let kept = |id: &u32| Some((*id, self.kept.get(id)?.clone()));
        wanted.iter().filter_map(kept).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIXEL: [u8; 4] = [9; 4];

    fn ids(pictures: Vec<(u32, Picture)>) -> Vec<u32> {
        pictures.into_iter().map(|(id, _)| id).collect()
    }

    #[test]
    fn a_picture_comes_from_another_thread() {
        let mut pictures = Pictures::default();
        assert!(!pictures.coming());
        let order = pictures.order(2);
        assert!(pictures.coming() && pictures.arrived().is_empty());

        std::thread::spawn(move || order.fill(1, 1, &PIXEL))
            .join()
            .unwrap();
        assert!(pictures.coming(), "nobody has taken it");
        assert_eq!(ids(pictures.arrived()), [2]);
        assert!(!pictures.coming() && pictures.arrived().is_empty());
    }

    #[test]
    fn a_picture_of_a_song_left_is_dropped() {
        let mut pictures = Pictures::default();
        // Overtaken while still being prepared.
        let (old, new) = (pictures.order(2), pictures.order(2));
        old.fill(1, 1, &PIXEL);
        assert!(pictures.arrived().is_empty() && pictures.coming());
        new.fill(1, 1, &PIXEL);
        assert_eq!(ids(pictures.arrived()), [2]);

        // Overtaken after it was done, before it was taken.
        pictures.order(2).fill(1, 1, &PIXEL);
        let newer = pictures.order(2);
        assert!(pictures.arrived().is_empty());
        drop(newer);
        assert!(!pictures.coming(), "an order given up");
    }

    #[test]
    fn what_is_forgotten_neither_arrives_nor_is_kept() {
        let mut pictures = Pictures::default();
        pictures.order(0).fill(1, 1, &PIXEL);
        pictures.order(8).fill(1, 1, &PIXEL);
        pictures.arrived();
        pictures.order(9).fill(1, 1, &PIXEL);
        let late = pictures.order(10);

        pictures.forget_all_but(&[0]);
        late.fill(1, 1, &PIXEL);

        assert!(pictures.arrived().is_empty() && !pictures.coming());
        assert_eq!(ids(pictures.again(&[0, 8, 9, 10])), [0]);
    }

    #[test]
    fn a_stage_that_asks_gets_what_was_taken_before() {
        let mut pictures = Pictures::default();
        pictures.order(0).fill(1, 1, &PIXEL);
        pictures.order(2).fill(1, 1, &PIXEL);
        pictures.arrived();
        assert_eq!(ids(pictures.again(&[2, 1])), [2]);
    }
}
