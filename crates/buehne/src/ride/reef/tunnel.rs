//! The tunnel itself: ribs, rails, deck, glass and its mouths.

use glam::{Affine3A, Vec3, vec2, vec3};

use super::{AXIS, BAY, RADIUS, moves, put, thing};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};
use crate::ride::build::{Look, Looks, at, turned};
use crate::ride::track::STRETCHES;
use crate::ride::world::PERIOD;

/// Where on the tunnel's ring the angle `a` is: 0 the far side, up is positive.
fn ring(a: f32, r: f32) -> Vec3 {
    vec3(0.0, AXIS + a.sin() * r, -a.cos() * r)
}

fn arch(radius: f32, thick: f32, from: f32, to: f32) -> Mesh {
    let line: Vec<Vec3> = (0..=48)
        .map(|i| ring(from + (to - from) * i as f32 / 48.0, radius))
        .collect();
    mesh::rod(&line, thick, 8)
}

fn glass_piece() -> Mesh {
    const AROUND: u32 = 40;
    const ALONG: u32 = 4;
    let mut out = Mesh::default();
    for i in 0..=AROUND {
        let a = -1.25 + 2.75 * i as f32 / AROUND as f32;
        let normal = -(ring(a, 1.0) - vec3(0.0, AXIS, 0.0));
        for k in 0..=ALONG {
            let u = k as f32 / ALONG as f32;
            let at = ring(a, RADIUS) + Vec3::X * (u - 0.5) * BAY;
            out.corner(at, normal, vec2(u, a));
        }
    }
    mesh::grid(&mut out, 0, ALONG + 1, AROUND + 1);
    out
}

pub(super) fn props(props: &mut Props) {
    frame(props);
    deck(props);
    glass(props);
    portals(props);
}

/// One thing a bay, all along the tunnel.
fn each(tint: Vec3, look: Look) -> Vec<Thing> {
    (0..bays())
        .map(|i| {
            thing(at(place(i), Vec3::ONE), tint, moves::TUNNEL, i as f32)
                .rough(0.35)
                .metal(0.85)
                .look(look)
        })
        .collect()
}

fn bays() -> u32 {
    (PERIOD / BAY) as u32
}

fn place(i: u32) -> Vec3 {
    Vec3::X * (i as f32 * BAY)
}

fn glows(tint: Vec3, look: Look, glow: f32) -> Vec<Thing> {
    each(tint, look).into_iter().map(|t| t.glow(glow)).collect()
}

/// Ribs with their lamps and the rails that hold the glass.
fn frame(props: &mut Props) {
    let mut rib = arch(RADIUS + 0.02, 0.11, -1.35, 1.7);
    let inner = arch(RADIUS - 0.13, 0.035, -1.35, 1.7);
    rib.join(&inner, Affine3A::IDENTITY, Vec3::ONE);
    let bar = mesh::block(0.02);
    for i in 0..9 {
        let a = -1.1 + i as f32 * 0.32;
        let by = at(ring(a, RADIUS - 0.06), vec3(0.2, 0.2, 0.2));
        rib.join(&bar, by, Vec3::splat(0.8));
    }
    put(
        props,
        Layer::Solid,
        rib,
        each(vec3(0.20, 0.17, 0.11), Look::Rib),
    );

    // Lights set into each rib, low down: they follow the bass.
    let mut lights = Mesh::default();
    for a in [-0.62_f32, 0.98] {
        let by = turned(
            ring(a, RADIUS - 0.19),
            vec3(0.08, 0.5, 0.04),
            Vec3::X * a,
        );
        lights.join(&mesh::block(0.01), by, Vec3::ONE);
    }
    let lit = glows(vec3(0.15, 0.85, 0.9), Look::Low, 1.6);
    put(props, Layer::Bare, lights, lit);

    let mut rails = Mesh::default();
    for a in [-0.68_f32, 0.6, 1.2] {
        let by = turned(
            ring(a, RADIUS - 0.04),
            vec3(BAY + 0.02, 0.07, 0.07),
            Vec3::X * a,
        );
        rails.join(&mesh::block(0.01), by, Vec3::ONE);
    }
    put(
        props,
        Layer::Solid,
        rails,
        each(vec3(0.13, 0.11, 0.08), Look::Rib),
    );

}

/// The deck the track lies on, with a lit edge.
fn deck(props: &mut Props) {
    let mut deck = Mesh::default();
    deck.join(
        &mesh::block(0.004),
        at(vec3(0.0, -2.35, -2.7), vec3(BAY, 0.3, 3.0)),
        Vec3::ONE,
    );
    for k in 0..4 {
        let by = at(
            vec3((k as f32 - 1.5) * BAY / 4.0, -2.18, -2.7),
            vec3(0.06, 0.04, 3.0),
        );
        deck.join(&mesh::block(0.004), by, Vec3::splat(2.0));
    }
    put(
        props,
        Layer::Solid,
        deck,
        each(vec3(0.05, 0.06, 0.065), Look::Rib),
    );
    let mut edge = Mesh::default();
    edge.join(
        &mesh::block(0.004),
        at(vec3(0.0, -2.19, -4.22), vec3(BAY - 0.6, 0.04, 0.05)),
        Vec3::ONE,
    );
    let lit = glows(vec3(0.1, 0.7, 0.8), Look::Mid, 1.4);
    put(props, Layer::Bare, edge, lit);
}

fn glass(props: &mut Props) {
    let panes = (0..bays()).map(|i| {
        let by = at(place(i) + Vec3::X * BAY / 2.0, Vec3::ONE);
        thing(by, Vec3::ONE, moves::TUNNEL, i as f32).look(Look::Glass)
    });
    let panes = panes.collect();
    put(props, Layer::Sheet, glass_piece(), panes);
}

/// Rocks piled round a mouth of the tunnel, so the sea has a gate: the big ones far out,
/// small ones and young coral between.
fn pile() -> Mesh {
    let mut out = Mesh::default();
    for i in 0..90 {
        let n = i as f32 * 2.3 + 0.7;
        let a = -1.45 + 3.35 * hash(n + 8.0);
        let far = 0.8 + 2.4 * (i % 3) as f32 / 2.0 + hash(n + 1.0) * 0.6;
        let size = 0.4 + 1.2 * hash(n).powi(2) + if i % 3 == 2 { 0.7 } else { 0.0 };
        let by = turned(
            ring(a, RADIUS + far) + Vec3::X * (hash(n + 2.0) - 0.5) * 2.0,
            Vec3::splat(size),
            vec3(hash(n + 3.0), hash(n + 4.0), hash(n + 5.0)) * 6.0,
        );
        let paint = match (hash(n + 6.0) * 7.0) as u32 {
            0 => vec3(2.4, 0.7, 1.4),
            1 => vec3(2.8, 1.6, 0.4),
            _ => Vec3::ONE,
        };
        out.join(&mesh::boulder((i % 5) as f32 + 2.0, 10), by, paint);
    }
    out
}

/// The mouth of the tunnel at a border: a heavy ring of stone and brass.
fn portals(props: &mut Props) {
    let mut mouth = arch(RADIUS + 0.35, 0.45, -1.45, 1.9);
    mouth.join(
        &arch(RADIUS - 0.05, 0.14, -1.45, 1.9),
        Affine3A::IDENTITY,
        Vec3::splat(2.2),
    );
    let things = (0..STRETCHES - 1).map(|border| {
        thing(
            at(Vec3::ZERO, Vec3::ONE),
            vec3(0.14, 0.12, 0.10),
            moves::PORTAL + border as f32,
            0.0,
        )
        .rough(0.6)
        .metal(0.3)
        .look(Look::Rib)
    });
    let things: Vec<Thing> = things.collect();
    let rocks = things
        .iter()
        .map(|t| t.rough(0.9).metal(0.0).look(Look::Seabed))
        .collect();
    put(props, Layer::Solid, mouth, things);
    put(props, Layer::Solid, pile(), rocks);
}

