//! Trial for #166: does a picture drawn by Rust reach a Qt Quick window, and at what cost?
//! `run.sh` builds and measures; `README.md` has the numbers.

mod link;
mod measure;
mod painter;
mod room;
mod target;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};
use painter::{Scene, Way};

unsafe extern "C" {
    /// In `pane.cpp`.
    fn trial_begin(way: i32, scene: i32);
}

/// A setting of this run, e.g. `TRIAL_WAY=copied`.
fn setting(name: &str, otherwise: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| otherwise.to_string())
}

fn main() {
    env_logger::init();
    let way = match setting("TRIAL_WAY", "shared").as_str() {
        "shared" => Way::Shared,
        "copied" => Way::Copied,
        "linked" => Way::Linked,
        other => panic!("TRIAL_WAY is shared, copied or linked, not {other}"),
    };
    let scene = match setting("TRIAL_SCENE", "room").as_str() {
        "triangle" => Scene::Triangle,
        "room" => Scene::Room,
        other => panic!("TRIAL_SCENE is triangle or room, not {other}"),
    };

    // SAFETY: called once, before Qt starts.
    unsafe { trial_begin(way as i32, scene as i32) };
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/bild/src/main.qml"));
    }
    let code = app.as_mut().map_or(1, |app| app.exec());

    drop(engine);
    drop(app);
    measure::report();
    std::process::exit(code);
}
