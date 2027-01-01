//! What happens when: the song cut into sections at its bars, and what each one is.
//!
//! ```text
//!  song   ▁▁▃▅▅▅▇▇▇▅▅▁▁▁▁▇▇▇▅▅▅▇▇▇▇▃▁
//!  parts  way │way │gorge▸turn │plateau │leap│way │gorge▸turn │way
//! ```

use super::curve::Rng;
use super::hear::Heard;
use super::{Course, Form, STEP};

/// Silence counts from this long, not in the first `LEAD_IN` seconds nor the last `TAIL`.
const BREAK_LEAST: f64 = 5.0;
const LEAD_IN: f64 = 20.0;
const TAIL: f64 = 30.0;
/// Seconds a bar is taken to last where none are known.
const BAR: f64 = 2.4;
const SECTION_LEAST: f64 = 10.0;
const SECTION_MOST: f64 = 18.0;
/// A shorter rest joins the section before.
const REST: f64 = 6.0;
/// Great turns: at most so many, so far apart, after `TURN_FROM` and `TURN_LEFT` before the
/// end, in sections at least this full.
const TURNS: usize = 4;
const TURN_APART: f64 = 50.0;
const TURN_FROM: f64 = 28.0;
const TURN_LEFT: f64 = 25.0;
const TURN_FULL: f64 = 0.4;
const TURN_LEAST: f64 = 9.0;
const GORGE: f64 = 9.0;
/// A song at least this energetic leaps once; others only look, dive into a tunnel or cross.
pub const LEAP_ENERGY: f64 = 0.45;
/// Beats a leap lasts, and its bounds in seconds.
const LEAP_BARS: f64 = 1.0;
const LEAP_LEAST: f64 = 1.6;
const LEAP_MOST: f64 = 2.3;
/// A stretch this long without an event gets one.
const DULL: f64 = 45.0;

pub const CALM: Form = Form::new(22.0, 240.0, 30.0, 16.0, 0.5);
const WAY: Form = Form::new(48.0, 330.0, 50.0, 30.0, 1.0);
const DEEP: Form = Form::new(70.0, 420.0, 90.0, 45.0, 0.8);
const TURN: Form = Form::new(85.0, 900.0, 10.0, 34.0, 0.4);
const GORGE_FORM: Form = Form::new(30.0, 36.0, 75.0, 60.0, 0.0);
const RIDGE: Form = Form::new(150.0, 900.0, 0.0, -120.0, 0.0);
const PLATEAU: Form = Form::new(5.0, 420.0, 40.0, 3.0, 0.0);
const TUNNEL: Form = Form::new(2.0, 10.0, 60.0, 60.0, 0.0);
/// What opens after a tunnel: the valley, wide and deep.
const VISTA: Form = Form::new(110.0, 800.0, 10.0, 14.0, 0.4);
const BRIDGE: Form = Form::new(110.0, 500.0, 30.0, -60.0, 0.2);

/// How the train goes through a section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// One S after the other.
    Curves,
    /// One long bend.
    Sweep,
    /// Wide, lazy bends.
    Valley,
    /// The great turn to the left.
    Turn,
    /// Leads to the right, to have room for the turn.
    Gorge,
    /// Nearly straight.
    Straight,
}

/// What the script names: the events of a leg, before their places are known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Gorge,
    Turn(u32),
    Plateau,
    Leap,
    Lookout,
    Tunnel,
    Bridge,
}

#[derive(Clone, Copy, Debug)]
pub struct Section {
    pub from: f64,
    pub to: f64,
    /// Mean fullness, 0..1.
    pub full: f64,
    pub style: Style,
    pub form: Form,
    pub quiet: bool,
    /// -1 (a dip, faster) to 1 (a hill, slower), for a song that does not change itself.
    pub hill: f64,
}

pub struct Script {
    /// One after the other, from 0 to the end of the song.
    pub sections: Vec<Section>,
    pub scenes: Vec<(Scene, f64, f64)>,
    /// When the train takes off and lands.
    pub leap: Option<(f64, f64)>,
    pub bar: f64,
    pub bars: Vec<f64>,
}

/// Bars of the song; without any, one every `BAR` seconds.
fn bars_of(course: &Course, seconds: f64) -> Vec<f64> {
    let mut bars: Vec<f64> = course
        .bars
        .iter()
        .copied()
        .filter(|b| (0.0..seconds).contains(b))
        .collect();
    bars.sort_by(f64::total_cmp);
    if bars.len() < 2 {
        bars = (0..(seconds / BAR).ceil() as usize)
            .map(|i| i as f64 * BAR)
            .collect();
    }
    bars
}

fn nearest(bars: &[f64], t: f64) -> f64 {
    let far = |a: &f64, b: &f64| (a - t).abs().total_cmp(&(b - t).abs());
    bars.iter().copied().min_by(far).unwrap_or(t)
}

/// The silences, from bar to bar.
fn breaks(heard: &Heard, bars: &[f64]) -> Vec<(f64, f64)> {
    let mut found = Vec::new();
    let mut since = None;
    for (i, quiet) in heard.quiet.iter().enumerate() {
        let t = i as f64 * STEP;
        match (since, *quiet) {
            (None, true) => since = Some(t),
            (Some(from), false) => {
                since = None;
                if from > LEAD_IN && t - from > BREAK_LEAST && t < heard.seconds - TAIL {
                    let (from, to) = (nearest(bars, from), nearest(bars, t + 0.4));
                    if to - from > 2.0 {
                        found.push((from, to));
                    }
                }
            }
            _ => {}
        }
    }
    found
}

fn mean(heard: &Heard, from: f64, to: f64) -> f64 {
    let (a, b) = ((from / STEP) as usize, (to / STEP) as usize);
    let part = &heard.full[a.min(heard.full.len() - 1)..b.clamp(a + 1, heard.full.len())];
    part.iter().sum::<f64>() / part.len() as f64
}

/// Cuts `from..to` at bars into sections and adds them to `out`.
fn cut(out: &mut Vec<(f64, f64)>, bars: &[f64], (from, to): (f64, f64), rng: &mut Rng) {
    let mut at = from;
    loop {
        let wanted = at + rng.between(SECTION_LEAST, SECTION_MOST);
        let next = nearest(bars, wanted);
        if next <= at + REST || to - next < REST {
            if to - at > SECTION_MOST + REST {
                out.push((at, wanted));
                at = wanted;
                continue;
            }
            out.push((at, to));
            return;
        }
        out.push((at, next));
        at = next;
    }
}

/// The sections of the song, the silences among them marked.
fn sections(heard: &Heard, bars: &[f64], rng: &mut Rng) -> Vec<Section> {
    let breaks = breaks(heard, bars);
    let mut marks = vec![(0.0, false)];
    for (from, to) in &breaks {
        marks.push((*from, true));
        marks.push((*to, false));
    }
    marks.push((heard.seconds, false));

    let mut out = Vec::new();
    for pair in marks.windows(2) {
        let ((from, quiet), (to, _)) = (pair[0], pair[1]);
        if to - from < 0.5 {
            continue;
        }
        let mut parts = Vec::new();
        if quiet {
            parts.push((from, to));
        } else {
            cut(&mut parts, bars, (from, to), rng);
        }
        out.extend(parts.into_iter().map(|(from, to)| {
            let full = mean(heard, from, to);
            let quiet = quiet || full < 0.2;
            Section {
                from,
                to,
                full,
                style: Style::Straight,
                form: if quiet { PLATEAU } else { CALM },
                quiet,
                hill: 0.0,
            }
        }));
    }
    out
}

/// The way's ordinary sections: never the same style twice in a row.
fn dress(sections: &mut [Section], flat: f64, rng: &mut Rng) {
    const STYLES: [Style; 3] = [Style::Curves, Style::Sweep, Style::Valley];
    let mut last = rng.below(STYLES.len());
    let mut up = 1.0;
    for s in sections.iter_mut() {
        if s.quiet {
            continue;
        }
        last = (last + 1 + rng.below(STYLES.len() - 1)) % STYLES.len();
        s.style = STYLES[last];
        up = -up;
        s.hill = flat * up * rng.between(0.4, 1.0);
        s.form = match (s.style, s.full) {
            (_, full) if full < 0.4 => CALM,
            (Style::Valley, _) => DEEP,
            _ => WAY,
        };
    }
}

/// The takeoff after the silence that ends with the greatest rise.
fn leap(heard: &Heard, sections: &[Section], bar: f64) -> Option<(usize, f64, f64)> {
    let at = |t: f64| heard.full[((t.max(0.0) / STEP) as usize).min(heard.full.len() - 1)];
    let fly = (bar * LEAP_BARS).clamp(LEAP_LEAST, LEAP_MOST);
    let after = sections
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0].quiet && !w[1].quiet && w[0].to - w[0].from >= BREAK_LEAST);
    let after = after.filter(|(_, w)| w[0].to > LEAD_IN && w[1].to - w[1].from > fly + 4.0);
    let rise = |t: f64| at(t + 1.2) - at(t - 1.0);
    let best = after.max_by(|(_, a), (_, b)| rise(a[0].to).total_cmp(&rise(b[0].to)))?;
    let from = best.1[0].to;
    Some((best.0 + 1, from, from + fly))
}

fn plain(s: &Section) -> bool {
    !s.quiet && matches!(s.style, Style::Curves | Style::Sweep | Style::Valley)
}

fn busy(scenes: &[(Scene, f64, f64)], s: &Section) -> bool {
    scenes.iter().any(|(_, a, b)| *a < s.to && *b > s.from)
}

/// The fullest sections, spread over the song, become the great turns. The section before
/// each leads to the right and ends in a gorge.
fn turns(
    sections: &mut [Section],
    scenes: &mut Vec<(Scene, f64, f64)>,
    seconds: f64,
    rng: &mut Rng,
) {
    // Both need time to swing.
    // What follows a silence is left to its sight.
    let free = |i: usize| {
        let s = &sections[i];
        let opening = i > 0 && sections[i - 1].quiet;
        !opening && plain(s) && !busy(scenes, s) && s.to - s.from >= TURN_LEAST
    };
    let mut order: Vec<(f64, usize)> = (1..sections.len())
        .filter(|&i| free(i) && free(i - 1) && sections[i].full >= TURN_FULL)
        .filter(|&i| sections[i].from > TURN_FROM && sections[i].from < seconds - TURN_LEFT)
        .map(|i| (sections[i].full + rng.between(0.0, 0.08), i))
        .collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut chosen: Vec<usize> = Vec::new();
    for (_, i) in order {
        let far = |j: &usize| (sections[i].from - sections[*j].from).abs() > TURN_APART;
        if chosen.len() < TURNS && chosen.iter().all(far) {
            chosen.push(i);
        }
    }
    chosen.sort_unstable();

    // From the back: splitting a section shifts those behind it.
    for (nth, i) in chosen.into_iter().enumerate().rev() {
        let s = &mut sections[i];
        (s.style, s.form) = (Style::Turn, TURN);
        scenes.push((Scene::Turn(nth as u32), s.from, s.to));
        let before = &mut sections[i - 1];
        before.style = Style::Gorge;
        scenes.push((
            Scene::Gorge,
            (before.to - GORGE).max(before.from),
            before.to,
        ));
    }
}

/// A lookout, a tunnel into the light or a long bridge, by turns.
struct Sights(usize);

impl Sights {
    fn next(&mut self) -> (Scene, Form, f64) {
        self.0 += 1;
        match self.0 % 3 {
            0 => (Scene::Lookout, RIDGE, 12.0),
            1 => (Scene::Tunnel, TUNNEL, 7.0),
            _ => (Scene::Bridge, BRIDGE, 13.0),
        }
    }
}

/// Puts a sight at the beginning of section `i`, the rest of it stays as it is.
fn show(
    sections: &mut Vec<Section>,
    scenes: &mut Vec<(Scene, f64, f64)>,
    i: usize,
    sights: &mut Sights,
) {
    let (scene, form, seconds) = sights.next();
    let s = sections[i];
    let to = (s.from + seconds).min(s.to);
    let mut sight = s;
    (sight.to, sight.form, sight.style) = (to, form, Style::Straight);
    if scene == Scene::Lookout {
        sight.style = Style::Sweep;
    }
    scenes.push((scene, s.from, to));
    sections[i] = sight;
    if s.to - to > 0.5 {
        sections.insert(i + 1, Section { from: to, ..s });
    }
    if scene != Scene::Tunnel {
        return;
    }
    if let Some(after) = sections.get_mut(i + 1).filter(|after| plain(after)) {
        after.form = VISTA;
    }
}

/// A sight where a silence opens (unless the train leaps out of it), and wherever nothing
/// else happens for long.
fn openings(sections: &mut Vec<Section>, scenes: &mut Vec<(Scene, f64, f64)>, sights: &mut Sights) {
    let mut last = 0.0;
    let mut i = 0;
    while i < sections.len() {
        let s = sections[i];
        let opening = i > 0 && sections[i - 1].quiet;
        if s.quiet || busy(scenes, &s) {
            last = s.to;
        } else if plain(&s) && (opening || s.from - last > DULL && s.to - s.from > 8.0) {
            show(sections, scenes, i, sights);
            last = sections[i].to;
        }
        i += 1;
    }
}

/// The gorge's walls stand where its scene is, the rest of its section stays open.
fn wall(sections: &mut Vec<Section>, scenes: &[(Scene, f64, f64)]) {
    let gorges = scenes.iter().filter(|(s, ..)| *s == Scene::Gorge);
    for &(_, from, to) in gorges {
        let Some(i) = sections.iter().position(|s| (s.to - to).abs() < STEP) else {
            continue;
        };
        let s = sections[i];
        let mut gorge = s;
        (gorge.from, gorge.form) = (from, GORGE_FORM);
        sections[i] = gorge;
        if from - s.from > 0.5 {
            sections.insert(i, Section { to: from, ..s });
        }
    }
}

/// One plateau for each silence, however many sections it was cut into.
fn plateaus(sections: &[Section]) -> Vec<(Scene, f64, f64)> {
    let mut out: Vec<(Scene, f64, f64)> = Vec::new();
    for s in sections.iter().filter(|s| s.quiet) {
        match out.last_mut() {
            Some((_, _, to)) if *to == s.from => *to = s.to,
            _ => out.push((Scene::Plateau, s.from, s.to)),
        }
    }
    out
}

pub fn write(course: &Course, heard: &Heard, energy: f64, rng: &mut Rng) -> Script {
    let bars = bars_of(course, heard.seconds);
    let mut gaps: Vec<f64> = bars.windows(2).map(|w| w[1] - w[0]).collect();
    gaps.sort_by(f64::total_cmp);
    let bar = gaps.get(gaps.len() / 2).copied().unwrap_or(BAR).max(0.5);

    let mut sections = sections(heard, &bars, rng);
    dress(&mut sections, heard.flat, rng);

    let mut scenes = plateaus(&sections);

    let jump = (energy >= LEAP_ENERGY)
        .then(|| leap(heard, &sections, bar))
        .flatten();
    if let Some((i, from, to)) = jump {
        (sections[i - 1].form, sections[i].form) = (RIDGE, RIDGE);
        sections[i].style = Style::Straight;
        scenes.push((Scene::Leap, from, to));
    }

    let mut seen = Sights(rng.below(3));
    turns(&mut sections, &mut scenes, heard.seconds, rng);
    openings(&mut sections, &mut scenes, &mut seen);
    scenes.sort_by(|a, b| a.1.total_cmp(&b.1));

    wall(&mut sections, &scenes);
    Script {
        sections,
        scenes,
        leap: jump.map(|(_, from, to)| (from, to)),
        bar,
        bars,
    }
}
