//! klang's app: the modes as Qt Quick / Kirigami pages over the shared player, with the GUI
//! from Kante.
//!
//! The service, `klangd`, is a program of its own beside this one; `start.sh` builds both:
//!
//!   ./start.sh                                 # your Navidrome, from the settings
//!   ./start.sh demo                            # the demo library (screenshots)
//!   ./start.sh demo --shot out.png --mode wetter

mod app;
mod atlas;
mod icons;
mod identity;
mod journey;
mod link;
mod memory;
mod offline;
mod pictures;
mod stage;
mod worlds;

#[cfg(test)]
mod build_test;
#[cfg(test)]
mod fakeapp_test;
#[cfg(test)]
mod globe_test;
#[cfg(test)]
mod plain_test;
#[cfg(test)]
mod scroll_test;
#[cfg(test)]
mod stage_test;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};

fn main() {
    let log = env_logger::Env::default().default_filter_or("info");
    env_logger::Builder::from_env(log).init();
    stage::environment();
    // Before anything of Qt: a second window shows nothing.
    if app::meet() == app::Meeting::Taken {
        log::info!("klang is open already");
        return;
    }

    stage::register();
    let mut app = QGuiApplication::new();
    if let Some(app) = app.as_mut() {
        identity::name(app);
    }
    // The desktop finds the window's name and symbol by the package's .desktop file.
    QGuiApplication::set_desktop_file_name(&QString::from("org.shrippen.klang"));
    icons::fall_back_to_breeze();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut engine) = engine.as_mut() {
        offline::keep(engine.as_mut());
        engine.load(&QUrl::from("qrc:/qt/qml/org/shrippen/klang/qml/App.qml"));
    }
    let code = app.as_mut().map_or(0, |app| app.exec());

    // QML's Qt.exit(code) (a mode that does not load) becomes the process's exit code,
    // after the QML engine is dropped: that ends the stream to klangd.
    drop(engine);
    drop(app);
    std::process::exit(code);
}
