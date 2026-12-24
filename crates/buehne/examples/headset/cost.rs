//! `headset -- cost`: what two eyes take beside one, and what the hidden rim saves. Times
//! are the card's where it has a clock.

use klang_buehne::gpu::Gpu;
use klang_buehne::meter::Spent;
use klang_buehne::props::Props;
use klang_buehne::quality::Quality;
use klang_buehne::ride::Ride;
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Now, Shot, Stage};
use klang_buehne::view::View;
use klang_buehne::wgpu;

use super::shared::{TIERS, Trip};
use super::small::{canvas, heard, median};
use super::{FRAME, clouds, fake, table, water};

/// A second of the ride in each of its three worlds.
const WORLDS: [(&str, f32); 3] = [("stadt", 12.0), ("bergwerk", 75.0), ("loch", 92.0)];
/// Frames before a small scene is measured: until something hangs in its air.
const SETTLE: u32 = 30;

/// A scene standing still, and the eyes that look at it.
struct Look<'a> {
    name: &'a str,
    props: &'a Props,
    setting: &'a Setting,
    sound: &'a Sound,
    time: f32,
    eyes: [View; 2],
}

/// What a frame of some eyes took: card and CPU in ms, draws, vertex shader runs.
struct Took {
    card: f32,
    cpu: f32,
    draws: u64,
    vertices: u64,
}

struct Bench<'a> {
    gpu: &'a Gpu,
    target: wgpu::TextureView,
    side: u32,
    frames: u32,
}

impl Bench<'_> {
    fn timed(&self, stage: &mut Stage, look: &Look, eyes: usize) -> Took {
        let now = Now {
            props: look.props,
            setting: look.setting,
            sound: look.sound,
            time: look.time,
        };
        let shots: Vec<_> = look.eyes[..eyes]
            .iter()
            .map(|view| Shot {
                view: *view,
                target: &self.target,
                size: [self.side; 2],
            })
            .collect();
        let (mut card, mut cpu) = (Vec::new(), Vec::new());
        let mut spent = Spent::default();
        for _ in 0..self.frames {
            let mut orders = self.gpu.device.create_command_encoder(&Default::default());
            let start = std::time::Instant::now();
            stage.draw(self.gpu, &mut orders, &shots, &now);
            cpu.push(start.elapsed().as_secs_f32() * 1e3);
            self.gpu.queue.submit([orders.finish()]);
            stage.sent(self.gpu);
            spent = stage.spent(self.gpu);
            card.push(spent.card_ms.unwrap_or(0.0));
        }
        Took {
            card: median(card),
            cpu: median(cpu),
            draws: spent.tally.draws,
            vertices: spent.runs.map_or(0, |runs| runs[0]),
        }
    }

    /// One eye, two, and two with their rims hidden.
    fn row(&self, stage: &mut Stage, tier: &str, look: &Look) {
        stage.meter(self.gpu);
        let one = self.timed(stage, look, 1);
        let two = self.timed(stage, look, 2);
        for (i, eye) in look.eyes.iter().enumerate() {
            stage.hide(self.gpu, i, eye.lens, &fake::hidden(eye.lens));
        }
        let hidden = self.timed(stage, look, 2);
        println!(
            "{:<9} {tier:<7} {:>8.2} {:>8.2} {:>8.2} {:>6.2}/{:<6.2} {:>4}/{:<4} {:>8}/{:<8}",
            look.name,
            one.card,
            two.card,
            hidden.card,
            one.cpu,
            two.cpu,
            one.draws,
            two.draws,
            one.vertices,
            two.vertices
        );
    }

    fn ride(&self, tier: &str, quality: Quality) {
        let mut stage =
            Stage::new(self.gpu, &Ride::default(), quality).unwrap_or_else(|why| panic!("{why}"));
        let mut trip = Trip::new(&mut stage);
        for (name, at) in WORLDS {
            let setting = trip.to(&mut stage, at);
            let look = Look {
                name,
                props: trip.ride.props(),
                setting: &setting,
                sound: &trip.ear.sound,
                time: trip.ride.time(),
                eyes: fake::eyes(&Ride::seat(), Default::default(), Default::default()),
            };
            // The last look's rim goes: the first two columns are without.
            for (i, eye) in look.eyes.iter().enumerate() {
                stage.hide(self.gpu, i, eye.lens, &[]);
            }
            self.row(&mut stage, tier, &look);
        }
    }

    fn small(&self, name: &str, tier: &str, quality: Quality, scene: &mut dyn Scene, seat: View) {
        let mut stage = Stage::new(self.gpu, scene, quality).unwrap_or_else(|why| panic!("{why}"));
        let mut ear = Ear::default();
        let mut setting = scene.step(0.0, &ear.sound);
        for frame in 1..=SETTLE {
            ear.hear(&heard(frame as f32 * FRAME), FRAME);
            setting = scene.step(FRAME, &ear.sound);
        }
        let look = Look {
            name,
            props: scene.props(),
            setting: &setting,
            sound: &ear.sound,
            time: SETTLE as f32 * FRAME,
            eyes: fake::eyes(&seat, Default::default(), Default::default()),
        };
        self.row(&mut stage, tier, &look);
    }
}

pub fn run(side: u32, frames: u32) {
    let gpu = Gpu::own_metered().expect("a Vulkan driver");
    println!("Card:   {}", gpu.name);
    println!("Driver: {}", gpu.driver);
    println!("Size:   2 x {side}x{side}, median of {frames} frames; card and CPU in ms");
    println!(
        "{:<9} {:<7} {:>8} {:>8} {:>8} {:>13} {:>9} {:>17}",
        "picture", "tier", "one eye", "two", "rim", "cpu 1/2", "draws", "vertex runs"
    );
    let bench = Bench {
        gpu: &gpu,
        target: canvas(&gpu, [side; 2]),
        side,
        frames,
    };
    let storm = clouds::Kind::Storm;
    let coast = water::Kind::ALL[0];
    for (tier, quality) in TIERS {
        bench.ride(tier, quality);
        let seat = View {
            at: klang_buehne::glam::vec3(0.0, 0.8, 0.9),
            ..table::view(1.0)
        };
        bench.small("table", tier, quality, &mut table::Table::new(), seat);
        let mut clouds = clouds::Small::new(storm);
        bench.small("clouds", tier, quality, &mut clouds, storm.view(1.0));
        let mut water = water::Small::new(coast);
        bench.small("water", tier, quality, &mut water, coast.view(1.0));
    }
}
