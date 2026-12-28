//! Milkdrop on Qt's device: one `Show` for all its items, each with a target of its own.
//! While one of them plays, the largest seen leads: it says what is heard and the show draws
//! its size; the others copy its picture. All paused, whichever Qt draws moves the one
//! picture on, in the largest target, and hands it to all. And what `milkdrop_item.cpp` calls.
//!
//! ```text
//!  Dancer (item's) ──told──► Milk: Dance ──load──► Show ──draws──► leader's Target
//!                                                                   └─copy─► other Targets
//! ```

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use klang_buehne::gpu::Gpu;
use klang_buehne::stage::FORMAT;
use klang_buehne::wgpu;
use klang_milkdrop::{Damping, Setup, Show, State};

use super::dance::{Command, Dance, Status, Told, heard};
use super::made::{Engine, Slot};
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

/// What one item knows.
#[derive(Default)]
struct Dancer {
    told: Told,
    /// Samples not yet given to the show.
    samples: Option<String>,
    wishes: Vec<Command>,
    report: Report,
    frames: u32,
}

#[derive(Default)]
struct Report {
    status: Status,
    presets: usize,
    cut: bool,
    /// Of the preset shown.
    preset: String,
}

/// One item's picture.
struct Picture {
    target: Target,
    seen: Instant,
    /// Its item was playing when last drawn.
    live: bool,
    /// The target of this size holds a picture.
    drawn: bool,
    /// Which draw's picture that is.
    #[cfg(test)]
    shows: u64,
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
    #[cfg(test)]
    draws: u64,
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
            #[cfg(test)]
            draws: 0,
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
        self.fit(key, size, dancer.told.live);
        for wish in dancer.wishes.drain(..) {
            self.dance.wish(wish);
        }
        if !self.playing() {
            self.paused(dancer);
        } else if self.leader() == Some(key) {
            self.lead(dancer, key, size);
        } else if self.follow(key) == Copied::Yes {
            dancer.frames += 1;
        }
        self.tell(dancer);

        let Some(picture) = self.pictures.get_mut(&key) else {
            return Drawn::default();
        };
        picture.target.age();
        let scanning = self.dance.scanning();
        Drawn {
            image: if picture.drawn {
                picture.target.image()
            } else {
                0
            },
            wait_ms: if scanning { LOOK_MS } else { 0 },
            frames: dancer.frames,
            moving: self.dance.busy(),
            failed: self.broken.is_some(),
        }
    }

    /// The item's target in `size`.
    fn fit(&mut self, key: u64, size: [u32; 2], live: bool) {
        // an item that left before it had a picture has no node to say so
        self.pictures
            .retain(|_, p| p.drawn || p.seen.elapsed() < LEADS);
        let picture = self.pictures.entry(key).or_insert_with(|| Picture {
            target: Target::default(),
            seen: Instant::now(),
            live,
            drawn: false,
            #[cfg(test)]
            shows: 0,
        });
        picture.seen = Instant::now();
        picture.live = live;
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

    /// The key of the largest picture `among` those.
    fn largest(&self, among: impl Fn(&Picture) -> bool) -> Option<u64> {
        let those = self.pictures.iter().filter(|(_, p)| among(p));
        let area = |p: &Picture| {
            let size = p.target.current().map_or([0, 0], |t| t.size);
            u64::from(size[0]) * u64::from(size[1])
        };
        those
            .max_by_key(|(key, p)| (area(p), **key))
            .map(|(k, _)| *k)
    }

    /// Moves the one picture on and gives it to every item: only the one Qt draws is here,
    /// the others are shown again with what their targets hold by then.
    fn paused(&mut self, dancer: &mut Dancer) {
        let Some(canvas) = self.largest(|_| true) else {
            return;
        };
        let size = self.pictures[&canvas].target.current().map(|t| t.size);
        let Some(size) = size else {
            return;
        };
        self.lead(dancer, canvas, size);
        self.mirror(canvas);
    }

    fn mirror(&mut self, from: u64) {
        let Some(source) = self.pictures.get(&from).filter(|p| p.drawn) else {
            return;
        };
        let Some(view) = source.target.current().map(|t| t.view.clone()) else {
            return;
        };
        #[cfg(test)]
        let shows = source.shows;
        let others: Vec<u64> = self
            .pictures
            .keys()
            .copied()
            .filter(|&k| k != from)
            .collect();
        for key in others {
            self.copy(&view, key);
            #[cfg(test)]
            self.pictures.entry(key).and_modify(|p| p.shows = shows);
        }
    }

    /// Hears what the leader is told, at rest too; chooses, loads and draws into its target.
    fn lead(&mut self, dancer: &mut Dancer, key: u64, size: [u32; 2]) {
        self.dance.tell(&dancer.told);
        let since = self.stepped.replace(Instant::now());
        let seconds = since.map_or(0.0, |at| at.elapsed().as_secs_f64());

        let none = State::Empty;
        let state = self.painter.as_ref().map_or(&none, |p| p.show.state());
        let load = self.dance.step(seconds, state);
        if !self.dance.awake() {
            self.still(key);
            return;
        }
        self.stock(size);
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
        if painter.damped != dancer.told.damped {
            painter.damped = dancer.told.damped;
            painter.show.set_flash_limit(damping(painter.damped));
        }
        if let Some((rate, samples)) = dancer.samples.take().as_deref().and_then(heard) {
            painter.show.sound(&samples, rate);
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
        #[cfg(test)]
        {
            self.draws += 1;
            picture.shows = self.draws;
        }
    }

    /// Makes the show for the folder told, at the first preset to load.
    fn stock(&mut self, size: [u32; 2]) {
        let told = self.dance.told();
        let (folder, damped) = (told.folder.clone(), told.damped);
        let Some(path) = self.dance.path().map(PathBuf::from) else {
            return;
        };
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
        #[cfg(test)]
        let shows = leader.shows;
        self.copy(&from, key);
        #[cfg(test)]
        self.pictures.entry(key).and_modify(|p| p.shows = shows);
        Copied::Yes
    }

    /// At rest the picture stays: a new size or item gets the one there is.
    fn still(&mut self, key: u64) {
        let Some(own) = self.pictures.get(&key).filter(|p| !p.drawn) else {
            return;
        };
        let before = own.target.before();
        let before = before.map(|t| t.create_view(&Default::default()));
        let other = || {
            let drawn = self.pictures.values().filter(|p| p.drawn);
            let views = drawn.filter_map(|p| p.target.current());
            let largest = views.max_by_key(|t| u64::from(t.size[0]) * u64::from(t.size[1]));
            largest.map(|t| t.view.clone())
        };
        #[cfg(test)]
        let shows = match &before {
            Some(_) => own.shows,
            None => {
                let drawn = self.pictures.values().filter(|p| p.drawn);
                let largest = drawn.max_by_key(|p| p.target.current().map(|t| t.size));
                largest.map_or(0, |p| p.shows)
            }
        };
        if let Some(from) = before.or_else(other) {
            self.copy(&from, key);
            #[cfg(test)]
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

    fn tell(&self, dancer: &mut Dancer) {
        let none = State::Empty;
        let painter = self.painter.as_ref();
        let state = painter.map_or(&none, |p| p.show.state());
        let shown = painter.filter(|_| *state == State::Shown);
        let report = &mut dancer.report;
        report.status = self.dance.status(state);
        report.presets = self.dance.presets();
        report.cut = self.dance.cut();
        if let Some(painter) = shown {
            report.preset = painter.asked.to_string_lossy().into();
        }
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
    position: f64,
    /// Below 0: unknown.
    energy: f32,
    live: bool,
    held: bool,
    damped: bool,
    only_favorites: bool,
}

#[repr(C)]
struct Said {
    preset: Utf8,
    status: i32,
    presets: i32,
    cut: bool,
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
        song: text(&told.song),
        grid: text(&told.grid),
        favorites: text(&told.favorites),
        position: told.position,
        energy: (told.energy >= 0.0).then_some(told.energy),
        live: told.live,
        held: told.held,
        damped: told.damped,
        only_favorites: told.only_favorites,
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

/// What the last draw found; `preset` is valid until the next one.
///
/// # Safety
/// `dancer` comes from `klang_dancer_new`.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_dancer_said(dancer: *const Dancer, said: &mut Said) {
    let report = &unsafe { &*dancer }.report;
    *said = Said {
        preset: Utf8::of(&report.preset),
        status: report.status as i32,
        presets: i32::try_from(report.presets).unwrap_or(i32::MAX),
        cut: report.cut,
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
) -> Drawn {
    let dancer = unsafe { &mut *dancer };
    SLOT.with(|slot| {
        // Paused from the start: nothing is made, looked for or loaded.
        if !slot.begun() && !dancer.told.live && dancer.wishes.is_empty() {
            dancer.report.status = Status::Resting;
            return Drawn::default();
        }
        // SAFETY: see above.
        unsafe {
            slot.draw(device, refresh, |milk| {
                milk.draw(dancer, key, [width, height])
            })
        }
    })
}
