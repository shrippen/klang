//! Draws presets into PNG files, on a device of its own, with a made-up sound.
//!
//! ```text
//! cargo run --release -p klang-milkdrop --example look -- <preset|folder> <out> [textures]
//! ```
//!
//! Of a folder up to `MOST` presets spread over it.
// A command line tool.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::f32::consts::TAU;
use std::path::{Path, PathBuf};
use std::time::Duration;

use klang_milkdrop::{Setup, Shelf, Show, State};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const FPS: u32 = 60;
const FRAMES: u32 = 5 * FPS;
const RATE: u32 = 48_000;
const MOST: usize = 12;

fn main() -> Result<(), String> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [from, out, textures @ ..] = args.as_slice() else {
        return Err("look <preset|folder> <out> [textures]".into());
    };
    let presets = presets(from);
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;

    let (device, queue) = card()?;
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
    let view = target.create_view(&Default::default());

    for (number, preset) in presets.iter().enumerate() {
        let setup = Setup {
            format: FORMAT,
            width: WIDTH,
            height: HEIGHT,
            textures: textures.to_vec(),
            seed: 1,
            fps: 60,
        };
        let mut show = Show::new(&device, &queue, setup)?;
        show.load(preset);
        while *show.state() == State::Loading {
            show.draw(&view, 0.0);
            std::thread::sleep(Duration::from_millis(1));
        }
        if let State::Failed(path) = show.state() {
            println!("failed: {}", path.display());
            continue;
        }

        for frame in 0..FRAMES {
            show.sound(&sound(frame), RATE);
            show.draw(&view, f64::from(frame) / f64::from(FPS));
        }
        let name = out.join(format!("{number:02}.png"));
        save(&device, &queue, &target, &name)?;
        println!("{} {}", name.display(), preset.display());
    }
    Ok(())
}

fn presets(from: &Path) -> Vec<PathBuf> {
    if from.is_file() {
        return vec![from.to_path_buf()];
    }
    let shelf = Shelf::scan(&[from.to_path_buf()]);
    let step = shelf.presets().len().div_ceil(MOST).max(1);
    shelf
        .presets()
        .iter()
        .step_by(step)
        .map(|p| p.path().to_path_buf())
        .collect()
}

fn card() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .map_err(|e| e.to_string())?;
    let what = wgpu::DeviceDescriptor {
        required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
        ..Default::default()
    };
    pollster::block_on(adapter.request_device(&what)).map_err(|e| e.to_string())
}

/// The stereo frames of one picture's time: a kick twice a second, a tone and a hiss between.
fn sound(picture: u32) -> Vec<i16> {
    let frames = RATE / FPS;
    (picture * frames..(picture + 1) * frames)
        .flat_map(|n| {
            let t = n as f32 / RATE as f32;
            let kick = (-(t % 0.5) * 18.0).exp() * (TAU * 55.0 * t).sin();
            let tone = 0.15 * (TAU * 440.0 * t).sin();
            // a cheap noise: the fraction of a large sine
            let noise = ((n as f32 * 12.9898).sin() * 43_758.547).fract();
            let hiss = 0.15 * noise * (-((t + 0.25) % 0.5) * 45.0).exp();
            let sample = (0.6 * kick + tone + hiss).clamp(-1.0, 1.0);
            let sample = (sample * f32::from(i16::MAX)) as i16;
            [sample, sample]
        })
        .collect()
}

fn save(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &wgpu::Texture,
    to: &Path,
) -> Result<(), String> {
    let row = (WIDTH * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * HEIGHT),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(row),
        rows_per_image: None,
    };
    let into = wgpu::TexelCopyBufferInfo {
        buffer: &buffer,
        layout,
    };
    encoder.copy_texture_to_buffer(target.as_image_copy(), into, target.size());
    queue.submit(Some(encoder.finish()));
    buffer.slice(..).map_async(wgpu::MapMode::Read, drop);
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| e.to_string())?;

    let mapped = buffer
        .slice(..)
        .get_mapped_range()
        .map_err(|e| e.to_string())?;
    let pixels: Vec<u8> = mapped
        .chunks_exact(row as usize)
        .flat_map(|line| line[..WIDTH as usize * 4].as_chunks::<4>().0)
        // the window shows the colour, whatever the alpha
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    let file = std::fs::File::create(to).map_err(|e| e.to_string())?;
    let mut png = png::Encoder::new(std::io::BufWriter::new(file), WIDTH, HEIGHT);
    png.set_color(png::ColorType::Rgb);
    let mut writer = png.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&pixels).map_err(|e| e.to_string())
}
