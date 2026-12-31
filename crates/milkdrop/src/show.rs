//! The picture of one preset after another.
//!
//! ```text
//!  load(path) ──job──▶ thread: read, translate, build pipelines, ──prepared──▶ draw()
//!                              decode textures                  puts it in, blends, draws
//! ```
//!
//! Everything that submits to the card (`new`, `draw`, `resize`) runs on the caller's thread.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::thread::JoinHandle;

use lactea::{Engine, EngineConfig, FrameClock, PreparedPreset, Preparer, Transition};

use crate::glance::{Glance, Light};
use crate::pace::{Pace, Timer};
use crate::shelf;
use crate::textures::{Pictures, Textures};

/// The stack a thread that makes or draws a `Show` needs: lactea's builds need more than the
/// 2 MiB of a Rust thread without optimisation. A process's first thread usually has as much.
pub const STACK: usize = 8 * 1024 * 1024;
/// Seconds a change blends unless set otherwise.
const BLEND: f64 = 2.0;
/// Change per second of a colour channel when damped, of the full range. At three flashes a
/// second a channel then swings by 0.1 at most, the edge of a flash (WCAG 2.3.1).
const DAMPED: f32 = 0.6;
/// The mesh the presets' per-point code runs on.
const MESH: [u32; 2] = [48, 36];
/// Of the engine that only warms the driver.
pub(crate) const WARM_FPS: u32 = 60;
/// Of the sound before the first `sound`.
const RATE: u32 = 48_000;

/// What a `Show` draws into and with.
pub struct Setup {
    /// Of the views given to `draw`.
    pub format: wgpu::TextureFormat,
    pub width: u32,
    pub height: u32,
    /// Where the collection keeps its textures.
    pub textures: Vec<PathBuf>,
    pub seed: u64,
    /// Pictures a second the presets are told as `fps`: how often `draw` will be called.
    pub fps: u32,
}

/// How the next preset comes: blended in, or all at once, as onto a picture at rest, which
/// would else stand half blended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Change {
    Blend,
    Cut,
}

/// Whether flashes are slowed down.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Damping {
    Off,
    On,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum State {
    /// Nothing was asked for.
    Empty,
    Loading,
    Shown,
    /// This preset did not load or draw: ask for another. What was shown stays.
    Failed(PathBuf),
    /// The card is lost. Nothing is drawn anymore: drop this `Show` and make one on a new
    /// device.
    Lost,
}

struct Job {
    ticket: u64,
    path: PathBuf,
}

struct Done {
    ticket: u64,
    path: PathBuf,
    ready: Result<(PreparedPreset, Pictures), String>,
}

/// The caller's clock, never going back: lactea's blends stall where it does, as at a seek.
#[derive(Default)]
struct Clock {
    last: Option<f64>,
    now: f64,
}

impl Clock {
    fn advance(&mut self, seconds: f64) -> f64 {
        if !seconds.is_finite() {
            return self.now;
        }
        match self.last {
            Some(last) => self.now += (seconds - last).max(0.0),
            None => self.now = seconds,
        }
        self.last = Some(seconds);
        self.now
    }
}

/// Holds the newest preset prepared until `draw` takes it: nothing piles up, with its
/// pictures, where nobody draws.
type Post = Arc<Mutex<Option<Done>>>;

/// Texture folders the preparing thread has not yet looked through.
type Folders = Arc<Mutex<Option<Vec<PathBuf>>>>;

fn post<T>(slot: &Mutex<Option<T>>) -> std::sync::MutexGuard<'_, Option<T>> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

/// wgpu panics where it finds the card lost while it asks (as `klang-buehne`'s `gpu::poll`).
fn guard<T>(what: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(what)).ok()
}

/// Lets the card's answers in, without waiting. Not there once it is lost.
fn there(device: &wgpu::Device) -> bool {
    guard(|| device.poll(wgpu::PollType::Poll)).is_some_and(|polled| polled.is_ok())
}

/// Draws presets on the device it is made on.
///
/// It takes over the device's callback for a lost card (`set_device_lost_callback`).
///
/// It is not `Send`: make, draw and drop it on one thread, the one that submits to the queue.
/// That thread needs `STACK` of stack. Making it takes the driver's time to build pipelines
/// (`warm` shortens that), and dropping it waits for the preset being prepared.
pub struct Show {
    engine: Engine,
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// None only while dropping.
    jobs: Option<Sender<Job>>,
    done: Post,
    /// The device told that it is lost.
    lost: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    textures: Folders,
    /// Of the last `load`: older preparations are thrown away.
    ticket: u64,
    state: State,
    path: PathBuf,
    name: Option<String>,
    blend: f64,
    change: Change,
    frame: u32,
    clock: Clock,
    /// Set on drop: nothing that still waits is prepared.
    closed: Arc<AtomicBool>,
    rate: u32,
    pace: Pace,
    timer: Option<Timer>,
    glance: Glance,
}

/// The engine's settings; also what `warm` builds.
pub(crate) fn config(
    format: wgpu::TextureFormat,
    (width, height): (u32, u32),
    seed: u64,
    fps: u32,
) -> EngineConfig {
    EngineConfig {
        width,
        height,
        mesh: MESH,
        output_format: format,
        sample_rate: RATE,
        fps,
        seed,
        auto_compat: true,
        keep_feedback_on_resize: true,
        ..Default::default()
    }
}

impl Show {
    /// Fails also where the card is lost.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, setup: Setup) -> Result<Show, String> {
        let made = guard(|| Show::build(device, queue, setup));
        let show = made.ok_or("lactea panicked while starting")??;
        if !show.card_there() {
            return Err("the card is lost".into());
        }
        Ok(show)
    }

    fn build(device: &wgpu::Device, queue: &wgpu::Queue, setup: Setup) -> Result<Show, String> {
        let size = (setup.width, setup.height);
        let config = config(setup.format, size, setup.seed, setup.fps);
        let engine = Engine::new(device, queue, config).map_err(|e| e.to_string())?;

        // wgpu also gives a device up while the driver answers, as out of memory
        let lost = Arc::new(AtomicBool::new(false));
        let told = lost.clone();
        device.set_device_lost_callback(move |_, _| told.store(true, Ordering::Release));

        let (jobs, asked) = channel();
        let done = Post::default();
        let closed = Arc::new(AtomicBool::new(false));
        let textures = Folders::new(Mutex::new(Some(setup.textures)));
        let worker = Worker {
            preparer: engine.preparer(),
            textures: textures.clone(),
            seed: setup.seed,
            closed: closed.clone(),
        };
        let tell = done.clone();
        let worker = std::thread::Builder::new()
            .name("milkdrop".into())
            .stack_size(STACK)
            .spawn(move || worker.run(asked, tell))
            .map_err(|e| e.to_string())?;
        Ok(Show {
            engine,
            device: device.clone(),
            queue: queue.clone(),
            jobs: Some(jobs),
            done,
            lost,
            worker: Some(worker),
            textures,
            ticket: 0,
            state: State::Empty,
            path: PathBuf::new(),
            name: None,
            blend: BLEND,
            change: Change::Blend,
            frame: 0,
            clock: Clock::default(),
            closed,
            rate: RATE,
            pace: Pace::new(),
            timer: Timer::new(device, queue),
            glance: Glance::new(device),
        })
    }

    /// Interleaved stereo. Only the newest 1024 frames of a call are analysed, so windows that
    /// overlap, as klang's levels bring them, sound the same as the gapless stream.
    pub fn sound(&mut self, pcm: &[i16], rate: u32) {
        if rate != self.rate && rate > 0 {
            self.rate = rate;
            self.engine.set_sample_rate(rate);
        }
        self.engine.push_pcm_i16(pcm, 2);
    }

    /// Takes textures from other folders, for the presets loaded from now on. Waits for
    /// nothing: the preparing thread looks through them.
    pub fn set_textures(&mut self, folders: Vec<PathBuf>) {
        *post(&self.textures) = Some(folders);
    }

    /// Asks for a preset; it comes with a later `draw`. A newer call replaces it.
    pub fn load(&mut self, path: &Path) {
        if self.state == State::Lost {
            return;
        }
        self.ticket += 1;
        self.state = State::Loading;
        let job = Job {
            ticket: self.ticket,
            path: path.to_path_buf(),
        };
        let sent = self.jobs.as_ref().is_some_and(|j| j.send(job).is_ok());
        if !sent {
            self.state = State::Failed(path.to_path_buf());
        }
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// Of the preset shown: its file name without the ending.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// A preset is being blended in.
    pub fn blending(&self) -> bool {
        self.engine.transition_progress().is_some()
    }

    /// Seconds a change blends; 0 cuts.
    pub fn set_blend(&mut self, seconds: f64) {
        self.blend = seconds;
    }

    /// For presets put in from the next `draw` on.
    pub fn set_change(&mut self, change: Change) {
        self.change = change;
    }

    pub fn set_flash_limit(&mut self, damping: Damping) {
        let limit = (damping == Damping::On).then_some(DAMPED);
        match guard(|| self.engine.set_flash_limit(limit)) {
            Some(Ok(())) => {}
            Some(Err(why)) => log::warn!("milkdrop: {why}"),
            None => log::warn!("milkdrop: no flash limit: lactea panicked"),
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        let resized = guard(|| self.engine.resize(width, height));
        let resized = resized.ok_or("lactea panicked")?;
        resized.map_err(|e| e.to_string())
    }

    /// Draws the frame of the time `seconds` into `view` and submits it. Does not wait for a
    /// preset being prepared; the frame one comes in takes longer, its textures go to the card.
    pub fn draw(&mut self, view: &wgpu::TextureView, seconds: f64) {
        if self.state == State::Lost {
            return;
        }
        self.take_prepared();
        let time = self.clock.advance(seconds);
        let drawn = guard(|| self.submit(view, time)).is_some();
        if !self.card_there() {
            self.state = State::Lost;
            return;
        }
        if !drawn {
            self.state = State::Failed(self.path.clone());
            return;
        }
        self.keep_pace();
    }

    /// Takes a look at `picture`, which `draw` was given and which can be sampled; `light`
    /// says later what it saw. Nothing while a look is under way: ask `looking`.
    pub fn look(&mut self, picture: &wgpu::TextureView) {
        if self.state == State::Lost || self.looking() {
            return;
        }
        let looked = guard(|| {
            let mut encoder = self.device.create_command_encoder(&Default::default());
            self.glance.record(&mut encoder, picture);
            self.queue.submit(Some(encoder.finish()));
            self.glance.ask();
        });
        if looked.is_none() {
            log::warn!("milkdrop: no look at the picture: wgpu panicked");
        }
    }

    pub fn looking(&self) -> bool {
        self.state != State::Lost && !self.glance.free()
    }

    /// Whether the picture of the last `look` shows anything, once known. Does not wait.
    pub fn light(&mut self) -> Option<Light> {
        if !self.looking() {
            return None;
        }
        if !self.card_there() {
            self.state = State::Lost;
            return None;
        }
        guard(|| self.glance.read())?
    }

    /// Polls the card: the loss shows there, or in the callback the poll runs.
    fn card_there(&self) -> bool {
        there(&self.device) && !self.lost.load(Ordering::Acquire)
    }

    fn submit(&mut self, view: &wgpu::TextureView, time: f64) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        if let Some(timer) = &self.timer {
            timer.begin(&mut encoder);
        }
        let clock = FrameClock {
            time,
            frame: self.frame,
        };
        self.engine.render(&mut encoder, view, clock);
        if let Some(timer) = &mut self.timer {
            timer.end(&mut encoder);
        }
        self.queue.submit(Some(encoder.finish()));
        self.frame = self.frame.wrapping_add(1);
        if let Some(timer) = &mut self.timer {
            timer.ask();
        }
    }

    /// Draws smaller when the preset is too slow for good.
    fn keep_pace(&mut self) {
        let Some(ms) = self.timer.as_mut().and_then(|t| guard(|| t.read())?) else {
            return;
        };
        // a blend draws two presets: not this one's cost
        if self.engine.transition_progress().is_some() {
            return;
        }
        if let Some(scale) = self.pace.push(ms) {
            log::info!("milkdrop: {:?} is slow, drawn at {scale}", self.name);
            self.scale(scale);
        }
    }

    fn scale(&mut self, scale: f32) {
        match guard(|| self.engine.set_render_scale(scale)) {
            Some(Ok(())) => {}
            Some(Err(why)) => log::warn!("milkdrop: {why}"),
            None => log::warn!("milkdrop: not scaled: lactea panicked"),
        }
    }

    /// Puts in what the thread has finished.
    fn take_prepared(&mut self) {
        let newest = post(&self.done).take();
        let Some(done) = newest.filter(|done| done.ticket == self.ticket) else {
            return;
        };
        match done.ready.and_then(|ready| self.put(ready)) {
            Ok(()) => {
                self.name = done.path.file_stem().map(|n| n.to_string_lossy().into());
                self.path = done.path;
                self.state = State::Shown;
            }
            Err(why) => {
                log::warn!("milkdrop: {}: {why}", done.path.display());
                self.state = State::Failed(done.path);
            }
        }
    }

    fn put(&mut self, (ready, pictures): (PreparedPreset, Pictures)) -> Result<(), String> {
        if self.pace.scale() < 1.0 {
            self.scale(1.0);
        }
        self.pace.reset();
        let seconds = match self.change {
            Change::Blend => self.blend,
            Change::Cut => 0.0,
        };
        let blend = Transition::Soft { seconds };
        let put = guard(|| {
            self.engine.set_texture_provider(Box::new(pictures));
            self.engine.load_prepared(ready, blend)
        });
        put.ok_or("lactea panicked")?
            .map(drop)
            .map_err(|e| e.to_string())
    }
}

impl Drop for Show {
    fn drop(&mut self) {
        // The thread is waited for: it holds the device, which may be a window's and go next.
        self.closed.store(true, Ordering::Release);
        self.jobs = None;
        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            log::warn!("milkdrop: the preparing thread panicked");
        }
    }
}

/// What the preparing thread has.
struct Worker {
    preparer: Preparer,
    /// Looked through on the thread.
    textures: Folders,
    seed: u64,
    closed: Arc<AtomicBool>,
}

impl Worker {
    /// Reads and prepares the newest preset asked for.
    fn run(self, asked: Receiver<Job>, tell: Post) {
        let mut textures = self.look_through(Textures::default());
        // closed is asked between the steps: whoever drops the show waits for one only
        if self.closed.load(Ordering::Acquire) {
            return;
        }
        // else the first blend builds them in a frame
        if guard(|| self.preparer.prepare_transitions()).is_none() {
            log::warn!("milkdrop: no blends prepared");
        }
        while let Ok(mut job) = asked.recv() {
            while let Ok(newer) = asked.try_recv() {
                job = newer;
            }
            if self.closed.load(Ordering::Acquire) {
                return;
            }
            textures = self.look_through(textures);
            if self.closed.load(Ordering::Acquire) {
                return;
            }
            let Job { ticket, path } = job;
            let ready = guard(|| self.one(&textures, &path));
            let ready = ready.unwrap_or_else(|| Err("lactea panicked".into()));
            *post(&tell) = Some(Done {
                ticket,
                path,
                ready,
            });
        }
    }

    /// `before`, or what the folders newly asked for hold. A search ends where the show
    /// does, or where yet other folders are asked for.
    fn look_through(&self, before: Textures) -> Textures {
        let Some(folders) = post(&self.textures).take() else {
            return before;
        };
        let stop = || self.closed.load(Ordering::Acquire) || post(&self.textures).is_some();
        Textures::scan_until(&folders, &stop)
    }

    fn one(&self, textures: &Textures, path: &Path) -> Result<(PreparedPreset, Pictures), String> {
        let text = shelf::read(path).ok_or("cannot be read")?;
        // the ending tells lactea a double preset
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let ready = self.preparer.prepare(&text, &name);
        let ready = ready.map_err(|e| e.to_string())?;
        Ok((ready, textures.decode(&text, self.seed)))
    }
}
