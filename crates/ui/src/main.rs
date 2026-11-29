//! klang's app: the modes as Qt Quick / Kirigami pages over the shared player, with the GUI
//! from Kante.
//!
//!   cargo run -p klang-ui                                   # your Navidrome, from the settings
//!   cargo run -p klang-ui --features demo -- --demo         # the demo library (screenshots)
//!   cargo run -p klang-ui --features demo -- --demo --shot out.png --mode wetter

mod app;
mod core;
mod views;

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
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/org/shrippen/klang/qml/Main.qml"));
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
