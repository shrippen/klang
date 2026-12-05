use cxx_qt_build::{CxxQtBuilder, QmlModule};

/// The modes, one page each; their order is the drawer's.
const MODES: [&str; 31] = [
    "qml/modes/Wetter.qml",
    "qml/modes/Garten.qml",
    "qml/modes/Fenster.qml",
    "qml/modes/Bohrkern.qml",
    "qml/modes/Feuer.qml",
    "qml/modes/Satz.qml",
    "qml/modes/Puls.qml",
    "qml/modes/DieEine.qml",
    "qml/modes/Bruecke.qml",
    "qml/modes/Klangkarte.qml",
    "qml/modes/Lauschen.qml",
    "qml/modes/Treppenhaus.qml",
    "qml/modes/Flur.qml",
    "qml/modes/Funkpeilung.qml",
    "qml/modes/Schaerfe.qml",
    "qml/modes/Tusche.qml",
    "qml/modes/Sternbild.qml",
    "qml/modes/Pendel.qml",
    "qml/modes/Haut.qml",
    "qml/modes/Dirigent.qml",
    "qml/modes/Ouija.qml",
    "qml/modes/Warp.qml",
    "qml/modes/Bildhoeren.qml",
    "qml/modes/Echolot.qml",
    "qml/modes/Bonsai.qml",
    "qml/modes/Haiku.qml",
    "qml/modes/Deck.qml",
    "qml/modes/Geiger.qml",
    "qml/modes/Webstuhl.qml",
    "qml/modes/Atemzug.qml",
    "qml/modes/Fahrzeit.qml",
];

/// Compiles every `qml/shaders/*.frag` and `*.vert` with Qt's `qsb` into OUT_DIR and lists
/// them in a qrc under `qrc:/klang/shaders/<name>.qsb` (e.g. `wind.frag.qsb`).
fn shaders() -> std::path::PathBuf {
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("shaders");
    std::fs::create_dir_all(&out).unwrap();
    println!("cargo:rerun-if-changed=qml/shaders");

    let mut files = String::new();
    let mut sources: Vec<_> = std::fs::read_dir("qml/shaders")
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    sources.sort();
    for source in sources {
        let name = source.file_name().unwrap().to_string_lossy().to_string();
        if !(name.ends_with(".frag") || name.ends_with(".vert")) {
            continue;
        }
        let target = out.join(format!("{name}.qsb"));
        let status = std::process::Command::new(QSB)
            .args([
                "--glsl",
                "100es,120,150",
                "--hlsl",
                "50",
                "--msl",
                "12",
                "-o",
            ])
            .arg(&target)
            .arg(&source)
            .status()
            .expect("qsb runs");
        assert!(status.success(), "qsb failed on {name}");
        files.push_str(&format!(
            "    <file alias=\"{name}.qsb\">{}</file>\n",
            target.display()
        ));
    }

    let qrc = out.join("shaders.qrc");
    let text =
        format!("<RCC>\n  <qresource prefix=\"/klang/shaders\">\n{files}  </qresource>\n</RCC>\n");
    std::fs::write(&qrc, text).unwrap();
    qrc
}

/// Qt's shader baker, as Arch installs it.
const QSB: &str = "/usr/lib/qt6/bin/qsb";

fn main() {
    let shaders = shaders();
    let shell = [
        "qml/Main.qml",
        "qml/ModePage.qml",
        "qml/SettingsPage.qml",
        "qml/Thought.qml",
        "qml/NowLine.qml",
        "qml/modes/EcholotTimeline.qml",
        "qml/modes/EcholotEmpty.qml",
        "qml/lang.js",
    ];
    CxxQtBuilder::new_qml_module(
        QmlModule::new("org.shrippen.klang").qml_files(shell.into_iter().chain(MODES)),
    )
    // Kante, copied unchanged by tools/sync-kante.sh, compiled in under qrc:/qt/qml/Kante.
    .qrc("qml/kante.qrc")
    .qrc(shaders)
    .file("src/app.rs")
    .build();
}
