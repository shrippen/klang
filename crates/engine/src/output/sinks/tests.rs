//! Against a stand-in for `pactl`, never the real one.

use std::path::Path;
use std::time::Instant;

use super::*;

const SINKS: &str = r#"[
  {"index": 1, "name": "alsa_output.example-card", "description": "Example Card",
   "active_port": "out-speaker",
   "ports": [{"name": "out-speaker", "description": "Speakers"},
             {"name": "out-phones", "description": "Headphones"}]},
  {"index": 2, "name": "bluez_output.00_11_22.1", "active_port": null},
  {"description": "nameless"}
]"#;

fn say(folder: &Path, file: &str, text: &str) {
    std::fs::write(folder.join(file), text).unwrap();
}

fn stand_in() -> (tempfile::TempDir, String) {
    let folder = tempfile::tempdir().unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/fake-pactl.sh");
    let program = folder.path().join("pactl");
    std::os::unix::fs::symlink(script, &program).unwrap();
    say(folder.path(), "default", "alsa_output.example-card\n");
    say(folder.path(), "sinks", SINKS);
    let program = program.to_str().unwrap().to_string();
    (folder, program)
}

fn known(key: &str, name: &str) -> SinkNews {
    SinkNews::Known(Sink {
        key: key.into(),
        name: name.into(),
    })
}

fn wait_for(watch: &SinkWatch, news: &SinkNews) {
    let limit = Instant::now() + Duration::from_secs(10);
    while watch.news() != *news {
        assert!(Instant::now() < limit, "{:?}, not {news:?}", watch.news());
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_sink_is_told_with_its_port() {
    let name = "alsa_output.example-card";
    let port = known(
        "sink:alsa_output.example-card:out-speaker",
        "Example Card – Speakers",
    );
    assert_eq!(sink_of(name, SINKS).map(SinkNews::Known), Some(port));
    // No description, no port.
    let bare = known("sink:bluez_output.00_11_22.1", "bluez_output.00_11_22.1");
    let told = sink_of("bluez_output.00_11_22.1", SINKS);
    assert_eq!(told.map(SinkNews::Known), Some(bare));

    assert_eq!(sink_of("gone", SINKS), None);
    assert_eq!(sink_of(name, "no json"), None);
    assert_eq!(sink_of(name, "{}"), None);
}

#[test]
fn a_change_of_the_default_is_told_also_after_the_server_restarted() {
    let (folder, program) = stand_in();
    let watch = SinkWatch::start(&program);
    let speaker = known(
        "sink:alsa_output.example-card:out-speaker",
        "Example Card – Speakers",
    );
    wait_for(&watch, &speaker);

    say(folder.path(), "default", "bluez_output.00_11_22.1");
    say(folder.path(), "event", "");
    let buds = known("sink:bluez_output.00_11_22.1", "bluez_output.00_11_22.1");
    wait_for(&watch, &buds);

    say(folder.path(), "end", "");
    say(folder.path(), "default", "alsa_output.example-card");
    // Subscribed again, and asked anew without any change being told.
    wait_for(&watch, &speaker);
    let subscribed = std::fs::read_to_string(folder.path().join("subscribed")).unwrap();
    assert_eq!(subscribed.lines().count(), 2);
}

#[test]
fn without_a_pactl_the_default_stays_unknown() {
    let watch = SinkWatch::start("/nonexistent/pactl");
    wait_for(&watch, &SinkNews::Unknown);
}

#[test]
fn a_dropped_watch_ends_its_subscription() {
    let (folder, program) = stand_in();
    let watch = SinkWatch::start(&program);
    wait_for(
        &watch,
        &known(
            "sink:alsa_output.example-card:out-speaker",
            "Example Card – Speakers",
        ),
    );
    let subscription = watch.shared.subscription.clone();
    drop(watch);
    let held = subscription.lock().unwrap();
    assert!(held.stopped && held.child.is_none());
    drop(folder);
}

fn speaker() -> SinkNews {
    known(
        "sink:alsa_output.example-card:out-speaker",
        "Example Card – Speakers",
    )
}

/// As when a device is pulled: the default is named before it is listed.
#[test]
fn a_question_that_fails_is_asked_again() {
    let (folder, program) = stand_in();
    say(folder.path(), "default", "not-listed-yet");
    let watch = SinkWatch::start(&program);
    std::thread::sleep(Duration::from_millis(200));
    say(folder.path(), "default", "alsa_output.example-card");
    wait_for(&watch, &speaker());

    // Once it was known, a failed question leaves nothing known, not the last one.
    say(folder.path(), "default", "not-listed-yet");
    say(folder.path(), "event", "");
    wait_for(&watch, &SinkNews::Pending);
    say(folder.path(), "default", "alsa_output.example-card");
    wait_for(&watch, &speaker());
}

#[test]
fn a_pactl_that_hangs_is_ended_and_asked_again() {
    let (folder, program) = stand_in();
    say(folder.path(), "hang", "");
    let watch = SinkWatch::start(&program);
    std::thread::sleep(Duration::from_millis(500));
    std::fs::remove_file(folder.path().join("hang")).unwrap();
    wait_for(&watch, &speaker());
}

#[test]
fn a_subscribe_that_does_not_start_is_tried_again() {
    let (folder, program) = stand_in();
    say(folder.path(), "default", "alsa_output.example-card");
    let shared = Shared::default();
    shared
        .refusals
        .store(1, std::sync::atomic::Ordering::SeqCst);
    let watch = SinkWatch::with(&program, shared);
    wait_for(&watch, &speaker());

    // Past the retry: only a subscription tells of this change.
    std::thread::sleep(Duration::from_millis(2500));
    say(folder.path(), "default", "not-listed-yet");
    say(folder.path(), "event", "");
    wait_for(&watch, &SinkNews::Pending);
}
