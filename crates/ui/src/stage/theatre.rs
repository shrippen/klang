//! A stage on Qt's device: draws a show into its target, as often as something is to be seen
//! and as well as the card can.
//!
//! ```text
//!  Show (what is told, what moves) ──► Theatre: Stage, Governor, Target ──► Qt's image
//! ```

use std::marker::PhantomData;
use std::time::{Duration, Instant};

use klang_buehne::gpu::Gpu;
use klang_buehne::picture::Picture;
use klang_buehne::props::Props;
use klang_buehne::quality::{Governor, Quality};
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::Sound;
use klang_buehne::stage::{Now, Shot, Stage};
use klang_buehne::view::View;

use super::Drawn;
use super::made::Engine;
use super::pace::Pacer;
use super::target::Target;
use crate::pictures::Pictures;

/// Of a screen's frame the card may take this share.
const BUDGET: f32 = 0.6;
/// Drawn by the processor, a frame waits this many times its own length for the next.
const REST: f32 = 3.0;
/// Seconds until the next look for a picture still being prepared.
const LOOK_AGAIN: f32 = 0.004;

/// What one item shows on the stage.
pub(super) trait Show: 'static {
    /// A scene of the kind shown, for the stage to be built for.
    fn scene() -> Box<dyn Scene>;

    /// Goes on by `seconds` and says how it stands.
    fn step(&mut self, seconds: f32) -> Setting;

    fn view(&self, aspect: f32) -> View;

    fn props(&self) -> &Props;

    /// Which things `props` are: with another number the stage takes them all anew.
    fn generation(&self) -> u64 {
        0
    }

    /// The stage has just taken the things anew: the scene's own pictures are to come again.
    fn renewed(&mut self) {}

    fn sound(&self) -> &Sound;

    /// Seconds since the start.
    fn time(&self) -> f32;

    /// The pictures still to come to the stage.
    fn pictures(&mut self) -> &mut Pictures;

    /// A picture taken now would differ from the last.
    fn due(&self) -> bool;

    /// Something changed that shows.
    fn soil(&mut self);

    /// How far to go on, `since` s after the last picture.
    fn pace(&self, since: Option<f32>) -> f32;

    /// When the last picture was begun, and how long it took.
    fn last(&self) -> Option<(Instant, f32)>;

    /// A picture begun at `begun` was drawn and `took` so long.
    fn drew(&mut self, begun: Instant, took: f32);

    /// Holds the pictures to the rate set.
    fn pacer(&mut self) -> &mut Pacer;

    /// Pictures drawn so far.
    fn frames(&self) -> u32;
}

pub(super) struct Theatre<S> {
    pub(super) gpu: Gpu,
    stage: Stage,
    governor: Governor,
    target: Target,
    /// The stage is built for this show's scene.
    show: PhantomData<fn(S)>,
    /// `Show::generation` of the things on the card.
    things: u64,
}

/// Milliseconds the card may take for a frame of a screen with `refresh` a second.
fn budget(refresh: f32) -> f32 {
    BUDGET * 1000.0 / refresh.max(1.0)
}

impl<S> Drop for Theatre<S> {
    /// The card must be done with our frames and Qt's before the textures go.
    fn drop(&mut self) {
        self.gpu.finish();
    }
}

impl<S: Show> Engine for Theatre<S> {
    const NAME: &str = "3D stage";

    /// Nothing of it is bound to a thread.
    type Parts = Self;

    fn finish(parts: Self) -> Result<Self, String> {
        Ok(parts)
    }

    /// Can take a second: the scene works out its light, and the driver translates the
    /// shaders. Nothing is submitted to the card.
    fn prepare(gpu: Gpu, refresh: f32) -> Result<Self, String> {
        let scene = S::scene();
        scene.props();
        let governor = Governor::new(gpu.software, budget(refresh));
        let quality = if gpu.software {
            Quality::PLAIN
        } else {
            governor.quality()
        };
        let stage = Stage::new(&gpu, &*scene, quality)?;
        Ok(Self {
            gpu,
            stage,
            governor,
            target: Target::default(),
            show: PhantomData,
            things: 0,
        })
    }

    fn lost(&self) -> bool {
        self.gpu.lost()
    }

    /// Picture and shadow buffers go; pipelines and things stay.
    fn release(&mut self) {
        // Qt may still be drawing the last picture.
        self.gpu.finish();
        self.stage.release(&self.gpu);
        self.target.clear();
        self.gpu.finish();
    }
}

impl<S: Show> Theatre<S> {
    pub(super) fn draw(&mut self, show: &mut S, size: [u32; 2], refresh: f32) -> Drawn {
        self.governor.aim(budget(refresh));
        if show.generation() != self.things {
            self.things = show.generation();
            self.stage.renew(&self.gpu, show.props());
            show.renewed();
        }
        let fresh = self.target.fit(&self.gpu.device, size);
        let arrived = show.pictures().arrived();
        if fresh || !arrived.is_empty() {
            show.soil();
        }
        self.hang(arrived);
        if !show.due() {
            return self.shown(show, 0.0);
        }
        // Not before its time: the picture there stays. A new size has none to stay.
        let now = Instant::now();
        if !fresh && let Some(wait) = show.pacer().wait(now, refresh) {
            return self.shown(show, wait.as_secs_f32());
        }

        // By the processor: the interface must stay usable between two pictures.
        let since = show
            .last()
            .map(|(at, took)| (at.elapsed().as_secs_f32(), took));
        // `since` counts from the begin of the last picture: its own `took` is in it.
        if let Some((since, took)) = since
            && self.gpu.software
            && !fresh
            && since < (REST + 1.0) * took
        {
            return self.shown(show, (REST + 1.0) * took - since);
        }

        let seconds = show.pace(since.map(|(since, _)| since));
        let took = self.render(show, seconds);
        show.drew(now, took);
        show.pacer().drew(now, refresh);
        let rest = if self.gpu.software { REST * took } else { 0.0 };
        let paced = show.pacer().wait(Instant::now(), refresh);
        let paced = paced.as_ref().map_or(0.0, Duration::as_secs_f32);
        self.shown(show, rest.max(paced))
    }

    fn hang(&mut self, pictures: Vec<(u32, Picture)>) {
        for (id, picture) in pictures {
            if let Err(why) = self.stage.picture(id, picture) {
                log::warn!("no picture {id}: {why:?}");
            }
        }
    }

    /// Hands in what the stage misses, and draws on until all is on the card.
    fn complete(&mut self, show: &mut S) {
        if self.stage.queued() == 0 {
            let again = show.pictures().again(&self.stage.wanted());
            self.hang(again);
        }
        if self.stage.queued() > 0 {
            show.soil();
        }
    }

    /// Draws one picture; the seconds it took where the processor drew it.
    fn render(&mut self, show: &mut S, seconds: f32) -> f32 {
        let begun = Instant::now();
        let setting = show.step(seconds);
        let Some(target) = self.target.current() else {
            return 0.0;
        };
        let aspect = target.size[0] as f32 / target.size[1] as f32;
        let shot = Shot {
            view: show.view(aspect),
            target: &target.view,
            size: target.size,
        };
        let now = Now {
            props: show.props(),
            setting: &setting,
            sound: show.sound(),
            time: show.time(),
        };
        let mut orders = self.gpu.device.create_command_encoder(&Default::default());
        self.stage.draw(&self.gpu, &mut orders, &[shot], &now);
        self.target.hand(&mut orders);
        self.gpu.queue.submit([orders.finish()]);
        self.stage.sent(&self.gpu);
        self.complete(show);
        self.target.age();

        if self.gpu.software {
            self.gpu.finish();
            return begun.elapsed().as_secs_f32();
        }
        if let Some(ms) = self.stage.cost()
            && self.governor.note(ms, seconds)
        {
            self.stage.refine(&self.gpu, self.governor.quality());
        }
        0.0
    }

    /// The picture as it is, and when the next is wanted: `rest` s from now.
    fn shown(&self, show: &mut S, rest: f32) -> Drawn {
        // Nothing to draw, but a picture on its way: come back for it.
        let waits = !show.due() && show.pictures().coming();
        let rest = if waits { LOOK_AGAIN } else { rest };
        Drawn {
            image: self.target.image(),
            wait_ms: (rest * 1000.0).ceil() as u32,
            frames: show.frames(),
            moving: show.due() || waits,
            failed: false,
            wake: false,
        }
    }
}
