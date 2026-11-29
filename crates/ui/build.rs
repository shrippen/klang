use cxx_qt_build::{CxxQtBuilder, QmlModule};

/// The modes, one page each; their order is the drawer's.
const MODES: [&str; 9] = [
    "qml/modes/Wetter.qml",
    "qml/modes/Garten.qml",
    "qml/modes/Fenster.qml",
    "qml/modes/Bohrkern.qml",
    "qml/modes/Feuer.qml",
    "qml/modes/Satz.qml",
    "qml/modes/Puls.qml",
    "qml/modes/DieEine.qml",
    "qml/modes/Bruecke.qml",
];

fn main() {
    let shell = [
        "qml/Main.qml",
        "qml/ModePage.qml",
        "qml/SettingsPage.qml",
        "qml/Thought.qml",
        "qml/NowLine.qml",
        "qml/lang.js",
    ];
    CxxQtBuilder::new_qml_module(
        QmlModule::new("org.shrippen.klang").qml_files(shell.into_iter().chain(MODES)),
    )
    // Kante, copied unchanged by tools/sync-kante.sh, compiled in under qrc:/qt/qml/Kante.
    .qrc("qml/kante.qrc")
    .file("src/app.rs")
    .build();
}
