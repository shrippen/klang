//! On the card. Without one they fail, unless `KLANG_NO_VULKAN=skip` is set.
// A test that is skipped says why.
#![allow(clippy::print_stderr)]

use std::f32::consts::TAU;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use klang_milkdrop::{Damping, Setup, Show, State};

const NO_VULKAN: &str = "KLANG_NO_VULKAN";
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const WIDTH: u32 = 128;
const HEIGHT: u32 = 72;
const RATE: u32 = 48_000;
/// Texture folders of a long search.
const FOLDERS: usize = 50;
/// Stereo frames of klang's window, and what is new in the next one.
const WINDOW: usize = 2048;
const HOP: usize = 800;

/// A green frame around the screen that grows with the bass.
const GREEN: &str = "[preset00]\nfDecay=0.9\nzoom=1.02\nwave_r=0\nwave_g=1\nwave_b=0\n\
                     ob_size=0.1\nob_g=1\nob_a=1\nper_frame_1=ob_size=0.05+0.05*bass;\n";
const RED: &str = "[preset00]\nfDecay=0.9\nwave_r=1\nwave_g=0\nwave_b=0\n\
                   ob_size=0.2\nob_r=1\nob_a=1\n";

struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
    target: wgpu::Texture,
}

impl Card {
    fn open() -> Option<Card> {
        let instance = wgpu::Instance::default();
        let made = pollster::block_on(instance.request_adapter(&Default::default()))
            .map_err(|e| e.to_string())
            .and_then(|adapter| {
                let what = wgpu::DeviceDescriptor {
                    required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
                    ..Default::default()
                };
                pollster::block_on(adapter.request_device(&what)).map_err(|e| e.to_string())
            });
        let (device, queue) = match made {
            Ok(made) => made,
            Err(why) if std::env::var(NO_VULKAN).is_ok_and(|v| v == "skip") => {
                eprintln!("skipped, no Vulkan: {why}");
                return None;
            }
            Err(why) => panic!("no Vulkan: {why} (set {NO_VULKAN}=skip to skip picture tests)"),
        };
        device.on_uncaptured_error(Arc::new(|error| panic!("{error}")));
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Some(Card {
            device,
            queue,
            target,
        })
    }

    fn show(&self) -> Show {
        let setup = Setup {
            format: FORMAT,
            width: WIDTH,
            height: HEIGHT,
            textures: Vec::new(),
            seed: 1,
            fps: 60,
        };
        let mut show = Show::new(&self.device, &self.queue, setup).unwrap();
        show.set_blend(0.0);
        show
    }

    fn draw(&self, show: &mut Show, frame: u32) {
        show.draw(
            &self.target.create_view(&Default::default()),
            f64::from(frame) / 60.0,
        );
    }

    /// Draws until the preset asked for has come or failed.
    fn settle(&self, show: &mut Show) {
        let began = Instant::now();
        while *show.state() == State::Loading {
            assert!(began.elapsed() < Duration::from_secs(30), "never prepared");
            self.draw(show, 0);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The sums of red, green and blue of the picture.
    fn pixels(&self) -> Vec<u8> {
        let row = (WIDTH * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * HEIGHT),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row),
            rows_per_image: None,
        };
        let into = wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout,
        };
        encoder.copy_texture_to_buffer(self.target.as_image_copy(), into, self.target.size());
        self.queue.submit(Some(encoder.finish()));
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.unwrap());
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        buffer.slice(..).get_mapped_range().unwrap().to_vec()
    }

    fn colours(&self) -> [u64; 3] {
        let mut sums = [0; 3];
        for pixel in self.pixels().as_chunks::<4>().0 {
            for (sum, &value) in sums.iter_mut().zip(pixel) {
                *sum += u64::from(value);
            }
        }
        sums
    }
}

/// lactea needs more than the 2 MiB of a test's thread without optimisation.
fn on_a_big_stack(test: fn(&Card)) {
    let thread = std::thread::Builder::new().stack_size(8 * 1024 * 1024);
    let run = thread.spawn(move || {
        if let Some(card) = Card::open() {
            test(&card);
        }
    });
    if let Err(why) = run.unwrap().join() {
        std::panic::resume_unwind(why);
    }
}

fn preset(folder: &tempfile::TempDir, name: &str, text: &str) -> PathBuf {
    let path = folder.path().join(name);
    fs::write(&path, text).unwrap();
    path
}

/// A kick twice a second and a tone, as interleaved stereo from frame `from`.
fn sound(from: usize, frames: usize) -> Vec<i16> {
    (from..from + frames)
        .flat_map(|n| {
            let t = n as f32 / RATE as f32;
            let kick = (-(t % 0.5) * 18.0).exp() * (TAU * 55.0 * t).sin();
            let tone = 0.2 * (TAU * 440.0 * t).sin();
            let sample = ((0.7 * kick + tone) * f32::from(i16::MAX)) as i16;
            [sample, sample]
        })
        .collect()
}

#[test]
fn shows_what_was_asked_for_and_keeps_it_when_the_next_fails() {
    on_a_big_stack(shows_what_was_asked_for_and_keeps_it_when_the_next_fails_on);
}

fn shows_what_was_asked_for_and_keeps_it_when_the_next_fails_on(card: &Card) {
    let folder = tempfile::tempdir().unwrap();
    let mut show = card.show();
    assert_eq!(*show.state(), State::Empty);
    card.draw(&mut show, 0);

    show.load(&preset(&folder, "green.milk", GREEN));
    card.settle(&mut show);
    assert_eq!(*show.state(), State::Shown);
    assert_eq!(show.name(), Some("green"));
    for frame in 0..10 {
        card.draw(&mut show, frame);
    }
    let [red, green, _] = card.colours();
    assert!(green > red.max(1) * 4, "red {red}, green {green}");

    for (name, text) in [("binary.milk", "zoom=1\0"), ("none.milk", "")] {
        let path = preset(&folder, name, text);
        show.load(&path);
        card.settle(&mut show);
        assert_eq!(*show.state(), State::Failed(path));
        assert_eq!(show.name(), Some("green"));
        card.draw(&mut show, 11);
    }
}

#[test]
fn the_newest_wish_counts() {
    on_a_big_stack(the_newest_wish_counts_on);
}

fn the_newest_wish_counts_on(card: &Card) {
    let folder = tempfile::tempdir().unwrap();
    let mut show = card.show();
    show.load(&preset(&folder, "green.milk", GREEN));
    show.load(&preset(&folder, "red.milk", RED));
    card.settle(&mut show);
    assert_eq!(show.name(), Some("red"));
}

#[test]
fn drop_while_preparing_ends() {
    on_a_big_stack(drop_while_preparing_ends_on);
}

fn drop_while_preparing_ends_on(card: &Card) {
    let folder = tempfile::tempdir().unwrap();
    let mut show = card.show();
    show.load(&preset(&folder, "green.milk", GREEN));
    drop(show);
}

/// A preset whose two shaders take long to build: `lines` of arithmetic each. `salt` keeps
/// the driver's cache from knowing it.
fn long_preset(lines: usize, salt: u64) -> String {
    let mut text = String::from("[preset00]\nMILKDROP_PRESET_VERSION=201\nPSVERSION=3\n");
    for shader in ["warp_", "comp_"] {
        let mut body = vec![
            "shader_body".to_owned(),
            "{".to_owned(),
            "float3 v = tex2D(sampler_main, uv).xyz;".to_owned(),
        ];
        body.extend((0..lines).map(|i| {
            format!(
                "v = frac(v * 1.{:07} + sin(v.yzx * {i}.5) * 0.001);",
                salt % 9_999_999
            )
        }));
        body.extend(["ret = v;".to_owned(), "}".to_owned()]);
        for (at, line) in body.iter().enumerate() {
            text += &format!("{shader}{}=`{line}\n", at + 1);
        }
    }
    text
}

fn salt() -> u64 {
    let since = std::time::UNIX_EPOCH.elapsed().unwrap();
    since.as_nanos() as u64
}

#[test]
fn a_preset_larger_than_the_limit_does_not_load() {
    on_a_big_stack(a_preset_larger_than_the_limit_does_not_load_on);
}

fn a_preset_larger_than_the_limit_does_not_load_on(card: &Card) {
    let folder = tempfile::tempdir().unwrap();
    let mut show = card.show();
    let large = format!("{GREEN}{}", "// more\n".repeat(40_000));
    let path = preset(&folder, "large.milk", &large);
    show.load(&path);
    card.settle(&mut show);
    assert_eq!(*show.state(), State::Failed(path));
}

/// Dropping waits for the preset being prepared, not for those asked for after it.
#[test]
fn drop_leaves_waiting_presets_unprepared() {
    on_a_big_stack(drop_leaves_waiting_presets_unprepared_on);
}

fn drop_leaves_waiting_presets_unprepared_on(card: &Card) {
    let folder = tempfile::tempdir().unwrap();
    let path = |name| preset(&folder, name, &long_preset(150, salt()));
    let mut show = card.show();
    let began = Instant::now();
    show.load(&path("first.milk"));
    card.settle(&mut show);
    let one = began.elapsed();

    show.load(&path("second.milk"));
    std::thread::sleep(one / 10);
    show.load(&path("third.milk"));
    let began = Instant::now();
    drop(show);
    let waited = began.elapsed();
    assert!(
        waited < one * 13 / 10,
        "one takes {one:?}, drop took {waited:?}"
    );
}

/// Going back to the start of a song must not leave a blend hanging.
#[test]
fn a_clock_that_goes_back_does_not_stop_a_blend() {
    on_a_big_stack(a_clock_that_goes_back_does_not_stop_a_blend_on);
}

fn a_clock_that_goes_back_does_not_stop_a_blend_on(card: &Card) {
    let folder = tempfile::tempdir().unwrap();
    let mut show = card.show();
    show.load(&preset(&folder, "green.milk", GREEN));
    card.settle(&mut show);
    for frame in 0..30 {
        card.draw(&mut show, 12_000 + frame);
    }
    show.set_blend(1.0);
    show.load(&preset(&folder, "red.milk", RED));
    let began = Instant::now();
    while *show.state() == State::Loading {
        assert!(began.elapsed() < Duration::from_secs(30), "never prepared");
        card.draw(&mut show, 12_030);
        std::thread::sleep(Duration::from_millis(5));
    }
    for frame in 0..240 {
        card.draw(&mut show, frame);
    }
    let [red, green, _] = card.colours();
    // the green preset is gone: its trails fade within the seconds drawn
    assert!(red > green * 4, "red {red}, green {green}");
}

/// The pictures of a preset are decoded while it is prepared, not in the frame it comes in.
#[test]
fn a_preset_comes_with_its_textures() {
    on_a_big_stack(a_preset_comes_with_its_textures_on);
}

fn a_preset_comes_with_its_textures_on(card: &Card) {
    let folder = tempfile::tempdir().unwrap();
    let picture = folder.path().join("blue.png");
    let mut encoder = png::Encoder::new(fs::File::create(&picture).unwrap(), 1, 1);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[0, 0, 255]).unwrap();
    drop(writer);
    let text = "[preset00]\nMILKDROP_PRESET_VERSION=201\nPSVERSION=3\n\
                comp_1=`sampler sampler_blue;\ncomp_2=`shader_body\ncomp_3=`{\n\
                comp_4=`ret = tex2D(sampler_blue, uv).xyz;\ncomp_5=`}\n";

    let setup = Setup {
        format: FORMAT,
        width: WIDTH,
        height: HEIGHT,
        textures: vec![folder.path().into()],
        seed: 1,
        fps: 60,
    };
    let mut show = Show::new(&card.device, &card.queue, setup).unwrap();
    show.load(&preset(&folder, "blue.milk", text));
    // long enough to be prepared; then the file goes
    std::thread::sleep(Duration::from_secs(5));
    fs::remove_file(picture).unwrap();
    card.settle(&mut show);
    card.draw(&mut show, 1);
    let [red, green, blue] = card.colours();
    assert!(blue > (red + green).max(1) * 4, "{red} {green} {blue}");
}

/// wgpu gives a device up while the driver still answers, e.g. out of memory: only the
/// device's callback tells.
#[test]
fn a_device_given_up_is_told() {
    on_a_big_stack(a_device_given_up_is_told_on);
}

fn a_device_given_up_is_told_on(card: &Card) {
    let folder = tempfile::tempdir().unwrap();
    let mut show = card.show();
    show.load(&preset(&folder, "green.milk", GREEN));
    card.settle(&mut show);
    card.device.destroy();
    for frame in 0..5 {
        card.draw(&mut show, frame);
    }
    assert_eq!(*show.state(), State::Lost);
}

fn resident_bytes() -> usize {
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|l| l.starts_with("VmRSS:")).unwrap();
    let kib: usize = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    kib * 1024
}

/// Prepared presets nobody draws, as under a covered window, must not pile up.
#[test]
fn only_the_newest_prepared_preset_is_kept() {
    on_a_big_stack(only_the_newest_prepared_preset_is_kept_on);
}

fn only_the_newest_prepared_preset_is_kept_on(card: &Card) {
    const SIDE: u32 = 2048;
    const LOADS: usize = 16;
    let folder = tempfile::tempdir().unwrap();
    let file = fs::File::create(folder.path().join("big.png")).unwrap();
    let mut encoder = png::Encoder::new(file, SIDE, SIDE);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&vec![128; (SIDE * SIDE * 3) as usize])
        .unwrap();
    drop(writer);

    let setup = Setup {
        format: FORMAT,
        width: WIDTH,
        height: HEIGHT,
        textures: vec![folder.path().into()],
        seed: 1,
        fps: 60,
    };
    let mut show = Show::new(&card.device, &card.queue, setup).unwrap();
    // 16 MB a preset once decoded
    let path = preset(
        &folder,
        "big.milk",
        &format!("{GREEN}// sampler_big is asked for\n"),
    );
    show.load(&path);
    std::thread::sleep(Duration::from_secs(2));
    let before = resident_bytes();
    for _ in 0..LOADS {
        show.load(&path);
        std::thread::sleep(Duration::from_millis(600));
    }
    let grown = resident_bytes().saturating_sub(before);
    assert!(grown < 100 << 20, "{} MiB more", grown >> 20);
}

#[test]
fn another_size_and_damping() {
    on_a_big_stack(another_size_and_damping_on);
}

fn another_size_and_damping_on(card: &Card) {
    let folder = tempfile::tempdir().unwrap();
    let mut show = card.show();
    show.load(&preset(&folder, "red.milk", RED));
    card.settle(&mut show);
    show.set_flash_limit(Damping::On);
    card.draw(&mut show, 0);
    card.draw(&mut show, 1);
    // faded in from black: a sixtieth of a second lets a hundredth of the range through
    let [damped, ..] = card.colours();
    show.set_flash_limit(Damping::Off);
    card.draw(&mut show, 2);
    let [bright, ..] = card.colours();
    assert!(damped * 4 < bright, "{damped} against {bright}");

    show.resize(WIDTH, HEIGHT).unwrap();
    show.resize(64, 36).unwrap();
}

/// klang brings the last 2048 frames again and again; lactea must hear the same as in the
/// gapless stream.
#[test]
fn overlapping_windows_sound_like_the_stream() {
    on_a_big_stack(overlapping_windows_sound_like_the_stream_on);
}

fn overlapping_windows_sound_like_the_stream_on(card: &Card) {
    let folder = tempfile::tempdir().unwrap();
    let path = preset(&folder, "green.milk", GREEN);
    let pictures = [HOP, WINDOW].map(|most| {
        let mut show = card.show();
        show.load(&path);
        card.settle(&mut show);
        for step in 1..40 {
            let end = step * HOP;
            let start = end.saturating_sub(most);
            show.sound(&sound(start, end - start), RATE);
            card.draw(&mut show, step as u32);
        }
        card.pixels()
    });
    assert!(pictures[0] == pictures[1]);
}

#[test]
fn dropping_does_not_wait_for_the_textures() {
    on_a_big_stack(dropping_does_not_wait_for_the_textures_on);
}

fn dropping_does_not_wait_for_the_textures_on(card: &Card) {
    let textures = tempfile::tempdir().unwrap();
    for i in 0..20_000 {
        fs::File::create(textures.path().join(format!("{i}"))).unwrap();
    }
    let setup = Setup {
        format: FORMAT,
        width: WIDTH,
        height: HEIGHT,
        // one folder many times over: a long search with few files made
        textures: vec![textures.path().into(); FOLDERS],
        seed: 1,
        fps: 60,
    };
    let show = Show::new(&card.device, &card.queue, setup).unwrap();
    std::thread::sleep(Duration::from_millis(20));

    let began = Instant::now();
    drop(show);
    let held = began.elapsed();

    // No fixed limit: under load all is slow. The search reads at least this much, now.
    let began = Instant::now();
    for _ in 0..FOLDERS {
        for entry in fs::read_dir(textures.path()).unwrap() {
            entry.unwrap().file_type().unwrap();
        }
    }
    let read = began.elapsed();
    eprintln!("drop held {held:?}, reading the folders takes {read:?}");
    assert!(held < read, "held {held:?}, reading takes {read:?}");
}
