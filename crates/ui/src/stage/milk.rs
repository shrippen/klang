//! Milkdrop on Qt's device: one `Show` for all its items, each with a target of its own.
//! While one of them plays, the largest seen leads: it says what is heard and the show draws
//! its size; the others copy its picture. All paused, whichever Qt draws moves the one
//! picture on, in the largest target, and hands the newest to all. All items say the same;
//! the one that drew has the others drawn when that changes. A mute item (another of the
//! window chooses) only shows the picture. And what `milkdrop_item.cpp` calls.
//!
//! ```text
//!  Dancer (item's) ──told──► Milk: Dance ──load──► Show ──draws──► leader's Target
//!                                                                   └─copy─► other Targets
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use klang_buehne::gpu::Gpu;
use klang_buehne::stage::FORMAT;
use klang_buehne::wgpu;
use klang_milkdrop::{Change, Damping, Setup, Show, State};

use super::dance::{Command, Dance, Status, Told, heard};
use super::made::{Engine, Slot};
use super::pace::{Pacer, fps};
use super::target::Target;
use super::{Device, Drawn, Utf8};

#[cfg(test)]
pub(crate) mod measure;
#[cfg(test)]
mod tests;

/// An item not drawn for this long no longer leads.
const LEADS: Duration = Duration::from_millis(500);
/// Until the next look whether the folder is looked through.
const LOOK_MS: u32 = 30;
/// While the picture moves it is looked at this often, to tell a black preset.
const LOOK_EVERY: Duration = Duration::from_millis(250);
/// Rates this near are the same to a preset: a screen's rate as told wobbles (59.4, 59.6).
const SAME_RATE: u32 = 1;

/// What one item knows.
#[derive(Default)]
struct Dancer {
    told: Told,
    /// Samples not yet given to the show.
    samples: Option<String>,
    wishes: Vec<Command>,
    report: Report,
    frames: u32,
    /// The item's screen and the rate set for it.
    screen: Screen,
}

/// Pictures a second: what the screen shows, and the most asked for (0: as the screen).
#[derive(Clone, Copy, Default)]
struct Screen {
    refresh: f32,
    limit: u32,
}

#[derive(Clone, Default, PartialEq)]
struct Report {
    status: Status,
    presets: usize,
    cut: bool,
    /// Of the preset shown.
    preset: String,
    fingerprint: String,
    /// Only favorites are wanted and the folder holds none.
    no_favorite: bool,
    /// At rest and black.
    dark: bool,
    /// The preset to follow that cannot be shown.
    missing: String,
}

/// One item's picture.
struct Picture {
    target: Target,
    seen: Instant,
    /// Its item was playing when last drawn.
    live: bool,
    /// Its item does not choose.
    mute: bool,
    /// The target of this size holds a picture.
    drawn: bool,
    /// Which draw's picture that is.
    shows: u64,
}

impl Picture {
    fn area(&self) -> u64 {
        let size = self.target.current().map_or([0, 0], |t| t.size);
        u64::from(size[0]) * u64::from(size[1])
    }
}

#[derive(PartialEq, Eq)]
enum Copied {
    Yes,
    No,
}

struct Painter {
    show: Show,
    folder: String,
    size: [u32; 2],
    damped: bool,
    /// What its presets are told as `fps`: it holds for good.
    fps: u32,
    /// The preset of the last load.
    asked: PathBuf,
}

struct Milk {
    gpu: Gpu,
    dance: Dance,
    painter: Option<Painter>,
    /// The show could not be made for this folder.
    broken: Option<String>,
    copier: wgpu::util::TextureBlitter,
    pictures: HashMap<u64, Picture>,
    stepped: Option<Instant>,
    /// Holds the one picture to the rate set, however many items show it.
    pacer: Pacer,
    draws: u64,
    /// What all items were last told to say.
    said: Report,
    /// An item got its first picture from another one's draw.
    filled: bool,
    /// The item whose picture was drawn and not yet looked at.
    unseen: Option<u64>,
    looked: Option<Instant>,
}

impl Drop for Milk {
    /// The card must be done with our frames and Qt's before the textures go.
    fn drop(&mut self) {
        self.gpu.finish();
    }
}

impl Engine for Milk {
    const NAME: &str = "Milkdrop";

    /// The `Show` is bound to the render thread: it is made at the first draw.
    type Parts = Gpu;

    /// Has the driver translate the shaders, on a device of its own.
    fn prepare(gpu: Gpu, _refresh: f32) -> Result<Gpu, String> {
        klang_milkdrop::warm(FORMAT);
        Ok(gpu)
    }

    fn finish(gpu: Gpu) -> Result<Self, String> {
        // the same presets in the same order in every test run
        let seed = SystemTime::now().duration_since(UNIX_EPOCH);
        let seed = seed.ok().filter(|_| !cfg!(test));
        let copier = wgpu::util::TextureBlitter::new(&gpu.device, FORMAT);
        Ok(Self {
            dance: Dance::new(seed.map_or(1, |d| d.as_nanos() as u64)),
            gpu,
            painter: None,
            broken: None,
            copier,
            pictures: HashMap::new(),
            stepped: None,
            pacer: Pacer::default(),
            draws: 0,
            said: Report::default(),
            filled: false,
            unseen: None,
            looked: None,
        })
    }

    fn lost(&self) -> bool {
        let shown = self.painter.as_ref().map(|p| p.show.state());
        self.gpu.lost() || shown == Some(&State::Lost)
    }

    fn forget_item(&mut self, key: u64) {
        if !self.pictures.contains_key(&key) {
            return;
        }
        // Qt may still be drawing its last picture.
        self.gpu.finish();
        self.pictures.remove(&key);
    }

    /// The pictures go; the show and its pipelines stay.
    fn release(&mut self) {
        self.gpu.finish();
        self.pictures.clear();
    }
}

impl Milk {
    fn draw(&mut self, dancer: &mut Dancer, key: u64, size: [u32; 2]) -> Drawn {
        self.fit(key, size, &dancer.told);
        if let Some(light) = self.painter.as_mut().and_then(|p| p.show.light()) {
            self.dance.saw(light);
        }
        for wish in dancer.wishes.drain(..) {
            self.dance.wish(wish);
        }
        let held = self.advance(dancer, key, size);
        let screen = dancer.screen;
        let looking = self.look();
        let wake = self.tell(dancer);

        let Some(picture) = self.pictures.get_mut(&key) else {
            return Drawn::default();
        };
        picture.target.age();
        let waits = self.dance.scanning() || looking;
        let paced = self.pacer.wait(Instant::now(), screen.refresh);
        let paced = paced.map_or(0, |wait| (wait.as_secs_f32() * 1000.0).ceil() as u32);
        let wait_ms = if waits { LOOK_MS.max(paced) } else { paced };
        Drawn {
            image: if picture.drawn {
                picture.target.image()
            } else {
                0
            },
            wait_ms,
            frames: dancer.frames,
            // the item comes back only while something moves: for a resting look too
            moving: held || self.dance.busy() || looking,
            failed: self.broken.is_some(),
            wake,
        }
    }

    /// Moves the picture on, or copies it for an item that follows. True while it is too
    /// early for the next one: only the picture itself waits, and not where the item has
    /// none to show meanwhile.
    fn advance(&mut self, dancer: &mut Dancer, key: u64, size: [u32; 2]) -> bool {
        self.pacer.limit(dancer.screen.limit);
        let shown = self.pictures.get(&key).is_some_and(|p| p.drawn);
        let wait = self.pacer.wait(Instant::now(), dancer.screen.refresh);
        let playing = self.playing();
        let leads = self.leader() == Some(key);
        if shown && wait.is_some() && (!playing || leads) {
            return true;
        }

        if !playing {
            self.paused(dancer);
        } else if leads {
            self.lead(dancer, key, size);
        } else if self.follow(key) == Copied::Yes {
            dancer.frames += 1;
        }
        false
    }

    /// Looks at the newest picture drawn; true while a resting picture waits for that. A
    /// moving one is drawn again anyway and must not be held up.
    fn look(&mut self) -> bool {
        let Some(painter) = &mut self.painter else {
            return false;
        };
        let moving = self.dance.busy();
        let due = !moving || self.looked.is_none_or(|at| at.elapsed() >= LOOK_EVERY);
        if let Some(key) = self.unseen.filter(|_| due && !painter.show.looking()) {
            self.unseen = None;
            let picture = self.pictures.get(&key);
            if let Some(target) = picture.and_then(|p| p.target.current()) {
                painter.show.look(&target.view);
                self.looked = Some(Instant::now());
            }
        }
        !moving && (self.unseen.is_some() || painter.show.looking())
    }

    /// The item's target in `size`.
    fn fit(&mut self, key: u64, size: [u32; 2], told: &Told) {
        // an item that left before it had a picture has no node to say so
        self.pictures
            .retain(|_, p| p.drawn || p.seen.elapsed() < LEADS);
        let picture = self.pictures.entry(key).or_insert_with(|| Picture {
            target: Target::default(),
            seen: Instant::now(),
            live: told.live,
            mute: told.mute,
            drawn: false,
            shows: 0,
        });
        picture.seen = Instant::now();
        picture.live = told.live;
        picture.mute = told.mute;
        let fresh = picture.target.fit(&self.gpu.device, size);
        picture.drawn &= !fresh;
    }

    /// Whether an item seen is playing.
    fn playing(&self) -> bool {
        let mut all = self.pictures.values();
        all.any(|p| p.live && p.seen.elapsed() < LEADS)
    }

    fn leader(&self) -> Option<u64> {
        self.largest(|p| p.seen.elapsed() < LEADS)
    }

    /// The key of the largest picture `among` those, a mute one only without another.
    fn largest(&self, among: impl Fn(&Picture) -> bool) -> Option<u64> {
        let those = self.pictures.iter().filter(|(_, p)| among(p));
        those
            .max_by_key(|(key, p)| (!p.mute, p.area(), **key))
            .map(|(k, _)| *k)
    }

    /// The key of the picture drawn last, of equal ones the largest.
    fn newest(&self) -> Option<u64> {
        let drawn = self.pictures.iter().filter(|(_, p)| p.drawn);
        drawn
            .max_by_key(|(key, p)| (p.shows, p.area(), **key))
            .map(|(k, _)| *k)
    }

    /// Moves the one picture on and gives it to every item: only the one Qt draws is here,
    /// the others are shown again with what their targets hold by then.
    fn paused(&mut self, dancer: &mut Dancer) {
        // what a mute one is told must neither move the picture nor take a wish back
        if dancer.told.mute {
            if let Some(newest) = self.newest() {
                self.mirror(newest);
            }
            return;
        }
        let Some(canvas) = self.largest(|_| true) else {
            return;
        };
        let size = self.pictures[&canvas].target.current().map(|t| t.size);
        let Some(size) = size else {
            return;
        };
        self.lead(dancer, canvas, size);
        // the canvas may have been out of sight and hold an old one: all get the newest
        if let Some(newest) = self.newest() {
            self.mirror(newest);
        }
    }

    fn mirror(&mut self, from: u64) {
        let Some(source) = self.pictures.get(&from) else {
            return;
        };
        let Some(view) = source.target.current().map(|t| t.view.clone()) else {
            return;
        };
        let shows = source.shows;
        let others: Vec<u64> = self
            .pictures
            .keys()
            .copied()
            .filter(|&k| k != from)
            .collect();
        for key in others {
            self.filled |= self.pictures.get(&key).is_some_and(|p| !p.drawn);
            self.copy(&view, key);
            self.pictures.entry(key).and_modify(|p| p.shows = shows);
        }
    }

    /// Hears what the leader is told, at rest too; chooses, loads and draws into its target.
    fn lead(&mut self, dancer: &mut Dancer, key: u64, size: [u32; 2]) {
        self.dance.tell(&dancer.told);
        let began = Instant::now();
        let since = self.stepped.replace(began);
        let seconds = since.map_or(0.0, |at| at.elapsed().as_secs_f64());

        let none = State::Empty;
        let state = self.painter.as_ref().map_or(&none, |p| p.show.state());
        // a blend of another folder's show is never drawn on
        let folder = &self.dance.told().folder;
        let drawn = self.painter.as_ref().filter(|p| p.folder == *folder);
        self.dance
            .set_blending(drawn.is_some_and(|p| p.show.blending()));
        let load = self.dance.step(seconds, state);
        if !self.dance.awake() {
            self.still(key);
            if self.newest().is_some() {
                return;
            }
            // every picture left and they came back: the show draws what it holds
        }
        self.stock(size, dancer.screen);
        let Some(painter) = &mut self.painter else {
            self.still(key);
            return;
        };
        if let Some(path) = load {
            painter.show.load(&path);
            painter.asked = path;
        }
        // the folder told has no preset to show: the picture stands
        if painter.folder != self.dance.told().folder {
            self.still(key);
            return;
        }
        if painter.size != size {
            match painter.show.resize(size[0], size[1]) {
                Ok(()) => painter.size = size,
                Err(why) => log::warn!("milkdrop: {why}"),
            }
        }
        // what comes while paused must not stand half blended
        painter.show.set_change(match dancer.told.live {
            true => Change::Blend,
            false => Change::Cut,
        });
        if painter.damped != dancer.told.damped {
            painter.damped = dancer.told.damped;
            painter.show.set_flash_limit(damping(painter.damped));
        }
        if let Some((rate, samples)) = dancer.samples.take().as_deref().and_then(heard) {
            painter.show.sound(&samples, rate);
            self.dance.hear(&samples);
        }

        let Some(picture) = self.pictures.get_mut(&key) else {
            return;
        };
        let Some(target) = picture.target.current() else {
            return;
        };
        #[cfg(test)]
        let watch = measure::start(&self.gpu);
        painter.show.draw(&target.view, self.dance.time());
        #[cfg(test)]
        measure::stop(&self.gpu, watch, painter.show.name());
        let mut orders = self.gpu.device.create_command_encoder(&Default::default());
        picture.target.hand(&mut orders);
        self.gpu.queue.submit([orders.finish()]);
        picture.drawn = true;
        dancer.frames += 1;
        self.pacer.drew(began, dancer.screen.refresh);
        self.unseen = Some(key);
        self.draws += 1;
        picture.shows = self.draws;
    }

    /// Makes the show for the folder told, at the first preset to load.
    fn stock(&mut self, size: [u32; 2], screen: Screen) {
        let told = self.dance.told();
        let (folder, damped) = (told.folder.clone(), told.damped);
        let Some(path) = self.dance.path().map(PathBuf::from) else {
            return;
        };
        // presets are told `fps` once: another needs another show. At rest the old one
        // stays, and its preset with it
        let rate = fps(screen.limit, screen.refresh);
        if self.playing() {
            self.painter.take_if(|p| p.fps.abs_diff(rate) > SAME_RATE);
        }
        // another collection has other textures; a new `Show` would have to wait for the
        // old one's thread
        if let Some(painter) = self.painter.as_mut().filter(|p| p.folder != folder) {
            painter.show.set_textures(textures(&folder));
            painter.folder.clone_from(&folder);
        }
        if self.painter.is_some() || self.broken.as_ref() == Some(&folder) {
            return;
        }
        self.broken = None;
        let setup = Setup {
            format: FORMAT,
            width: size[0],
            height: size[1],
            textures: textures(&folder),
            seed: 0,
            fps: rate,
        };
        match Show::new(&self.gpu.device, &self.gpu.queue, setup) {
            Ok(mut show) => {
                show.set_flash_limit(damping(damped));
                show.load(&path);
                self.painter = Some(Painter {
                    show,
                    folder,
                    size,
                    damped,
                    fps: rate,
                    asked: path,
                });
            }
            Err(why) => {
                log::error!("no Milkdrop: {why}");
                self.broken = Some(folder);
            }
        }
    }

    /// Copies the leader's picture.
    fn follow(&mut self, key: u64) -> Copied {
        let Some(leader) = self.leader().and_then(|l| self.pictures.get(&l)) else {
            return Copied::No;
        };
        let Some(from) = leader.target.current().filter(|_| leader.drawn) else {
            return Copied::No;
        };
        let from = from.view.clone();
        let shows = leader.shows;
        let own = self.pictures.get(&key);
        if own.is_some_and(|p| p.drawn && p.shows == shows) {
            return Copied::No;
        }
        self.copy(&from, key);
        self.pictures.entry(key).and_modify(|p| p.shows = shows);
        Copied::Yes
    }

    /// At rest the picture stays: a new size or item gets the one there is.
    fn still(&mut self, key: u64) {
        let Some(own) = self.pictures.get(&key).filter(|p| !p.drawn) else {
            return;
        };
        let before = own.target.before();
        let before = before.map(|t| (t.create_view(&Default::default()), own.shows));
        let other = || {
            let newest = self.pictures.get(&self.newest()?)?;
            let view = newest.target.current()?.view.clone();
            Some((view, newest.shows))
        };
        if let Some((from, shows)) = before.or_else(other) {
            self.copy(&from, key);
            self.pictures.entry(key).and_modify(|p| p.shows = shows);
        }
    }

    fn copy(&mut self, from: &wgpu::TextureView, key: u64) {
        let Some(picture) = self.pictures.get_mut(&key) else {
            return;
        };
        let Some(to) = picture.target.current() else {
            return;
        };
        let mut orders = self.gpu.device.create_command_encoder(&Default::default());
        self.copier
            .copy(&self.gpu.device, &mut orders, from, &to.view);
        picture.target.hand(&mut orders);
        self.gpu.queue.submit([orders.finish()]);
        picture.drawn = true;
    }

    /// Of the preset shown at `path`. One of another folder keeps what was said of it.
    fn fingerprint(&self, path: &Path, preset: &str) -> String {
        let known = self.dance.fingerprint(path);
        let before = || (self.said.preset == preset).then(|| self.said.fingerprint.clone());
        known.or_else(before).unwrap_or_default()
    }

    /// The same to every item; true when the others have to be drawn to hear it.
    fn tell(&mut self, dancer: &mut Dancer) -> bool {
        let none = State::Empty;
        let painter = self.painter.as_ref();
        let state = painter.map_or(&none, |p| p.show.state());
        let shown = painter.filter(|_| *state == State::Shown);
        let preset = match shown {
            Some(painter) => painter.asked.to_string_lossy().into(),
            None => self.said.preset.clone(),
        };
        let fingerprint = match shown {
            Some(painter) => self.fingerprint(&painter.asked, &preset),
            None => self.said.fingerprint.clone(),
        };
        let report = Report {
            status: self.dance.status(state),
            presets: self.dance.presets(),
            cut: self.dance.cut(),
            preset,
            fingerprint,
            no_favorite: self.dance.no_favorite(),
            dark: self.dance.blank(),
            missing: self.dance.missing().to_owned(),
        };
        let news = report != self.said;
        self.said.clone_from(&report);
        dancer.report = report;
        let filled = std::mem::take(&mut self.filled);
        (news || filled) && self.pictures.len() > 1
    }
}

fn damping(damped: bool) -> Damping {
    if damped { Damping::On } else { Damping::Off }
}

/// Where a collection keeps its textures: within, or beside as projectM's does.
fn textures(folder: &str) -> Vec<PathBuf> {
    let folder = PathBuf::from(folder);
    let beside = folder.parent().map(|p| p.join("textures"));
    let beside = beside.filter(|p| p.is_dir());
    std::iter::once(folder).chain(beside).collect()
}

thread_local! {
    static SLOT: Slot<Milk> = const { Slot::new() };
}

/// Qt's device is about to go: the engine goes before it.
pub(super) fn forget(device: u64) {
    SLOT.with(|slot| slot.forget(device));
}

#[unsafe(no_mangle)]
extern "C" fn klang_milk_claim() {
    SLOT.with(Slot::claim);
}

#[unsafe(no_mangle)]
extern "C" fn klang_milk_release(device: u64, key: u64) {
    SLOT.with(|slot| slot.release(device, key));
}

/// The item's properties, as `milkdrop_item.cpp` passes them on.
#[repr(C)]
struct Properties {
    folder: Utf8,
    song: Utf8,
    grid: Utf8,
    favorites: Utf8,
    follow: Utf8,
    title: Utf8,
    position: f64,
    /// Below 0: unknown.
    energy: f32,
    stocked: i32,
    live: bool,
    held: bool,
    damped: bool,
    only_favorites: bool,
    mute: bool,
}

#[repr(C)]
struct Said {
    preset: Utf8,
    missing: Utf8,
    fingerprint: Utf8,
    status: i32,
    presets: i32,
    cut: bool,
    dark: bool,
    no_favorite: bool,
}

#[unsafe(no_mangle)]
extern "C" fn klang_dancer_new() -> *mut Dancer {
    Box::into_raw(Box::default())
}

/// # Safety
/// `dancer` comes from `klang_dancer_new` and is not used afterwards.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_dancer_free(dancer: *mut Dancer) {
    drop(unsafe { Box::from_raw(dancer) });
}

/// # Safety
/// `dancer` comes from `klang_dancer_new`; the texts live during the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_dancer_tell(dancer: *mut Dancer, told: &Properties) {
    let dancer = unsafe { &mut *dancer };
    // SAFETY: see above.
    let text = |t: &Utf8| unsafe { t.text() }.to_owned();
    dancer.told = Told {
        folder: text(&told.folder),
        stocked: told.stocked,
        song: text(&told.song),
        grid: text(&told.grid),
        favorites: text(&told.favorites),
        follow: text(&told.follow),
        position: told.position,
        energy: (told.energy >= 0.0).then_some(told.energy),
        live: told.live,
        held: told.held,
        damped: told.damped,
        only_favorites: told.only_favorites,
        mute: told.mute,
        title: text(&told.title),
    };
}

/// # Safety
/// As `klang_dancer_tell`.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_dancer_hear(dancer: *mut Dancer, samples: &Utf8) {
    let dancer = unsafe { &mut *dancer };
    // SAFETY: see above.
    dancer.samples = Some(unsafe { samples.text() }.to_owned());
}

/// 0: the next preset; else the one before.
///
/// # Safety
/// `dancer` comes from `klang_dancer_new`.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_dancer_wish(dancer: *mut Dancer, wish: i32) {
    let wish = match wish {
        0 => Command::Next,
        _ => Command::Previous,
    };
    unsafe { &mut *dancer }.wishes.push(wish);
}

/// Nobody sees the item: what it was asked for is not kept until somebody does.
///
/// # Safety
/// `dancer` comes from `klang_dancer_new`.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_dancer_rest(dancer: *mut Dancer) {
    unsafe { &mut *dancer }.wishes.clear();
}

/// What the last draw found; `preset` is valid until the next one.
///
/// # Safety
/// `dancer` comes from `klang_dancer_new`.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_dancer_said(dancer: *const Dancer, said: &mut Said) {
    let report = &unsafe { &*dancer }.report;
    *said = Said {
        preset: Utf8::of(&report.preset),
        missing: Utf8::of(&report.missing),
        fingerprint: Utf8::of(&report.fingerprint),
        status: report.status as i32,
        presets: i32::try_from(report.presets).unwrap_or(i32::MAX),
        cut: report.cut,
        dark: report.dark,
        no_favorite: report.no_favorite,
    };
}

/// `key` names the item, as to `klang_milk_release`.
///
/// # Safety
/// `dancer` comes from `klang_dancer_new`; `device` is Qt's on this, its render thread.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_dancer_draw(
    dancer: *mut Dancer,
    key: u64,
    device: &Device,
    width: u32,
    height: u32,
    refresh: f32,
    limit: u32,
) -> Drawn {
    let dancer = unsafe { &mut *dancer };
    dancer.screen = Screen { refresh, limit };
    SLOT.with(|slot| {
        // SAFETY: see above.
        unsafe {
            slot.draw(device, refresh, |milk| {
                milk.draw(dancer, key, [width, height])
            })
        }
    })
}
