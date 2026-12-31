//! What a look takes for black: only what one cannot see. On the card; without one it
//! fails, unless `KLANG_NO_VULKAN=skip` is set.
// A test that is skipped says why.
#![allow(clippy::print_stderr)]

use std::time::{Duration, Instant};

use klang_milkdrop::{Light, Setup, Show};

const NO_VULKAN: &str = "KLANG_NO_VULKAN";
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIDE: u32 = 1024;

fn seen(device: &wgpu::Device, queue: &wgpu::Queue, pixel: impl Fn(u32, u32) -> [u8; 3]) -> Light {
    let size = wgpu::Extent3d {
        width: SIDE,
        height: SIDE,
        depth_or_array_layers: 1,
    };
    let picture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let pixels: Vec<u8> = (0..SIDE * SIDE)
        .flat_map(|i| {
            let [r, g, b] = pixel(i % SIDE, i / SIDE);
            [r, g, b, 255]
        })
        .collect();
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(SIDE * 4),
        rows_per_image: None,
    };
    queue.write_texture(picture.as_image_copy(), &pixels, layout, size);

    let setup = Setup {
        format: FORMAT,
        width: SIDE,
        height: SIDE,
        textures: Vec::new(),
        seed: 1,
        fps: 60,
    };
    let mut show = Show::new(device, queue, setup).unwrap();
    show.look(&picture.create_view(&Default::default()));
    let began = Instant::now();
    loop {
        if let Some(light) = show.light() {
            return light;
        }
        assert!(began.elapsed() < Duration::from_secs(10), "no answer");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn only_what_cannot_be_seen_is_dark() {
    let instance = wgpu::Instance::default();
    let adapter = match pollster::block_on(instance.request_adapter(&Default::default())) {
        Ok(adapter) => adapter,
        Err(why) if std::env::var(NO_VULKAN).is_ok_and(|v| v == "skip") => {
            eprintln!("skipped, no Vulkan: {why}");
            return;
        }
        Err(why) => panic!("no Vulkan: {why} (set {NO_VULKAN}=skip to skip picture tests)"),
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let run = std::thread::Builder::new().stack_size(8 * 1024 * 1024);
    let run = run.spawn(move || {
        let black = |_, _| [0, 0, 0];
        assert_eq!(seen(&device, &queue, black), Light::Dark, "black");
        let blue = |_, _| [0, 0, 255];
        assert_eq!(seen(&device, &queue, blue), Light::Lit, "pure blue");
        // one pixel high, a quarter of the width
        let line = |x, y| {
            if y == 501 && x < SIDE / 4 {
                [255; 3]
            } else {
                [0; 3]
            }
        };
        assert_eq!(seen(&device, &queue, line), Light::Lit, "a thin line");
        let slope = |x, y| if x == y { [0, 160, 0] } else { [0; 3] };
        assert_eq!(seen(&device, &queue, slope), Light::Lit, "a slanting line");
        // as dim as the faintest patterns that can still be made out
        let dim = |x: u32, _| if x % 64 < 32 { [0, 15, 0] } else { [0; 3] };
        assert_eq!(seen(&device, &queue, dim), Light::Lit, "a dim pattern");
        // a few stray pixels are nothing to look at
        let dust = |x, y| {
            if x == y && x % 400 == 7 {
                [255; 3]
            } else {
                [0; 3]
            }
        };
        assert_eq!(seen(&device, &queue, dust), Light::Dark, "dust");
    });
    if let Err(why) = run.unwrap().join() {
        std::panic::resume_unwind(why);
    }
}
