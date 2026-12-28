use super::*;
use crate::gpu::Gpu;

#[test]
fn any_frame_rate_takes_the_same_steps() {
    for rate in [30, 60, 90, 120, 144] {
        let mut clock = Clock::default();
        let (mut time, mut steps) = (0.0f32, clock.go(0.0).steps);
        for _ in 0..rate * 10 {
            time += 1.0 / rate as f32;
            steps += clock.go(time).steps;
        }
        assert!((600..=601).contains(&steps), "{steps} steps at {rate}");
    }
}

#[test]
fn a_pause_takes_none_and_a_gap_few() {
    let mut clock = Clock::default();
    clock.go(1.0);
    assert_eq!(clock.go(1.0).steps, 0);
    assert_eq!(clock.go(0.5).steps, 0, "time went back");
    assert_eq!(clock.go(3600.0).steps, MOST_STEPS);
}

/// Points at which `swirl`'s spread is taken.
const POINTS: u32 = 256;

/// Writes `swirl`'s divergence and its speed at many points, by central differences.
const PROBE: &str = "
@group(0) @binding(0) var<storage, read_write> out: array<vec2f>;
@compute @workgroup_size(64) fn probe(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= arrayLength(&out) { return; }
    let p = rand3(i, 0u, 0u) * 8. - 4.;
    let t = rand(i, 1u, 0u) * 20.;
    let h = .02;
    let x = swirl(p + vec3f(h, 0., 0.), t).x - swirl(p - vec3f(h, 0., 0.), t).x;
    let y = swirl(p + vec3f(0., h, 0.), t).y - swirl(p - vec3f(0., h, 0.), t).y;
    let z = swirl(p + vec3f(0., 0., h), t).z - swirl(p - vec3f(0., 0., h), t).z;
    out[i] = vec2f((x + y + z) / (2. * h), length(swirl(p, t)));
}
";

fn probed(gpu: &Gpu) -> Vec<[f32; 2]> {
    let device = &gpu.device;
    let parts = [include_str!("../../../shaders/flock_kit.wgsl"), PROBE];
    let shader = crate::pass::shader(device, "probe", &parts).expect("the blocks");
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &shader,
        entry_point: Some("probe"),
        compilation_options: Default::default(),
        cache: None,
    });
    let size = u64::from(POINTS) * 8;
    let buffer = |usage| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let out = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
    let read = buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
    let layout = pipeline.get_bind_group_layout(0);
    let group = store::group(device, &layout, [out.as_entire_binding()]);

    let mut orders = device.create_command_encoder(&Default::default());
    let mut pass = orders.begin_compute_pass(&Default::default());
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(POINTS.div_ceil(GROUP), 1, 1);
    drop(pass);
    orders.copy_buffer_to_buffer(&out, 0, &read, 0, size);
    gpu.queue.submit([orders.finish()]);

    read.map_async(wgpu::MapMode::Read, .., |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the card");
    let mapped = read.get_mapped_range(..).expect("mapped");
    bytemuck::cast_slice(&mapped).to_vec()
}

#[test]
fn the_flow_has_no_sources() {
    crate::turn::wait();
    let gpu = match Gpu::own() {
        Ok(gpu) => gpu,
        Err(_) if std::env::var("KLANG_NO_VULKAN").is_ok_and(|v| v == "skip") => return,
        Err(why) => panic!("no Vulkan: {why}"),
    };
    let found = probed(&gpu);
    let spread = found.iter().map(|f| f[0].abs()).fold(0.0, f32::max);
    let speed = found.iter().map(|f| f[1]).sum::<f32>() / found.len() as f32;
    // The differences' own error is below this; a source would be of the speed's size.
    assert!(spread < 5e-3, "spreads by {spread}");
    assert!(speed > 0.3 && speed < 2.0, "flows {speed} on average");
}
