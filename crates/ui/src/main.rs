//! klang's app: the modes as Qt Quick / Kirigami pages over the shared player, with the GUI
//! from Kante.
//!
//!   cargo run -p klang-ui                                   # your Navidrome, from the settings
//!   cargo run -p klang-ui --features demo -- --demo         # the demo library (screenshots)
//!   cargo run -p klang-ui --features demo -- --demo --shot out.png --mode wetter

mod app;
mod core;
mod link;
mod mpris;
mod notify;
mod offline;
mod outbox;
mod service;
mod views;

#[cfg(test)]
mod fakeapp_test;
#[cfg(test)]
mod build_test;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let mut app = QGuiApplication::new();
    // QML's Settings store under these names (mode, style, per-mode state).
    if let Some(mut app) = app.as_mut() {
        app.as_mut()
            .set_organization_name(&QString::from("shrippen"));
        app.as_mut().set_application_name(&QString::from("klang"));
    }
    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut engine) = engine.as_mut() {
        offline::keep(engine.as_mut());
        engine.load(&QUrl::from("qrc:/qt/qml/org/shrippen/klang/qml/Main.qml"));
    }
    let code = app.as_mut().map_or(0, |app| app.exec());

    // QML's Qt.exit(code) (a mode that does not load) becomes the process's exit code,
    // after the QML engine and the player are dropped (settings written, output closed).
    drop(engine);
    drop(app);
    std::process::exit(code);
}
