//! How one song goes into the next: AudioMuse-AI's plan, a plan made here, or a crossfade.
//!
//! ```text
//!  smart:  server plan? ──no──▶ beats of A's tail + B's head (cached) ──▶ smartmix::plan
//!              │yes                                             │refused
//!              ▼                                                ▼
//!           Plan(server)                                  Crossfade(seconds)
//! ```

use std::path::{Path, PathBuf};

use klang_audiomuse::{FadeStyle, ServerPlan};
use klang_dsp::End;
use klang_dsp::Plan;
use klang_engine::Begin;
use klang_navidrome::Song;
use klang_smartmix::{Clip, EndBeats};
use serde::{Deserialize, Serialize};

use crate::library::Library;
use crate::settings::{AskServer, Mix, MixMode};

/// How the song after the lead joins it.
// One value per transition; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Transition {
    /// Starts the moment the lead ends.
    Gapless,
    /// Equal-power crossfade of this many seconds.
    Crossfade(f64),
    /// A full plan, e.g. a beat-matched smart mix.
    Plan(Plan),
}

impl Transition {
    /// When a source following `lead` begins, the plan both follow, where it starts.
    pub(crate) fn follow(&self, lead: &str) -> (Begin, Option<Plan>, f64) {
        let lead = lead.to_string();
        match self {
            Transition::Gapless => (Begin::AfterEnd(lead), None, 0.0),
            Transition::Crossfade(seconds) => (
                Begin::BeforeEnd {
                    source: lead,
                    seconds: *seconds,
                },
                Some(Plan::crossfade(*seconds, *seconds)),
                0.0,
            ),
            Transition::Plan(plan) => (
                Begin::At {
                    source: lead,
                    at_s: plan.start,
                },
                Some(plan.clone()),
                plan.entry,
            ),
        }
    }
}

const FIRST_TRACK: u32 = 1;
const FIRST_DISC: u32 = 1;

/// Whether `b` is the track right after `a` on their album, also over the end of a disc.
/// An album is one piece: such songs are never faded into each other.
pub(crate) fn album_goes_on(a: &Song, b: &Song) -> bool {
    same_album(a, b) && numbered_on(a, b)
}

/// The same where the numbers do not say so (one missing, a track the library lacks):
/// `listed` gives the album's songs in the library's order.
pub(crate) fn listed_on(
    a: &Song,
    b: &Song,
    listed: impl FnOnce(&str) -> Option<Vec<Song>>,
) -> bool {
    let next_to = |pair: &[Song]| pair[0].id == a.id && pair[1].id == b.id;
    same_album(a, b) && listed(&a.album_id).is_some_and(|songs| songs.windows(2).any(next_to))
}

fn same_album(a: &Song, b: &Song) -> bool {
    !a.album_id.is_empty() && a.album_id == b.album_id
}

fn numbered_on(a: &Song, b: &Song) -> bool {
    let (Some(from), Some(to)) = (a.track, b.track) else {
        return false;
    };
    // Albums of one disc often carry no disc number.
    let disc = |song: &Song| song.disc.unwrap_or(FIRST_DISC);
    match disc(a) == disc(b) {
        true => to == from + 1,
        // Some albums count on over their discs instead of starting anew.
        false => disc(b) == disc(a) + 1 && (to == FIRST_TRACK || to == from + 1),
    }
}

/// Who made the plan of a transition, for modes that show it.
#[derive(Debug, Clone, PartialEq)]
pub enum Made {
    Gapless,
    Crossfade {
        why: String,
    },
    /// AudioMuse-AI's plan: its style and the tempos it measured (beats per minute).
    Server {
        style: FadeStyle,
        tempo_from: Option<f64>,
        tempo_to: Option<f64>,
    },
    Here,
}

/// The server's plan as a transition, with what the server said about it.
fn from_server(planned: ServerPlan) -> (Transition, Made) {
    let made = Made::Server {
        style: planned.style,
        tempo_from: planned.tempo_from,
        tempo_to: planned.tempo_to,
    };

    (Transition::Plan(planned.plan), made)
}

/// One end's analysis as cached: the beats, or why there are none worth mixing on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Analysed {
    Beats(EndBeats),
    Untrusted(String),
}

pub(crate) struct Mixer {
    library: Library,
    beats_dir: PathBuf,
}

impl Mixer {
    pub(crate) fn new(library: Library, cache: &Path) -> Mixer {
        let beats_dir = cache.join("beats");
        // Without the folder analyses are just not kept.
        let _ = std::fs::create_dir_all(&beats_dir);
        Mixer { library, beats_dir }
    }

    /// The transition from `a` into `b`; both files are local. Blocking, can take a minute
    /// when the server plans.
    pub(crate) fn transition(
        &self,
        a: (&Song, &Path),
        b: (&Song, &Path),
        mix: &Mix,
    ) -> (Transition, Made) {
        let fade = |why: String| {
            (
                Transition::Crossfade(mix.crossfade_s),
                Made::Crossfade { why },
            )
        };
        match mix.mode {
            MixMode::Gapless => return (Transition::Gapless, Made::Gapless),
            MixMode::Crossfade => return fade("chosen".into()),
            MixMode::Smart => {}
        }

        if mix.audiomuse == AskServer::Ask && self.library.has_audiomuse() {
            match self.library.server_plan(&a.0.id, &b.0.id) {
                Ok(planned) if planned.plan.is_whole() => return from_server(planned),
                Ok(_) => log::info!("server plan is not whole"),
                Err(why) => log::info!("no server plan: {why}"),
            }
        }

        let tail = || self.beats(a, End::Tail);
        let head = || self.beats(b, End::Head);
        smart((&a.0.title, tail), (&b.0.title, head), mix)
    }

    /// One end's beats, from the cache or analysed now and cached.
    fn beats(&self, (song, path): (&Song, &Path), end: End) -> Result<EndBeats, String> {
        let file = self.beats_dir.join(beats_file(&song.id, end));
        let cached = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_norway::from_str::<Analysed>(&text).ok());

        let analysed = match cached {
            Some(analysed) => analysed,
            None => {
                let analysed = analyse(song, path, end)?;
                if let Ok(text) = serde_norway::to_string(&analysed) {
                    let _ = std::fs::write(&file, text);
                }
                analysed
            }
        };
        match analysed {
            Analysed::Beats(beats) => Ok(beats),
            Analysed::Untrusted(why) => Err(why),
        }
    }
}

/// The file name of one end's beats.
fn beats_file(id: &str, end: End) -> String {
    format!("{}-{}.yaml", crate::names::safe(id), end_name(end))
}

/// A smart mix of two local files, analysed fresh, without server or cache.
pub(crate) fn plan_files(a: &Path, b: &Path, mix: &Mix) -> (Transition, Made) {
    let song = |path: &Path| Song {
        id: path.display().to_string(),
        title: path.display().to_string(),
        ..Default::default()
    };
    let beats = |path: &Path, end| match analyse(&song(path), path, end)? {
        Analysed::Beats(beats) => Ok(beats),
        Analysed::Untrusted(why) => Err(why),
    };
    let tail = || beats(a, End::Tail);
    let head = || beats(b, End::Head);
    smart(("A", tail), ("B", head), mix)
}

/// The planning step both ways share: a plan from A's tail and B's head, each named for
/// the reason a crossfade gives when its beats are missing or the planner refuses. B's
/// head is analysed only once A's tail has beats.
fn smart(
    (a, tail): (&str, impl FnOnce() -> Result<EndBeats, String>),
    (b, head): (&str, impl FnOnce() -> Result<EndBeats, String>),
    mix: &Mix,
) -> (Transition, Made) {
    let fade = |why: String| {
        (
            Transition::Crossfade(mix.crossfade_s),
            Made::Crossfade { why },
        )
    };
    let tail = match tail() {
        Ok(beats) => beats,
        Err(why) => return fade(format!("end of {a}: {why}")),
    };
    let head = match head() {
        Ok(beats) => beats,
        Err(why) => return fade(format!("start of {b}: {why}")),
    };
    match klang_smartmix::plan(&tail, &head, &mix.style) {
        Ok(plan) => (Transition::Plan(plan), Made::Here),
        Err(why) => fade(why.to_string()),
    }
}

fn end_name(end: End) -> &'static str {
    match end {
        End::Head => "head",
        End::Tail => "tail",
    }
}

/// Decodes the excerpt and analyses it. A decode failure is not cached: it may be passing.
fn analyse(song: &Song, path: &Path, end: End) -> Result<Analysed, String> {
    let excerpt = klang_engine::excerpt(path, end, klang_smartmix::EXCERPT_SECONDS)
        .map_err(|e| e.to_string())?;
    let clip = Clip {
        mono: excerpt.mono,
        rate: excerpt.rate,
        start: excerpt.start,
    };
    let tag = song.bpm.filter(|bpm| *bpm > 0).map(|bpm| bpm as f32);

    Ok(match klang_smartmix::analyse(&clip, end, tag) {
        Ok(beats) => Analysed::Beats(beats),
        Err(why) => Analysed::Untrusted(why.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beats_cannot_leave_their_folder() {
        for id in ["../../etc/x", "a/b", "/etc/x"] {
            let name = beats_file(id, End::Tail);
            assert!(!name.contains(['/', '\\']), "{id:?} -> {name}");
        }
        assert_eq!(
            beats_file("aB3_-", End::Tail),
            format!("aB3_--{}.yaml", end_name(End::Tail))
        );
    }

    #[test]
    fn the_servers_style_and_tempos_reach_the_report() {
        let planned = ServerPlan {
            plan: Plan::crossfade(100.0, 8.0),
            style: FadeStyle::EqBlend,
            tempo_from: Some(90.0),
            tempo_to: None,
        };
        let (transition, made) = from_server(planned);
        assert!(matches!(transition, Transition::Plan(_)));
        assert_eq!(
            made,
            Made::Server {
                style: FadeStyle::EqBlend,
                tempo_from: Some(90.0),
                tempo_to: None,
            }
        );
    }

    #[test]
    fn an_album_goes_on_with_its_next_track_only() {
        let song = |album: &str, disc, track| Song {
            album_id: album.into(),
            disc,
            track,
            ..Song::default()
        };
        let a = song("x", None, Some(3));
        let goes_on = album_goes_on;
        assert!(goes_on(&a, &song("x", None, Some(4))));
        assert!(goes_on(&a, &song("x", Some(2), Some(1))), "next disc");
        let on = song("x", Some(2), Some(4));
        assert!(goes_on(&a, &on), "next disc, counted on");

        for (other, why) in [
            (song("x", None, Some(5)), "a track left out"),
            (song("x", None, Some(2)), "backwards"),
            (song("x", None, Some(3)), "itself"),
            (song("x", Some(2), Some(5)), "into the next disc's middle"),
            (song("x", Some(3), Some(1)), "a disc left out"),
            (song("y", None, Some(4)), "another album"),
            (song("x", None, None), "no number"),
        ] {
            assert!(!goes_on(&a, &other), "{why}");
        }
        let loose = song("", None, Some(1));
        assert!(!goes_on(&loose, &song("", None, Some(2))), "no album");
    }

    #[test]
    fn an_album_goes_on_over_a_gap_in_its_numbers() {
        let song = |id: &str, track| Song {
            id: id.into(),
            album_id: "x".into(),
            track,
            ..Song::default()
        };
        // The library has no track 3, and one song without a number.
        let album = [
            song("loose", None),
            song("1", Some(1)),
            song("2", Some(2)),
            song("4", Some(4)),
            song("5", Some(5)),
        ];
        let goes_on = |a: &Song, b: &Song| listed_on(a, b, |_| Some(album.to_vec()));
        assert!(goes_on(&album[2], &album[3]), "a track the library lacks");
        assert!(goes_on(&album[0], &album[1]), "from one without a number");
        assert!(!goes_on(&album[1], &album[3]), "a track left out");
        assert!(!goes_on(&album[3], &album[2]), "backwards");
    }

    #[test]
    fn without_the_tail_the_head_is_not_analysed() {
        let tail = || Err("no beat".to_string());
        let head = || -> Result<EndBeats, String> { panic!("the head was analysed") };
        let (transition, made) = smart(("A", tail), ("B", head), &Mix::default());
        assert!(matches!(transition, Transition::Crossfade(_)));
        assert_eq!(
            made,
            Made::Crossfade {
                why: "end of A: no beat".into()
            }
        );
    }
}
