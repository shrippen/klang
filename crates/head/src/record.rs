//! One look of the camera as numbers: what the example `head --record` writes, and what a test
//! plays through `follow.rs` again. Never a picture.
//!
//! ```text
//!  camera: {width: 640, height: 480, fps: 30}
//!  sections:
//!  - name: geradeaus
//!    looks:
//!    - {taken: 1.2000, done: 1.2140, sure: 0.998, camera: [1.0, -9.0, 0.5], measured: ...}
//!    - {taken: 1.2333, done: 1.2470, sure: 0.120, lost: true, measured: null, heard: [...]}
//! ```
//! Times in seconds since the tracker began, angles in degrees: yaw, pitch, roll.

use klang_dsp::Head;

/// A camera's pictures, as its driver names them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Format {
    pub width: u32,
    pub height: u32,
    /// Pictures a second.
    pub fps: f32,
}

impl Format {
    /// The head of a recording; its sections follow.
    pub fn yaml(&self) -> String {
        let Format { width, height, fps } = self;
        format!("camera: {{width: {width}, height: {height}, fps: {fps}}}\nsections:\n")
    }
}

/// What one look gave, and what the music got of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glance {
    /// When the picture was taken, and when it was worked out.
    pub taken: f64,
    pub done: f64,
    /// How the head stands before the camera; none where no face was found.
    pub camera: Option<Head>,
    /// The same against the front; none before there is one.
    pub measured: Option<Head>,
    /// How sure the points model was of a face, 0 to 1.
    pub sure: f32,
    /// The direction from the face to the camera, in the camera's frame; not written down.
    pub toward: [f32; 3],
    /// What the music got.
    pub heard: Head,
    pub format: Format,
}

impl Glance {
    /// The look as one line of a section.
    pub fn yaml(&self) -> String {
        let angles = |head: Head| {
            let [yaw, pitch, roll] = [head.yaw, head.pitch, head.roll].map(f32::to_degrees);
            format!("[{yaw:.2}, {pitch:.2}, {roll:.2}]")
        };
        let seen = match self.camera {
            Some(head) => format!("camera: {}", angles(head)),
            None => "lost: true".into(),
        };
        let measured = self.measured.map_or("null".into(), angles);
        let Glance {
            taken, done, sure, ..
        } = self;
        let heard = angles(self.heard);
        format!(
            "  - {{taken: {taken:.4}, done: {done:.4}, sure: {sure:.3}, {seen}, \
             measured: {measured}, heard: {heard}}}\n"
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::follow::Follow;
    use crate::turn::tests::turned;

    /// A look as read back: its times and the head before the camera.
    pub(crate) struct Look {
        pub(crate) taken: f64,
        pub(crate) done: f64,
        pub(crate) camera: Option<[f32; 3]>,
        pub(crate) sure: f32,
    }

    /// How a section went when played through `follow.rs`, in degrees of yaw.
    #[derive(Debug, Default)]
    struct Told {
        name: String,
        looks: usize,
        lost: usize,
        /// The most the music was behind the measured angle.
        behind: f32,
        /// The largest change of the music from one look to the next.
        step: f32,
        /// How far the music went past everything measured and the front.
        over: f32,
    }

    fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
        let rest = &line[line.find(&format!("{key}: "))? + key.len() + 2..];
        let end = match rest.starts_with('[') {
            true => rest.find(']')? + 1,
            false => rest.find([',', '}'])?,
        };
        Some(&rest[..end])
    }

    fn look(line: &str) -> Option<Look> {
        let number = |key| field(line, key)?.parse().ok();
        let angles = |text: &str| {
            let mut parts = text.trim_matches(['[', ']']).split(", ");
            let mut next = || parts.next()?.parse::<f32>().ok();
            Some([next()?, next()?, next()?])
        };
        Some(Look {
            taken: number("taken")?,
            done: number("done")?,
            // "camera: " stands for the angles; a lost look has none.
            camera: field(line, "camera").and_then(angles),
            sure: number("sure")? as f32,
        })
    }

    /// The sections of a recording, each with its looks.
    pub(crate) fn sections(text: &str) -> Vec<(String, Vec<Look>)> {
        let mut sections: Vec<(String, Vec<Look>)> = Vec::new();
        for line in text.lines() {
            if let Some(name) = line.strip_prefix("- name: ") {
                sections.push((name.into(), Vec::new()));
                continue;
            }
            let Some((_, looks)) = sections.last_mut() else {
                continue;
            };
            if line.starts_with("  - {") {
                looks.push(look(line).unwrap_or_else(|| panic!("not a look: {line}")));
            }
        }
        sections
    }

    /// Plays the recording through `follow.rs` as the tracker would.
    fn replayed(text: &str) -> Vec<Told> {
        let mut follow = Follow::default();
        let mut was = 0.0f32;
        sections(text)
            .into_iter()
            .map(|(name, looks)| {
                let mut told = Told {
                    name,
                    looks: looks.len(),
                    ..Told::default()
                };
                let (mut low, mut high) = (0.0f32, 0.0f32);
                let (mut least, mut most) = (0.0f32, 0.0f32);
                for look in looks {
                    let turn = look.camera.map(|[y, p, r]| turned(y, p, r));
                    let age = look.done - look.taken;
                    let heard = follow
                        .step_aged(look.done, age, turn, look.sure)
                        .yaw
                        .to_degrees();
                    told.lost += usize::from(turn.is_none());
                    told.step = told.step.max((heard - was).abs());
                    was = heard;
                    (least, most) = (least.min(heard), most.max(heard));
                    let Some(measured) = follow.measured() else {
                        continue;
                    };
                    let measured = measured.yaw.to_degrees();
                    (low, high) = (low.min(measured), high.max(measured));
                    told.behind = told.behind.max((measured - heard).abs());
                }
                told.over = (most - high).max(low - least).max(0.0);
                told
            })
            .collect()
    }

    fn report(told: &Told) -> String {
        let Told {
            name,
            looks,
            lost,
            behind,
            step,
            over,
        } = told;
        format!(
            "{name}: {looks} Blicke, {lost} verloren, Rückstand {behind:.1}°, \
             größter Schritt {step:.1}°, Überschießen {over:.1}°"
        )
    }

    /// A recording as the example writes it: still, then a smooth turn to 30°, then gone.
    fn made() -> String {
        let format = Format {
            width: 640,
            height: 480,
            fps: 30.0,
        };
        let glance = |frame: u32, yaw: Option<f32>| {
            let taken = f64::from(frame) / 30.0;
            let head = yaw.map(|yaw| Head {
                yaw: yaw.to_radians(),
                ..Head::default()
            });
            Glance {
                taken,
                done: taken + 0.015,
                camera: head,
                measured: head,
                sure: if yaw.is_some() { 1.0 } else { 0.1 },
                toward: [0.0, 1.0, 0.0],
                heard: Head::default(),
                format,
            }
        };
        let mut text = format.yaml();
        text += "- name: geradeaus\n  looks:\n";
        (0..60).for_each(|frame| text += &glance(frame, Some(0.0)).yaml());
        text += "- name: rechts\n  looks:\n";
        (60..150).for_each(|frame| {
            let part = ((frame - 60) as f32 / 30.0).min(1.0);
            text += &glance(frame, Some(30.0 * part * part * (3.0 - 2.0 * part))).yaml();
        });
        text += "- name: hand\n  looks:\n";
        (150..180).for_each(|frame| text += &glance(frame, None).yaml());
        text
    }

    #[test]
    fn a_recording_plays_through_follow() {
        let text = made();
        assert!(text.starts_with("camera: {width: 640, height: 480, fps: 30}\n"));
        let told = replayed(&text);
        let names: Vec<_> = told.iter().map(|told| told.name.as_str()).collect();
        assert_eq!(names, ["geradeaus", "rechts", "hand"]);
        let [still, right, hand] = &told[..] else {
            panic!("three sections");
        };
        assert_eq!((still.looks, still.lost, hand.lost), (60, 0, 30));
        assert!(still.step < 0.1 && still.behind < 0.1, "{still:?}");
        assert!((1.0..3.0).contains(&right.step), "{right:?}");
        assert!(right.behind < 4.0 && right.over < 1.0, "{right:?}");
        assert!(hand.step < 2.1, "{hand:?}");
    }

    /// `KLANG_HEAD_RECORD=aufnahme.yaml cargo test -p klang-head replay_a_recording -- --nocapture`
    #[test]
    #[allow(clippy::print_stdout)]
    fn replay_a_recording() {
        let Ok(path) = std::env::var("KLANG_HEAD_RECORD") else {
            return;
        };
        let text = std::fs::read_to_string(&path).expect("the recording");
        let told = replayed(&text);
        assert!(!told.is_empty(), "no sections in {path}");
        told.iter().for_each(|told| println!("{}", report(told)));
    }
}
