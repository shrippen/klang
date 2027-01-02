//! The way of one song as the land sees it: a node every two metres, what is special at
//! each, and how near a place lies to it.
//!
//! ```text
//!  lead            the song's way (`Leg::posts`)              tail
//!  ──────●━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━●─────────►  axis
//!          blocks of 32 nodes: a far place asks a block once, a near one every node
//! ```

use glam::{DVec3, Vec2, dvec3, vec2};

use crate::route::{CALM, Form, Kind, Leg, POST_APART, Post};

/// Metres of straight way laid before the song's and behind it.
const LEAD: usize = 400;
const TAIL: usize = 500;
const BLOCK: usize = 32;
/// Metres over which a bridge's valley and a leap's gap open.
const OPEN: f32 = 24.0;

/// One node of the way. `at` is the top of the rail, in the world: f64, for f32 steps
/// in millimetres some kilometres out.
#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub at: DVec3,
    /// Radians, 0 is +x, a quarter turn +z.
    pub heading: f32,
    /// Lean and slope, radians.
    pub bank: f32,
    pub pitch: f32,
    /// Seconds into the song; below 0 on the lead, above its length on the tail.
    pub t: f32,
    /// `Form`: deep, away, wall, rise, woods.
    pub form: [f32; 5],
    /// 1 over a bridge, 1 where the train flies; eased at the ends.
    pub deck: f32,
    pub air: f32,
    pub tunnel: bool,
    /// Metres along the rails from the first node, up and down counted.
    pub s: f64,
}

impl Node {
    pub fn ahead(&self) -> Vec2 {
        Vec2::from_angle(self.heading)
    }

    /// To the left of the way, on the map.
    pub fn left(&self) -> Vec2 {
        -self.ahead().perp()
    }

    pub fn ground(&self) -> Vec2 {
        vec2(self.at.x as f32, self.at.z as f32)
    }
}

/// The great turn's rock: where, how far its foot reaches and how high its top stands.
#[derive(Clone, Copy, Debug)]
pub struct Peak {
    pub at: Vec2,
    pub reach: f32,
    pub top: f32,
}

#[derive(Clone, Copy, Debug)]
struct Block {
    middle: Vec2,
    reach: f32,
    /// The means of its nodes.
    mean: Values,
}

/// What the nodes around a place say, mixed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Values {
    pub height: f32,
    pub form: [f32; 5],
    pub deck: f32,
    pub air: f32,
}

impl Values {
    fn of(node: &Node) -> Self {
        Self {
            height: node.at.y as f32,
            form: node.form,
            deck: node.deck,
            air: node.air,
        }
    }

    fn add(&mut self, other: &Self, share: f32) {
        self.height += other.height * share;
        for (to, from) in self.form.iter_mut().zip(other.form) {
            *to += from * share;
        }
        self.deck += other.deck * share;
        self.air += other.air * share;
    }

    fn scaled(mut self, by: f32) -> Self {
        self.height *= by;
        self.form = self.form.map(|v| v * by);
        self.deck *= by;
        self.air *= by;
        self
    }
}

/// A place seen from the way.
#[derive(Clone, Copy, Debug)]
pub struct Near {
    /// Metres to the nearest piece of track.
    pub far: f32,
    /// The rail's top there, and whether there is a bed at all.
    pub rail: f32,
    pub deck: f32,
    pub air: f32,
    /// -1 right of the way, 1 left of it.
    pub side: f32,
    /// What the nodes around say, the nearer the louder.
    pub around: Values,
}

pub struct Way {
    nodes: Vec<Node>,
    blocks: Vec<Block>,
    pub peaks: Vec<Peak>,
    /// Seconds of the song.
    pub seconds: f32,
}

/// A land's shape as a node holds it.
fn shape(f: Form) -> [f32; 5] {
    [f.deep, f.away, f.wall, f.rise, f.woods]
}

/// A node `step` nodes beyond `end` of the way, straight on and level.
fn straight(end: Node, step: f32, seconds_apart: f32) -> Node {
    let ahead = end.ahead() * (step * POST_APART as f32);
    Node {
        at: end.at + dvec3(f64::from(ahead.x), 0.0, f64::from(ahead.y)),
        bank: 0.0,
        pitch: 0.0,
        t: end.t + step * seconds_apart,
        form: shape(CALM),
        deck: 0.0,
        air: 0.0,
        tunnel: false,
        s: 0.0,
        ..end
    }
}

/// `flags` eased over `OPEN` metres at each end of every run.
fn eased(flags: &[f32]) -> Vec<f32> {
    let reach = (OPEN / POST_APART as f32 / 2.0) as usize;
    (0..flags.len())
        .map(|i| {
            let (from, to) = (i.saturating_sub(reach), (i + reach + 1).min(flags.len()));
            flags[from..to].iter().sum::<f32>() / (to - from) as f32
        })
        .collect()
}

fn song_nodes(leg: &Leg) -> Vec<Node> {
    let during = |kind: Kind, t: f64| {
        leg.events()
            .iter()
            .any(|e| e.kind == kind && (e.from..e.to).contains(&t))
    };
    let flag = |posts: &[Post], kind: Kind| -> Vec<f32> {
        let on = |t: f32| f32::from(u8::from(during(kind, f64::from(t))));
        eased(&posts.iter().map(|p| on(p.t)).collect::<Vec<_>>())
    };
    // A song too short to move a post's length has one where it begins.
    let start = leg.at(0.0);
    let stood = [Post {
        at: start.at,
        heading: start.heading,
        t: 0.0,
        form: leg.end().form,
    }];
    let posts = match leg.posts() {
        [] => &stood[..],
        posts => posts,
    };
    let (deck, air) = (flag(posts, Kind::Bridge), flag(posts, Kind::Leap));
    posts
        .iter()
        .enumerate()
        .map(|(i, post)| {
            let now = leg.at(f64::from(post.t));
            Node {
                at: post.at,
                heading: post.heading,
                bank: now.bank,
                pitch: now.pitch,
                t: post.t,
                form: shape(post.form),
                deck: deck[i],
                air: air[i],
                tunnel: during(Kind::Tunnel, f64::from(post.t)),
                s: 0.0,
            }
        })
        .collect()
}

impl Way {
    pub fn new(leg: &Leg) -> Self {
        let song = song_nodes(leg);
        let (first, last) = (song[0], song[song.len() - 1]);
        let mut nodes: Vec<Node> = (1..=LEAD)
            .rev()
            .map(|i| straight(first, -(i as f32), 0.1))
            .collect();
        nodes.extend(song);
        nodes.extend((1..=TAIL).map(|i| straight(last, i as f32, 0.1)));
        for i in 1..nodes.len() {
            nodes[i].s = nodes[i - 1].s + nodes[i - 1].at.distance(nodes[i].at);
        }

        let blocks = nodes.chunks(BLOCK).map(block).collect();
        let mut way = Self {
            nodes,
            blocks,
            peaks: Vec::new(),
            seconds: leg.seconds() as f32,
        };
        way.peaks = leg
            .events()
            .iter()
            .filter_map(|e| match e.kind {
                Kind::Turn { centre, radius, .. } => Some((centre.as_vec3(), radius)),
                _ => None,
            })
            .map(|(centre, radius)| way.peak(vec2(centre.x, centre.z), radius))
            .collect();
        way
    }

    /// The rock in the middle of a great turn: its foot stays clear of the track.
    fn peak(&self, at: Vec2, radius: f32) -> Peak {
        let (index, far) = self.nearest(at);
        // A valley lies between track and foot, and the summit stays within the window.
        let reach = (radius * 0.6).min(far - 40.0).clamp(30.0, 200.0);
        Peak {
            at,
            reach,
            top: self.nodes[index].at.y as f32 + radius * 0.19 + 3.0,
        }
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The node the train has reached at `t` seconds, and the share of the way on to the
    /// next one.
    pub fn at_time(&self, t: f32) -> (usize, f32) {
        let next = self.nodes.partition_point(|n| n.t <= t);
        let i = next.clamp(1, self.nodes.len() - 1) - 1;
        let (a, b) = (self.nodes[i].t, self.nodes[i + 1].t);
        (i, ((t - a) / (b - a).max(1e-6)).clamp(0.0, 1.0))
    }

    /// How far along the rails the train is at `t` seconds.
    pub fn arc(&self, t: f32) -> f64 {
        let (i, share) = self.at_time(t);
        let (a, b) = (&self.nodes[i], &self.nodes[i + 1]);
        a.s + (b.s - a.s) * f64::from(share)
    }

    /// The node `s` metres along the rails, between two as they lie there.
    pub fn on(&self, s: f64) -> Node {
        let next = self.nodes.partition_point(|n| n.s <= s);
        let i = next.clamp(1, self.nodes.len() - 1) - 1;
        let (a, b) = (self.nodes[i], self.nodes[i + 1]);
        let along = ((s - a.s) / (b.s - a.s).max(1e-6)).clamp(0.0, 1.0);
        let u = along as f32;
        let lerp = |x: f32, y: f32| x + (y - x) * u;
        Node {
            at: a.at.lerp(b.at, along),
            heading: lerp(a.heading, b.heading),
            bank: lerp(a.bank, b.bank),
            pitch: lerp(a.pitch, b.pitch),
            t: lerp(a.t, b.t),
            s,
            ..a
        }
    }

    /// The nearest node on the map and its distance.
    fn nearest(&self, at: Vec2) -> (usize, f32) {
        let bound = self
            .blocks
            .iter()
            .map(|b| b.middle.distance(at) + b.reach)
            .fold(f32::MAX, f32::min);
        let (mut best, mut least) = (0, f32::MAX);
        for (i, b) in self.blocks.iter().enumerate() {
            if b.middle.distance(at) - b.reach > bound {
                continue;
            }
            let from = i * BLOCK;
            for (k, node) in self.nodes[from..].iter().take(BLOCK).enumerate() {
                let d = node.ground().distance_squared(at);
                if d < least {
                    (best, least) = (from + k, d);
                }
            }
        }
        (best, least.sqrt())
    }

    /// The nearest point of the track: distance, and how far it lies from node `i` on to
    /// the next.
    fn foot(&self, at: Vec2, nearest: usize) -> (f32, usize, f32) {
        let mut best = (f32::MAX, nearest, 0.0);
        for i in nearest.saturating_sub(1)..(nearest + 1).min(self.nodes.len() - 1) {
            let (a, b) = (self.nodes[i].ground(), self.nodes[i + 1].ground());
            let along = b - a;
            let u = ((at - a).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let far = at.distance(a + along * u);
            if far < best.0 {
                best = (far, i, u);
            }
        }
        best
    }

    pub fn near(&self, at: Vec2) -> Near {
        let (nearest, _) = self.nearest(at);
        let (far, i, u) = self.foot(at, nearest);
        let (a, b) = (&self.nodes[i], &self.nodes[i + 1]);
        let lerp = |x: f32, y: f32| x + (y - x) * u;

        // The nearer, the louder; a far block speaks once, with the weight of all.
        let soft = far * far * 0.15 + 30.0;
        let weight = |d2: f32| {
            let w = (far * far + soft) / (d2 + soft);
            w * w * w * w
        };
        let (mut around, mut sum, mut side) = (Values::default(), 0.0, 0.0);
        for (n, block) in self.blocks.iter().enumerate() {
            let d = block.middle.distance(at);
            if d - block.reach > far * 3.0 + 60.0 {
                continue;
            }
            // Between one voice and many there is no step.
            let close = crate::light::smoothstep(4.0, 2.5, d / block.reach.max(1.0));
            let nodes = self.nodes[n * BLOCK..].iter().take(BLOCK);
            if close > 0.0 {
                for node in nodes {
                    let to = at - node.ground();
                    let d2 = to.length_squared();
                    let w = weight(d2) * close;
                    around.add(&Values::of(node), w);
                    sum += w;
                    side += w * to.dot(node.left()) / d2.sqrt().max(0.01);
                }
            }
            if close < 1.0 {
                let w = weight(d * d) * (1.0 - close) * BLOCK as f32;
                let node = &self.nodes[(n * BLOCK + BLOCK / 2).min(self.nodes.len() - 1)];
                around.add(&block.mean, w);
                sum += w;
                side += w * (at - block.middle).dot(node.left()) / d.max(0.01);
            }
        }
        let sum = sum.max(1e-30);
        Near {
            far,
            rail: lerp(a.at.y as f32, b.at.y as f32),
            deck: lerp(a.deck, b.deck),
            air: lerp(a.air, b.air),
            side: side / sum,
            around: around.scaled(1.0 / sum),
        }
    }

    /// Metres on the map from `at` to the track: only this, and cheap.
    pub fn clear(&self, at: Vec2) -> f32 {
        let (nearest, _) = self.nearest(at);
        self.foot(at, nearest).0
    }
}

fn block(nodes: &[Node]) -> Block {
    let count = nodes.len() as f32;
    let middle = nodes.iter().map(Node::ground).sum::<Vec2>() / count;
    let reach = nodes.iter().map(|n| n.ground().distance(middle));
    let mut mean = Values::default();
    for node in nodes {
        mean.add(&Values::of(node), 1.0 / count);
    }
    Block {
        middle,
        reach: reach.fold(0.0, f32::max),
        mean,
    }
}
