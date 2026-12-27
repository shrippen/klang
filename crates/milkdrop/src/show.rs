//! The picture of one preset after another.
//!
//! ```text
//!  load(path) ──job──▶ thread: read, translate, build pipelines ──prepared──▶ draw()
//!                                                        puts it in, blends, draws
//! ```
//!
//! Everything that submits to the card (`new`, `draw`, `resize`) runs on the caller's thread.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use lactea::{Engine, EngineConfig, FrameClock, PreparedPreset, Preparer, Transition};

use crate::pace::{Pace, Timer};
use crate::shelf;
use crate::textures::Textures;

/// Of the threads that run lactea: its builds need more than Rust's 2 MiB without
/// optimisation. A caller of `Show` needs as much.
pub(crate) const STACK: usize = 8 * 1024 * 1024;
/// Seconds a change blends unless set otherwise.
const BLEND: f64 = 2.0;
/// Change per second of a colour channel when damped, of the full range. At three flashes a
/// second a channel then swings by 0.1 at most, the edge of a flash (WCAG 2.3.1).
const DAMPED: f32 = 0.6;
/// The mesh the presets' per-point code runs on.
const MESH: [u32; 2] = [48, 36];
const FPS: u32 = 60;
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
}

struct Job {
    ticket: u64,
    path: PathBuf,
}

struct Done {
    ticket: u64,
    path: PathBuf,
    ready: Result<PreparedPreset, String>,
}

pub struct Show {
    engine: Engine,
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// None only while dropping.
    jobs: Option<Sender<Job>>,
    done: Receiver<Done>,
    worker: Option<JoinHandle<()>>,
    /// Of the last `load`: older preparations are thrown away.
    ticket: u64,
    state: State,
    path: PathBuf,
    name: Option<String>,
    blend: f64,
    frame: u32,
    rate: u32,
    pace: Pace,
    timer: Option<Timer>,
}

/// The engine's settings; also what `warm` builds.
pub(crate) fn config(
    format: wgpu::TextureFormat,
    (width, height): (u32, u32),
    seed: u64,
) -> EngineConfig {
    EngineConfig {
        width,
        height,
        mesh: MESH,
        output_format: format,
        sample_rate: RATE,
        fps: FPS,
        seed,
        auto_compat: true,
        keep_feedback_on_resize: true,
        ..Default::default()
    }
}

impl Show {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, setup: Setup) -> Result<Show, String> {
        let config = config(setup.format, (setup.width, setup.height), setup.seed);
        let built = catch_unwind(AssertUnwindSafe(|| Engine::new(device, queue, config)));
        let mut engine = built
            .map_err(|_| "lactea panicked while starting")?
            .map_err(|e| e.to_string())?;
        engine.set_texture_provider(Box::new(Textures::scan(&setup.textures)));

        let (jobs, asked) = channel();
        let (tell, done) = channel();
        let preparer = engine.preparer();
        let worker = std::thread::Builder::new()
            .name("milkdrop".into())
            .stack_size(STACK)
            .spawn(move || prepare(preparer, asked, tell))
            .map_err(|e| e.to_string())?;
        Ok(Show {
            engine,
            device: device.clone(),
            queue: queue.clone(),
            jobs: Some(jobs),
            done,
            worker: Some(worker),
            ticket: 0,
            state: State::Empty,
            path: PathBuf::new(),
            name: None,
            blend: BLEND,
            frame: 0,
            rate: RATE,
            pace: Pace::new(),
            timer: Timer::new(device, queue),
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

    /// Asks for a preset; it comes with a later `draw`. A newer call replaces it.
    pub fn load(&mut self, path: &Path) {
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

    /// Seconds a change blends; 0 cuts.
    pub fn set_blend(&mut self, seconds: f64) {
        self.blend = seconds;
    }

    pub fn set_flash_limit(&mut self, damping: Damping) {
        let limit = (damping == Damping::On).then_some(DAMPED);
        if let Err(why) = self.engine.set_flash_limit(limit) {
            log::warn!("milkdrop: {why}");
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        self.engine.resize(width, height).map_err(|e| e.to_string())
    }

    /// Draws the frame of the time `seconds` into `view` and submits it. Never waits.
    pub fn draw(&mut self, view: &wgpu::TextureView, seconds: f64) {
        self.take_prepared();

        let mut encoder = self.device.create_command_encoder(&Default::default());
        if let Some(timer) = &self.timer {
            timer.begin(&mut encoder);
        }
        let clock = FrameClock {
            time: seconds,
            frame: self.frame,
        };
        let drawn = catch_unwind(AssertUnwindSafe(|| {
            self.engine.render(&mut encoder, view, clock);
        }));
        if drawn.is_err() {
            self.state = State::Failed(self.path.clone());
            return;
        }
        if let Some(timer) = &mut self.timer {
            timer.end(&mut encoder);
        }
        self.queue.submit(Some(encoder.finish()));
        self.frame = self.frame.wrapping_add(1);
        self.keep_pace();
    }

    /// Draws smaller when the preset is too slow for good.
    fn keep_pace(&mut self) {
        let Some(ms) = self.timer.as_mut().and_then(|t| t.read(&self.device)) else {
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
        if let Err(why) = self.engine.set_render_scale(scale) {
            log::warn!("milkdrop: {why}");
        }
    }

    /// Puts in what the thread has finished.
    fn take_prepared(&mut self) {
        while let Ok(done) = self.done.try_recv() {
            if done.ticket != self.ticket {
                continue;
            }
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
    }

    fn put(&mut self, ready: PreparedPreset) -> Result<(), String> {
        if self.pace.scale() < 1.0 {
            self.scale(1.0);
        }
        self.pace.reset();
        let blend = Transition::Soft {
            seconds: self.blend,
        };
        let put = catch_unwind(AssertUnwindSafe(|| self.engine.load_prepared(ready, blend)));
        put.map_err(|_| "lactea panicked")?
            .map(drop)
            .map_err(|e| e.to_string())
    }
}

impl Drop for Show {
    fn drop(&mut self) {
        // the thread ends when nobody can ask it anymore; it must not outlive the device
        self.jobs = None;
        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            log::warn!("milkdrop: the preparing thread panicked");
        }
    }
}

/// The thread: reads and prepares the newest preset asked for.
fn prepare(preparer: Preparer, asked: Receiver<Job>, tell: Sender<Done>) {
    // else the first blend builds them in a frame
    if catch_unwind(AssertUnwindSafe(|| preparer.prepare_transitions())).is_err() {
        log::warn!("milkdrop: no blends prepared");
    }
    while let Ok(mut job) = asked.recv() {
        while let Ok(newer) = asked.try_recv() {
            job = newer;
        }
        let Job { ticket, path } = job;
        let ready = catch_unwind(AssertUnwindSafe(|| one(&preparer, &path)))
            .unwrap_or_else(|_| Err("lactea panicked".into()));
        if tell
            .send(Done {
                ticket,
                path,
                ready,
            })
            .is_err()
        {
            return;
        }
    }
}

fn one(preparer: &Preparer, path: &Path) -> Result<PreparedPreset, String> {
    let text = shelf::read(path).ok_or("cannot be read")?;
    // the ending tells lactea a double preset
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    preparer.prepare(&text, &name).map_err(|e| e.to_string())
}
