//! A mode's ambience: a scene of one looping generated sound over the waiting queue.

use super::*;

const FADE_S: f32 = 1.5;
/// Where the queue's song is when the mode opens.
const AT_S: f64 = 40.0;
/// What the ambience of the mode "feuer" is called as a part.
const FIRE: &str = "ambience:feuer";

impl Run {
    fn ambience(&mut self) -> Vec<Effect> {
        self.step(Input::Ambience {
            mode: "feuer".into(),
            fade_s: FADE_S,
        })
    }

    /// The ambience's file is rendered.
    fn rendered(&mut self) -> Vec<Effect> {
        self.rendered_of("feuer")
    }

    fn rendered_of(&mut self, mode: &str) -> Vec<Effect> {
        self.step(Input::Local {
            piece: Piece::ambience(mode),
            path: path(mode),
            growing: None,
        })
    }

    fn leave(&mut self) -> Vec<Effect> {
        self.step(Input::ToQueue { fade_s: FADE_S })
    }

    fn at(&mut self, track: &str, seconds: f64) {
        let id = self.id_of(track);
        self.step(Input::Position { id, seconds });
    }
}

/// "a" plays at `AT_S`, the ambience has taken over.
fn over_a() -> Run {
    let mut run = Run::new();
    run.playing("a");
    run.at("a", AT_S);
    run.ambience();
    run.rendered();
    run
}

#[test]
fn the_ambience_takes_the_place_of_the_queues_song() {
    let mut run = Run::new();
    run.playing("a");
    run.at("a", AT_S);
    let effects = run.ambience();
    assert_eq!(fetched(&effects), [FIRE]);
    run.rendered();

    let scene = run.scene.as_ref().expect("a scene was set");
    assert_eq!(run.ids(), [FIRE]);
    assert_eq!(scene.sources[0].ending, Ending::Loop);
    assert_eq!(scene.glide_s, FADE_S);
    assert_eq!(run.core.queue().waits(), Some(AT_S));
    assert_eq!(run.core.ambient(), Some("feuer"));
    assert!(run.core.playing(Some(FIRE)).is_none(), "shown as a song");
    assert!(run.core.voices(vec![(FIRE.into(), 1.0, 0.1)]).is_empty());
}

#[test]
fn leaving_brings_the_song_back_at_its_second() {
    let mut run = over_a();
    let effects = run.leave();

    let scene = run.scene.as_ref().expect("a scene was set");
    let song = scene.sources.iter().find(|source| source.track.id == "a");
    assert_eq!(song.expect("a is back").start_s, AT_S);
    assert_eq!(run.core.ambient(), None);
    assert!(!effects.iter().any(|e| matches!(e, Effect::Pause)));
}

#[test]
fn a_scene_before_the_sound_is_rendered_wins() {
    let mut run = Run::new();
    run.ambience();
    run.step(Input::Scene {
        parts: vec![voice("b", 1.0)],
        fade_s: FADE_S,
    });
    run.local("b");
    run.rendered();

    assert_eq!(run.ids(), ["b"]);
    assert_eq!(run.core.ambient(), None);
}

#[test]
fn a_mode_left_before_the_sound_is_rendered_stays_without_it() {
    let mut run = Run::new();
    run.playing("a");
    run.ambience();
    run.leave();
    run.rendered();

    assert_eq!(run.id_of("a"), run.ids()[0]);
    assert_eq!(run.ids().len(), 1);
}

#[test]
fn an_empty_scene_does_not_end_the_ambience() {
    let mut run = Run::new();
    run.ambience();
    run.step(Input::Scene {
        parts: Vec::new(),
        fade_s: FADE_S,
    });
    run.rendered();

    assert_eq!(run.ids(), [FIRE]);
}

#[test]
fn switched_off_nothing_happens() {
    let mut run = Run::new();
    run.step(Input::Settings(Tuning {
        loudness: Loudness::Off,
        crossfade_s: CROSSFADE_S,
        ambience: false,
        dj: Dj::Off,
        dj_mode: Default::default(),
        tempo_button: false,
        skip: None,
    }));
    run.playing("a");
    let effects = run.ambience();

    assert!(fetched(&effects).is_empty());
    assert!(!effects.iter().any(|e| matches!(e, Effect::Scene(_))));
    assert_eq!(run.core.ambient(), None);
}

#[test]
fn the_ambience_is_no_song_heard() {
    let mut run = Run::new();
    let mut effects = run.ambience();
    effects.extend(run.rendered());
    effects.extend(run.engine(EngineEvent::Started { id: FIRE.into() }));
    run.at(FIRE, AT_S);
    effects.extend(run.ambience_over());

    assert!(emitted(&effects).is_empty(), "{:?}", emitted(&effects));
    let told = |e: &Effect| {
        matches!(
            e,
            Effect::Listen(..) | Effect::Scrobble(..) | Effect::Ask { .. }
        )
    };
    assert!(!effects.iter().any(told));
    assert!(run.core.heard.is_empty(), "{:?}", run.core.heard);
}

impl Run {
    /// Left, and the ambience has faded out of the engine.
    fn ambience_over(&mut self) -> Vec<Effect> {
        let mut effects = self.leave();
        effects.extend(self.engine(EngineEvent::Ended { id: FIRE.into() }));
        effects
    }
}

#[test]
fn from_mode_to_mode_the_queue_keeps_its_place() {
    let mut run = over_a();
    run.step(Input::Ambience {
        mode: "garten".into(),
        fade_s: FADE_S,
    });
    run.rendered_of("garten");

    assert_eq!(run.ids(), ["ambience:garten"]);
    assert_eq!(run.core.queue().waits(), Some(AT_S));
    assert!(!run.core.rests());
}

#[test]
fn a_paused_queue_is_paused_again_once_the_mode_is_left() {
    let mut run = Run::new();
    run.playing("a");
    run.at("a", AT_S);
    run.step(Input::Paused);
    run.ambience();
    let effects = run.rendered();
    assert!(
        effects.iter().any(|e| matches!(e, Effect::Resume)),
        "silent"
    );
    assert!(run.core.rests());

    let effects = run.leave();
    assert!(matches!(effects.last(), Some(Effect::Pause)));
    assert_eq!(run.id_of("a"), run.ids()[0]);
}

#[test]
fn a_silent_queue_does_not_start_as_the_mode_is_left() {
    let mut run = over_a();
    // Stopped: the queue waits, nothing plays.
    run.step(Input::Stop);
    run.ambience();
    run.rendered();
    assert!(run.core.rests());
    run.leave();
    assert!(!run.core.rests());

    assert!(run.ids().is_empty(), "{:?}", run.ids());
    assert!(run.core.queue().waits().is_some());

    run.step(Input::Resumed);
    assert_eq!(run.ids().len(), 1, "play does not go on");
}

#[test]
fn a_mode_without_a_sound_ends_the_scene_before() {
    let mut run = over_a();
    run.step(Input::Ambience {
        mode: "garten".into(),
        fade_s: FADE_S,
    });
    run.step(Input::FetchFailed {
        piece: Piece::ambience("garten"),
        why: "no sound".into(),
    });

    assert_eq!(run.core.ambient(), None);
    assert!(
        run.scene
            .as_ref()
            .unwrap()
            .sources
            .iter()
            .any(|s| s.track.id == "a")
    );
}

#[test]
fn leaving_with_nothing_queued_fades_the_sound_out() {
    let mut run = Run::new();
    run.ambience();
    run.rendered();
    run.leave();

    assert!(run.ids().is_empty(), "{:?}", run.ids());
    assert_eq!(run.core.ambient(), None);
}

/// "Play" under an ambience means the waiting music, from a media key too.
#[test]
fn play_brings_the_waiting_music_back() {
    let mut run = over_a();
    let effects = run.step(Input::Resumed);

    let scene = run.scene.as_ref().expect("a scene was set");
    let song = scene.sources.iter().find(|source| source.track.id == "a");
    assert_eq!(song.expect("a is back").start_s, AT_S);
    assert_eq!(run.core.ambient(), None);
    assert!(!effects.iter().any(|e| matches!(e, Effect::Pause)));
}

#[test]
fn a_pause_while_the_sound_is_rendered_stays() {
    let mut run = Run::new();
    run.playing("a");
    run.ambience();
    run.step(Input::Paused);
    let effects = run.rendered();

    assert!(!effects.iter().any(|e| matches!(e, Effect::Resume)));
}

/// Two modes opened in a row: the first one's file comes after the pause.
#[test]
fn a_late_file_of_another_mode_does_not_end_a_pause() {
    let mut run = Run::new();
    run.ambience();
    run.step(Input::Ambience {
        mode: "garten".into(),
        fade_s: FADE_S,
    });
    run.rendered_of("garten");
    run.step(Input::Paused);
    let effects = run.rendered();

    assert!(!effects.iter().any(|e| matches!(e, Effect::Resume)));
}

#[test]
fn a_paused_queue_stays_so_over_the_modes_own_scene() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Paused);
    run.ambience();
    run.rendered();
    run.step(Input::Scene {
        parts: vec![voice("b", 1.0)],
        fade_s: FADE_S,
    });
    run.local("b");
    let effects = run.leave();

    assert!(matches!(effects.last(), Some(Effect::Pause)));
}

/// Put on while paused, the mode opened before it was loaded: it still comes and plays.
#[test]
fn a_song_asked_for_before_the_mode_ends_the_pause() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Paused);
    run.step(Input::List {
        songs: vec![song("b")],
        at: 0,
        how: Start::Cut,
        pause: super::super::Pause::End,
    });
    run.ambience();
    run.rendered();
    let mut effects = run.leave();
    effects.extend(run.local("b"));

    assert!(!effects.iter().any(|e| matches!(e, Effect::Pause)));
}

/// Whether leaving a mode brings music back, before and while its scene sounds.
#[test]
fn the_queue_is_known_to_come_back_or_not() {
    let scene = |run: &mut Run| {
        run.step(Input::Scene {
            parts: vec![voice("b", 1.0)],
            fade_s: FADE_S,
        })
    };

    // Only asked for: the queue's song still plays.
    let mut run = Run::new();
    run.playing("a");
    scene(&mut run);
    assert!(!run.core.rests(), "\"a\" plays");
    run.local("b");
    assert!(!run.core.rests(), "\"a\" waits");

    let mut run = Run::new();
    run.playing("a");
    run.ambience();
    assert!(
        !run.core.rests(),
        "\"a\" plays under the ambience asked for"
    );

    let mut run = Run::new();
    scene(&mut run);
    run.local("b");
    assert!(run.core.rests(), "there is no queue");

    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Paused);
    scene(&mut run);
    assert!(run.core.rests(), "\"a\" was paused");
}

/// What the person reads, however it is told.
fn shown(effects: &[Effect]) -> Vec<String> {
    emitted(effects)
        .into_iter()
        .filter_map(|event| match event {
            Event::Failed { song, why } => Some(format!("{}: {why}", song.title)),
            Event::Trouble(why) => Some(why.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_ambience_is_no_title_no_history_and_in_no_queue() {
    let mut run = over_a();
    run.engine(EngineEvent::Started { id: FIRE.into() });
    assert!(run.core.named(Some(FIRE)).is_none());
    assert!(run.core.named(None).is_none());
    let queued: Vec<_> = run
        .core
        .queue()
        .entries()
        .iter()
        .map(|e| e.song.id.clone())
        .collect();
    assert_eq!(queued, ["a"]);
    let kept = run.core.kept();
    assert!(!format!("{kept:?}").contains("feuer"), "{kept:?}");

    // The sound is cut away by the next songs: none of it is in what was heard before.
    run.playing("c");
    run.engine(EngineEvent::Ended { id: FIRE.into() });
    run.step(Input::Start {
        song: song("d"),
        how: Start::Cut,
    });
    run.local("d");
    let id = run.id_of("d");
    let effects = run.engine(EngineEvent::Started { id });
    let history = effects.iter().find_map(|e| match e {
        Effect::Ask { history, .. } => Some(history),
        _ => None,
    });
    let ids: Vec<_> = history
        .expect("asked")
        .iter()
        .map(|song| &song.id)
        .collect();
    assert_eq!(ids, ["c"]);
}

#[test]
fn a_sound_that_will_not_play_is_made_anew_and_then_reported() {
    let mut run = over_a();
    let broken = || EngineEvent::Failed {
        id: FIRE.into(),
        why: "broken".into(),
    };
    let effects = run.engine(broken());
    let anew = effects.iter().any(|e| matches!(e, Effect::Refetch(_)));
    assert!(anew, "{effects:?}");
    assert!(shown(&effects).is_empty());

    run.rendered();
    let effects = run.engine(broken());
    assert_eq!(shown(&effects), ["feuer: broken"]);
    assert!(!effects.iter().any(|e| matches!(e, Effect::Listen(..))));
}

#[test]
fn a_sound_that_cannot_be_made_is_not_reported_as_a_song() {
    let mut run = Run::new();
    run.ambience();
    let effects = run.step(Input::FetchFailed {
        piece: Piece::ambience("feuer"),
        why: "no sound".into(),
    });

    assert!(emitted(&effects).is_empty(), "{:?}", emitted(&effects));
    assert_eq!(run.core.ambient(), None);
}

#[test]
fn switched_off_a_sounding_ambience_ends() {
    let mut run = over_a();
    run.step(Input::Settings(Tuning {
        loudness: Loudness::Off,
        crossfade_s: CROSSFADE_S,
        ambience: false,
        dj: Dj::Off,
        dj_mode: Default::default(),
        tempo_button: false,
        skip: None,
    }));

    assert_eq!(run.core.ambient(), None);
    assert_eq!(run.id_of("a"), run.ids()[0]);
}

/// Reported as broken for good, the sound gives the music its place back at once.
#[test]
fn a_sound_broken_for_good_gives_the_music_its_place_back() {
    let mut run = over_a();
    let broken = || EngineEvent::Failed {
        id: FIRE.into(),
        why: "broken".into(),
    };
    run.engine(broken());
    run.rendered();
    run.engine(broken());
    assert_eq!(run.core.ambient(), None);

    run.leave();
    let scene = run.scene.as_ref().expect("a scene was set");
    let song = scene.sources.iter().find(|source| source.track.id == "a");
    assert_eq!(song.expect("a is back").start_s, AT_S);
}

#[test]
fn a_broken_sound_that_cannot_be_made_anew_gives_the_music_back() {
    let mut run = over_a();
    run.engine(EngineEvent::Failed {
        id: FIRE.into(),
        why: "broken".into(),
    });
    let effects = run.step(Input::FetchFailed {
        piece: Piece::ambience("feuer"),
        why: "no sound".into(),
    });

    assert_eq!(shown(&effects), ["feuer: no sound"]);
    assert_eq!(run.core.ambient(), None);
    assert_eq!(run.ids().len(), 1, "{:?}", run.ids());
    assert_eq!(run.id_of("a"), run.ids()[0]);
}

#[test]
fn a_mode_left_while_its_broken_sound_is_made_anew_brings_the_music_back() {
    let mut run = over_a();
    run.engine(EngineEvent::Failed {
        id: FIRE.into(),
        why: "broken".into(),
    });
    run.leave();

    assert_eq!(run.ids().len(), 1, "{:?}", run.ids());
    assert_eq!(run.id_of("a"), run.ids()[0]);
}

#[test]
fn a_scene_whose_songs_all_broke_leaves_the_music_to_come_back() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Scene {
        parts: vec![voice("b", 1.0)],
        fade_s: FADE_S,
    });
    run.local("b");
    let broken = |run: &mut Run| {
        let id = run.id_of("b");
        run.engine(EngineEvent::Failed {
            id,
            why: "broken".into(),
        });
    };
    broken(&mut run);
    run.local("b");
    broken(&mut run);
    run.leave();

    assert_eq!(run.ids().len(), 1, "{:?}", run.ids());
    assert_eq!(run.id_of("a"), run.ids()[0]);
}

/// Left without music after a broken scene, its parts are gone with it.
#[test]
fn a_broken_scene_left_silent_does_not_wake_the_queue_later() {
    let mut before = Run::new();
    before.playing("a");
    let mut run = Run::new();
    run.step(Input::Restore(before.core.kept()));
    run.step(Input::Scene {
        parts: vec![voice("b", 1.0)],
        fade_s: FADE_S,
    });
    run.local("b");
    let broken = |run: &mut Run| {
        let id = run.id_of("b");
        run.engine(EngineEvent::Failed {
            id,
            why: "broken".into(),
        });
    };
    broken(&mut run);
    run.local("b");
    broken(&mut run);
    run.leave();

    run.ambience();
    run.step(Input::Resumed);
    run.leave();
    // Whatever was asked for arrives.
    run.local("a");

    assert!(run.ids().is_empty(), "{:?}", run.ids());
}
