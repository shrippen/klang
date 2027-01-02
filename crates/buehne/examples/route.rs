//! Draws the way the planner makes of a course: map, height, speed and events, as SVG.
//!
//!   cargo run --release -p klang-buehne --example route -- <folder> [song.yaml]
//!
//! Without a file it draws the made-up courses. The file holds `loud` (ten values a second,
//! 0..1), `bars` (seconds) and `energy` (0..1).

use std::fmt::Write;
use std::path::Path;

use klang_buehne::route::{Course, End, Event, Kind, Leg, plan};

#[path = "route/courses.rs"]
mod courses;

#[derive(serde::Deserialize)]
struct Song {
    loud: Vec<f32>,
    #[serde(default)]
    bars: Vec<f64>,
    energy: f32,
}

const WIDTH: f64 = 1600.0;
const EDGE: f64 = 60.0;
const MAP: f64 = 620.0;
const PLOT: f64 = 150.0;
const COLOURS: [(&str, &str); 7] = [
    ("gorge", "#8c564b"),
    ("turn", "#d62728"),
    ("plateau", "#1f77b4"),
    ("leap", "#e377c2"),
    ("lookout", "#ff7f0e"),
    ("tunnel", "#222222"),
    ("bridge", "#2ca02c"),
];

fn colour(kind: &Kind) -> &'static str {
    let i = match kind {
        Kind::Gorge => 0,
        Kind::Turn { .. } => 1,
        Kind::Plateau => 2,
        Kind::Leap => 3,
        Kind::Lookout => 4,
        Kind::Tunnel => 5,
        Kind::Bridge => 6,
    };
    COLOURS[i].1
}

fn line(svg: &mut String, points: impl Iterator<Item = (f64, f64)>, stroke: &str, wide: f64) {
    let list: Vec<String> = points.map(|(x, y)| format!("{x:.1},{y:.1}")).collect();
    let _ = writeln!(
        svg,
        "<polyline points='{}' fill='none' stroke='{stroke}' stroke-width='{wide}'/>",
        list.join(" ")
    );
}

fn text(svg: &mut String, x: f64, y: f64, what: &str) {
    let _ = writeln!(svg, "<text x='{x:.0}' y='{y:.0}'>{what}</text>");
}

/// The way seen from above, the axis to the right; coloured by what happens there.
fn map(svg: &mut String, leg: &Leg) {
    let posts = leg.posts();
    let xs = posts.iter().map(|p| p.at.x);
    let zs = posts.iter().map(|p| p.at.z);
    let (x0, x1) = xs.fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let (z0, z1) = zs.fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let scale =
        ((WIDTH - 2.0 * EDGE) / (x1 - x0).max(500.0)).min((MAP - 2.0 * EDGE) / (z1 - z0).max(1.0));
    let place = |x: f64, z: f64| (EDGE + (x - x0) * scale, EDGE + (z - z0) * scale);
    let spot = |t: f64| {
        let at = leg.at(t).at;
        place(at.x, at.z)
    };

    line(
        svg,
        posts.iter().map(|p| place(p.at.x, p.at.z)),
        "#999999",
        3.0,
    );
    for Event { kind, from, to } in leg.events() {
        let steps = ((to - from) * 4.0) as usize + 1;
        let along = (0..=steps).map(|i| spot(from + (to - from) * i as f64 / steps as f64));
        line(svg, along, colour(kind), 5.0);
        if let Kind::Turn { centre, .. } = kind {
            let (x, y) = place(centre.x, centre.z);
            let _ = writeln!(svg, "<path d='M{x} {} l8 14 h-16z' fill='#000'/>", y - 8.0);
        }
    }
    for i in 0..=(leg.seconds() / 30.0) as usize {
        let (x, y) = spot(i as f64 * 30.0);
        let _ = writeln!(svg, "<circle cx='{x:.0}' cy='{y:.0}' r='3'/>");
        text(svg, x + 4.0, y - 4.0, &format!("{}s", i * 30));
    }
    let (x, y) = (EDGE, MAP - 20.0);
    line(
        svg,
        [(x, y), (x + 500.0 * scale, y)].into_iter(),
        "#000",
        3.0,
    );
    text(svg, x, y - 6.0, "500 m · map from above, axis →");
    for (i, (name, colour)) in COLOURS.iter().enumerate() {
        let x = WIDTH - 620.0 + 85.0 * i as f64;
        let _ = writeln!(
            svg,
            "<rect x='{x}' y='12' width='14' height='8' fill='{colour}'/>"
        );
        text(svg, x + 18.0, 20.0, name);
    }
}

/// One value over time in its own strip, the events behind it.
fn plot(svg: &mut String, leg: &Leg, top: f64, name: &str, value: impl Fn(f64) -> f64) {
    let seconds = leg.seconds();
    let values: Vec<(f64, f64)> = (0..=1500)
        .map(|i| seconds * f64::from(i) / 1500.0)
        .map(|t| (t, value(t)))
        .collect();
    let low = values.iter().map(|v| v.1).fold(f64::MAX, f64::min);
    let high = values.iter().map(|v| v.1).fold(f64::MIN, f64::max);
    let x = |t: f64| EDGE + (WIDTH - 2.0 * EDGE) * t / seconds;
    let y = |v: f64| top + PLOT - 20.0 - (PLOT - 40.0) * (v - low) / (high - low).max(1e-3);
    for e in leg.events() {
        let _ = writeln!(
            svg,
            "<rect x='{:.1}' y='{}' width='{:.1}' height='{}' fill='{}' opacity='0.15'/>",
            x(e.from),
            top + 16.0,
            x(e.to) - x(e.from),
            PLOT - 34.0,
            colour(&e.kind)
        );
    }
    line(svg, values.iter().map(|&(t, v)| (x(t), y(v))), "#000", 1.2);
    text(
        svg,
        EDGE,
        top + 12.0,
        &format!("{name}: {low:.1} to {high:.1}"),
    );
    for i in 0..=(seconds / 60.0) as usize {
        text(
            svg,
            x(i as f64 * 60.0),
            top + PLOT - 4.0,
            &format!("{}s", i * 60),
        );
    }
}

fn draw(folder: &Path, name: &str, course: &Course) {
    let started = std::time::Instant::now();
    let leg = plan(course, &End::start(0.0), 7);
    let took = started.elapsed();

    let loud = |t: f64| {
        let i = (t * 10.0) as usize;
        f64::from(
            course
                .loud
                .get(i)
                .or(course.loud.last())
                .copied()
                .unwrap_or(0.0),
        )
    };
    let height = MAP + 5.0 * PLOT;
    let mut svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{WIDTH}' height='{height}' \
         font-family='sans-serif' font-size='12'><rect width='100%' height='100%' fill='#fff'/>\n"
    );
    text(
        &mut svg,
        EDGE,
        20.0,
        &format!("{name}, energy {:.2}", course.energy),
    );
    map(&mut svg, &leg);
    plot(&mut svg, &leg, MAP, "loudness", loud);
    plot(&mut svg, &leg, MAP + PLOT, "height m", |t| leg.at(t).at.y);
    plot(&mut svg, &leg, MAP + 2.0 * PLOT, "speed m/s", |t| {
        f64::from(leg.at(t).speed)
    });
    plot(&mut svg, &leg, MAP + 3.0 * PLOT, "pitch deg", |t| {
        f64::from(leg.at(t).pitch.to_degrees())
    });
    plot(&mut svg, &leg, MAP + 4.0 * PLOT, "bank deg", |t| {
        f64::from(leg.at(t).bank.to_degrees())
    });
    svg.push_str("</svg>\n");
    std::fs::write(folder.join(format!("{name}.svg")), svg).expect("a file");

    let far = leg.end().odo;
    let events: Vec<String> = leg
        .events()
        .iter()
        .map(|e| {
            let kind = format!("{:?}", e.kind);
            let name = kind.split(' ').next().unwrap_or_default().to_owned();
            format!("{name} {:.0}-{:.0}", e.from, e.to)
        })
        .collect();
    let report = format!(
        "{name}: {took:?}, {far:.0} m, {} posts\n  {}\n",
        leg.posts().len(),
        events.join(", ")
    );
    std::io::Write::write_all(&mut std::io::stdout(), report.as_bytes()).expect("stdout");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = Path::new(args.first().expect("a folder"));
    std::fs::create_dir_all(folder).expect("the folder");
    let Some(file) = args.get(1) else {
        for (name, course) in courses::all() {
            draw(folder, name, &course);
        }
        return;
    };

    let file = std::fs::File::open(file).expect("the song");
    let song: Song = serde_norway::from_reader(file).expect("a song");
    let course = Course {
        loud: song.loud,
        bars: song.bars,
        energy: song.energy,
    };
    draw(folder, "song", &course);
}
