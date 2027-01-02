//! How one song goes into the next: AudioMuse-AI's plan, a plan made here, or a crossfade.
//!
//! ```text
//!  smart:  server plan? ──no──▶ beats of A's tail + B's head (cached) ──▶ smartmix::plan
//!              │yes                                             │refused
//!              ▼                                                ▼
//!           Plan(server)                                  Crossfade(seconds)
//! ```

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use klang_audiomuse::{FadeStyle, ServerPlan};
use klang_dsp::End;
use klang_dsp::{Plan, WayBack};
use klang_engine::Begin;
use klang_navidrome::Song;
use klang_smartmix::EndBeats;

use crate::kept::{self, Slot};
use crate::library::Library;
use crate::settings::{AskServer, Mix, MixMode};
use crate::verdict::{self, Verdict};

/// Of the kept beats of the songs' ends. It goes up when `klang_smartmix` analyses an end
/// otherwise, or what is kept means something else.
const BEATS_VERSION: u32 = 5;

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
    /// A skip's plan from a bar on, and the way back of the song coming in to its tempo.
    OnBeat(Plan, Option<WayBack>),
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
            Transition::Plan(plan) | Transition::OnBeat(plan, _) => (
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
    same_album(a, b) && listed(&a.album_id).is_some_and(|songs| next_to(&songs, a, b))
}

/// Whether `b` may be the song that follows `a` on their album; in doubt (the album's list
/// does not come) it may. Nothing is put between two such songs.
pub(crate) fn may_join(a: &Song, b: &Song, listed: impl FnOnce(&str) -> Option<Vec<Song>>) -> bool {
    let unlisted = || listed(&a.album_id).is_none_or(|songs| next_to(&songs, a, b));
    album_goes_on(a, b) || (same_album(a, b) && unlisted())
}

fn next_to(songs: &[Song], a: &Song, b: &Song) -> bool {
    songs
        .windows(2)
        .any(|pair| pair[0].id == a.id && pair[1].id == b.id)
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
    /// The same, the next song moved by this many semitones for the mix.
    HereShifted {
        semitones: i8,
    },
}

/// The semitones a pitch moved by `factor` on its frequencies lies off.
pub(crate) fn semitones(factor: f64) -> i8 {
    (12.0 * factor.log2()).round() as i8
}

impl Made {
    /// What to say of a plan made here.
    pub(crate) fn here(plan: &Plan) -> Made {
        match plan.pitch {
            Some(way) => Made::HereShifted {
                semitones: semitones(f64::from(way.from)),
            },
            None => Made::Here,
        }
    }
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

pub(crate) struct Mixer {
    library: Library,
    beats_dir: PathBuf,
    /// Held while an end is analysed.
    turn: Mutex<()>,
}

impl Mixer {
    pub(crate) fn new(library: Library, cache: &Path) -> Mixer {
        let beats_dir = kept::folder(cache, "beats", BEATS_VERSION);
        Mixer {
            library,
            beats_dir,
            turn: Mutex::default(),
        }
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
        let next_s = Some(f64::from(b.0.duration_s));
        smart((&a.0.title, tail), (&b.0.title, head), mix, next_s)
    }

    /// The beats of the start of `song`, for a skip on the beat; `None` without any.
    pub(crate) fn head(&self, song: &Song, path: &Path) -> Option<EndBeats> {
        let beats = self.beats((song, path), End::Head);
        beats
            .inspect_err(|why| log::info!("start of {}: {why}", song.title))
            .ok()
    }

    /// One end's beats, from the cache or analysed now and cached.
    fn beats(&self, (song, path): (&Song, &Path), end: End) -> Result<EndBeats, String> {
        // One at a time: the plan and the skip ask for the same start at once.
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let slot = Slot::part(&self.beats_dir, &song.id, end_name(end));
        let verdict = match slot.read().filter(is_whole) {
            Some(kept) => kept,
            None => {
                let analysed = analyse(song, path, end)?;
                slot.write(&analysed);
                analysed
            }
        };
        verdict.result()
    }
}

/// A file cut off at a line's end still reads: an end has one loudness for each bar from
/// one downbeat to the next.
fn is_whole(kept: &Verdict<EndBeats>) -> bool {
    match kept {
        Verdict::Beats(beats) | Verdict::Pulse(beats) => {
            beats.loudness_db.len() + 1 == beats.downbeats.len()
        }
        Verdict::Untrusted(_) => true,
    }
}

/// A smart mix of two local files, analysed fresh, without server or cache.
pub(crate) fn plan_files(a: &Path, b: &Path, mix: &Mix) -> (Transition, Made) {
    let song = |path: &Path| Song {
        id: path.display().to_string(),
        title: path.display().to_string(),
        ..Default::default()
    };
    let beats = |path: &Path, end| analyse(&song(path), path, end)?.result();
    let tail = || beats(a, End::Tail);
    let head = || beats(b, End::Head);
    smart(("A", tail), ("B", head), mix, None)
}

/// The planning step both ways share: a plan from A's tail and B's head, each named for
/// the reason a crossfade gives when its beats are missing or the planner refuses. B's
/// head is analysed only once A's tail has beats.
fn smart(
    (a, tail): (&str, impl FnOnce() -> Result<EndBeats, String>),
    (b, head): (&str, impl FnOnce() -> Result<EndBeats, String>),
    mix: &Mix,
    next_s: Option<f64>,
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
    match klang_smartmix::plan(&tail, &head, &mix.style, next_s) {
        Ok(plan) => {
            let made = Made::here(&plan);
            (Transition::Plan(plan), made)
        }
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
fn analyse(song: &Song, path: &Path, end: End) -> Result<Verdict<EndBeats>, String> {
    let excerpt = klang_engine::excerpt(path, end, klang_smartmix::EXCERPT_SECONDS)
        .map_err(|e| e.to_string())?;
    let beats = klang_smartmix::analyse(&verdict::clip(excerpt), end, verdict::tempo_tag(song));
    Ok(Verdict::of(beats))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 11_025;

    /// A mixer over an empty cache folder of its own, without servers.
    fn mixer() -> (tempfile::TempDir, Mixer) {
        let dir = tempfile::tempdir().unwrap();
        let settings = crate::Settings::default();
        let history = dir.path().join("history.yaml");
        let library = Library::open(&settings, dir.path(), history).unwrap();
        let mixer = Mixer::new(library, dir.path());
        (dir, mixer)
    }

    /// `samples` as a 16-bit mono WAV file.
    fn wav(path: &Path, samples: &[f32]) {
        let data = samples.len() as u32 * 2;
        let mut bytes = b"RIFF".to_vec();
        bytes.extend((36 + data).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16u32.to_le_bytes());
        bytes.extend([1, 0, 1, 0]);
        bytes.extend(RATE.to_le_bytes());
        bytes.extend((RATE * 2).to_le_bytes());
        bytes.extend([2, 0, 16, 0]);
        bytes.extend(b"data");
        bytes.extend(data.to_le_bytes());
        for sample in samples {
            bytes.extend(((sample.clamp(-1.0, 1.0) * 32_000.0) as i16).to_le_bytes());
        }
        std::fs::write(path, bytes).unwrap();
    }

    /// A minute of thumps at 120 beats a minute, the first of each bar louder, a snare on
    /// beats 2 and 4: without it the bar's first beat is not sure.
    fn thumps() -> Vec<f32> {
        let beat = RATE as usize / 2;
        let ring = RATE as usize / 8;
        let mut out = vec![0.0; RATE as usize * 60];
        for (index, from) in (0..out.len() - ring).step_by(beat).enumerate() {
            let gain = if index % 4 == 0 { 1.0 } else { 0.5 };
            for n in 0..ring {
                let t = n as f32 / RATE as f32;
                out[from + n] = gain * (std::f32::consts::TAU * 60.0 * t).sin() * (-t * 25.0).exp();
            }
        }
        add_snares(&mut out, beat);
        out
    }

    fn add_snares(out: &mut [f32], beat: usize) {
        let ring = RATE as usize / 8;
        let mut noise = 12_345u32;
        for from in (beat..out.len() - ring).step_by(beat * 2) {
            for n in 0..ring {
                noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let hiss = (noise >> 16) as f32 / 32_768.0 - 1.0;
                out[from + n] += 0.5 * hiss * (1.0 - n as f32 / ring as f32);
            }
        }
    }

    fn beats_folder() -> String {
        format!("beats-{BEATS_VERSION}")
    }

    fn beats(mixer: &Mixer, path: &Path) -> Result<EndBeats, String> {
        let song = Song {
            id: "s".into(),
            ..Song::default()
        };
        mixer.beats((&song, path), End::Tail)
    }

    /// Files as klang wrote them before; no audio is needed to read them.
    #[test]
    fn kept_beats_of_an_old_file_are_read() {
        let (dir, mixer) = mixer();
        let file = dir.path().join(beats_folder()).join("s-tail.yaml");
        let gone = dir.path().join("no-such.wav");

        std::fs::write(
            &file,
            "!beats\nbpm: 120.0\nconfidence: 0.75\nresidual_ms: 4.25\n\
             downbeat_confidence: 0.5\nkey:\n  tonic: 9\n  mode: minor\n\
             downbeats:\n- 10.5\n- 12.5\nloudness_db:\n- -14.5\n",
        )
        .unwrap();
        let kept = beats(&mixer, &gone);
        std::fs::write(&file, "!untrusted no steady beat\n").unwrap();
        let none = beats(&mixer, &gone);

        let kept = kept.expect("the old file is read");
        assert_eq!((kept.bpm, kept.downbeats), (120.0, vec![10.5, 12.5]));
        assert_eq!(none, Err("no steady beat".to_string()));
    }

    /// Cut off at a line's end it still reads, with a bar's loudness missing.
    #[test]
    fn a_kept_end_short_of_a_loudness_is_not_read() {
        let (dir, mixer) = mixer();
        let file = dir.path().join(beats_folder()).join("s-tail.yaml");
        std::fs::write(
            &file,
            "!beats\nbpm: 120.0\nconfidence: 0.75\nresidual_ms: 4.25\n\
             downbeat_confidence: 0.5\nkey: null\n\
             downbeats:\n- 10.5\n- 12.5\n- 14.5\nloudness_db:\n- -14.5\n",
        )
        .unwrap();

        // Analysed anew, which fails without the audio.
        let read = beats(&mixer, &dir.path().join("no-such.wav"));

        assert!(read.is_err(), "{read:?}");
    }

    /// Version 1 heard keys with other profiles: its files are analysed anew.
    #[test]
    fn a_key_kept_by_version_1_is_not_used() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("beats-1");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("s-tail.yaml"), "!untrusted kept by version 1\n").unwrap();

        let settings = crate::Settings::default();
        let history = dir.path().join("history.yaml");
        let library = Library::open(&settings, dir.path(), history).unwrap();
        let mixer = Mixer::new(library, dir.path());
        let read = beats(&mixer, &dir.path().join("no-such.wav"));

        assert_ne!(read, Err("kept by version 1".to_string()));
        assert!(!old.exists());
    }

    #[test]
    fn a_verdict_is_written_and_read_again() {
        let (dir, mixer) = mixer();
        let file = dir.path().join(beats_folder()).join("s-tail.yaml");
        let audio = dir.path().join("silence.wav");
        wav(&audio, &vec![0.0; RATE as usize]);

        let first = beats(&mixer, &audio);
        let text = std::fs::read_to_string(&file).unwrap();
        let again = beats(&mixer, &dir.path().join("no-such.wav"));

        let why = first.expect_err("silence has no beat");
        assert_eq!(text, format!("!untrusted {why}\n"));
        assert_eq!(again, Err(why));
    }

    #[test]
    fn found_beats_are_written_and_read_again() {
        let (dir, mixer) = mixer();
        let audio = dir.path().join("thumps.wav");
        wav(&audio, &thumps());

        let first = beats(&mixer, &audio);
        let text =
            std::fs::read_to_string(dir.path().join(beats_folder()).join("s-tail.yaml")).unwrap();
        let again = beats(&mixer, &dir.path().join("no-such.wav"));

        assert!(first.is_ok(), "{first:?}");
        assert!(text.starts_with("!beats\nbpm: "), "{text}");
        assert_eq!(again, first);
    }

    #[test]
    fn a_broken_or_empty_beats_file_is_analysed_anew() {
        let (dir, mixer) = mixer();
        let file = dir.path().join(beats_folder()).join("s-tail.yaml");
        let audio = dir.path().join("silence.wav");
        wav(&audio, &vec![0.0; RATE as usize]);

        for broken in ["", "!beats [", "!beats\nbpm: 1.0\n", "nonsense"] {
            std::fs::write(&file, broken).unwrap();
            // Without audio there is no verdict, and the file stays as it is.
            let without = beats(&mixer, &dir.path().join("no-such.wav"));
            assert!(without.is_err(), "{broken:?}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);

            assert!(beats(&mixer, &audio).is_err(), "{broken:?}");
            let text = std::fs::read_to_string(&file).unwrap();
            assert!(text.starts_with("!untrusted "), "{broken:?}: {text}");
        }
    }

    /// Grids that line up, C major into B major: they mix only moved.
    fn clashing(mixer: &Mixer) {
        for (id, end, tonic, first, bpm) in [
            ("a", End::Tail, 0, 200.0, 128.0),
            ("b", End::Head, 11, 0.5, 125.0),
        ] {
            let bar = 240.0 / f64::from(bpm);
            let beats = EndBeats {
                bpm,
                confidence: 1.0,
                residual_ms: 5.0,
                downbeat_confidence: 1.0,
                key: Some(klang_smartmix::Key {
                    tonic,
                    mode: klang_smartmix::Mode::Major,
                }),
                downbeats: (0..15).map(|k| first + f64::from(k) * bar).collect(),
                loudness_db: vec![-10.0; 14],
            };
            Slot::part(&mixer.beats_dir, id, end_name(end)).write(&Verdict::Beats(beats));
        }
    }

    /// With `key-rule: match` a song too short to be moved is not mixed: its key would
    /// clash as before.
    #[test]
    fn a_short_song_that_would_clash_is_crossfaded() {
        let (dir, mixer) = mixer();
        clashing(&mixer);
        let mix = Mix {
            style: serde_norway::from_str("key-rule: match").unwrap(),
            ..Mix::default()
        };
        let song = |id: &str, duration_s| Song {
            id: id.into(),
            duration_s,
            ..Song::default()
        };
        let none = dir.path().join("no-such.wav");
        let made = |seconds| {
            let (a, b) = (song("a", 230), song("b", seconds));
            mixer.transition((&a, &none), (&b, &none), &mix).1
        };

        assert_eq!(
            made(40),
            Made::Crossfade {
                why: "the keys clash".into()
            }
        );
        assert_eq!(made(200), Made::HereShifted { semitones: 1 });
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
        let (transition, made) = smart(("A", tail), ("B", head), &Mix::default(), None);
        assert!(matches!(transition, Transition::Crossfade(_)));
        assert_eq!(
            made,
            Made::Crossfade {
                why: "end of A: no beat".into()
            }
        );
    }

    /// Songs of one album with these track numbers (none: not numbered).
    fn album(tracks: &[Option<u32>]) -> Vec<Song> {
        let song = |(at, track): (usize, &Option<u32>)| Song {
            id: format!("s{at}"),
            album_id: "al".into(),
            track: *track,
            ..Song::default()
        };
        tracks.iter().enumerate().map(song).collect()
    }

    #[test]
    fn nothing_goes_between_songs_that_may_join() {
        for tracks in [&[None, None, None][..], &[Some(1), Some(2), Some(4)][..]] {
            let songs = album(tracks);
            let listed = |_: &str| Some(songs.clone());
            assert!(may_join(&songs[1], &songs[2], listed), "{tracks:?}");
            // In doubt they join: the list did not come.
            assert!(may_join(&songs[1], &songs[2], |_| None), "{tracks:?}");
        }

        let songs = album(&[None, None, None]);
        let listed = |_: &str| Some(songs.clone());
        assert!(
            !may_join(&songs[0], &songs[2], listed),
            "not next to each other"
        );
        let other = Song {
            album_id: "other".into(),
            ..songs[1].clone()
        };
        assert!(!may_join(&songs[0], &other, |_| None), "another album");
    }

    #[test]
    fn beats_without_a_version_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("beats");
        std::fs::create_dir(&old).unwrap();
        std::fs::write(old.join("s-tail.yaml"), "untrusted: x\n").unwrap();
        let history = dir.path().join("history.yaml");
        let library = Library::open(&crate::Settings::default(), dir.path(), history).unwrap();
        let _mixer = Mixer::new(library, dir.path());

        assert!(!old.exists());
    }
}
