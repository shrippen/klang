use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use cxx_qt_build::{CxxQtBuilder, QmlModule};

/// The modes: one page each, in the order shown. Main.qml, tools/perf.sh and
/// tools/modes-check.sh read the same file.
const MODES_FILE: &str = "qml/modes/modes.yaml";

/// Gives the files made in `folder` the age of their newest source, this script among them.
/// Cargo watches what goes into a qrc: with the time of this run a file would count as changed
/// at the next build, and every build would compile the window anew.
fn age(folder: &Path, sources: &[PathBuf]) {
    let changed = |path: &Path| path.metadata().unwrap().modified().unwrap();
    let script = changed(Path::new("build.rs"));
    let newest = sources
        .iter()
        .map(|path| changed(path))
        .fold(script, SystemTime::max);

    for made in std::fs::read_dir(folder).unwrap() {
        let file = File::options()
            .append(true)
            .open(made.unwrap().path())
            .unwrap();
        file.set_modified(newest).unwrap();
    }
}

/// Reads `MODES_FILE`. Writes the list for Main.qml as `modes.js` and a qrc for it (at the
/// module's path, so `import "modes.js"` finds it) into OUT_DIR. Returns the qrc and the page
/// of each mode (e.g. `qml/modes/Wetter.qml`).
fn modes() -> (std::path::PathBuf, Vec<String>) {
    println!("cargo:rerun-if-changed={MODES_FILE}");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("modes");
    std::fs::create_dir_all(&out).unwrap();

    let text = std::fs::read_to_string(MODES_FILE).expect("modes file reads");
    let list: serde_json::Value = serde_norway::from_str(&text).expect("modes file is YAML");
    sed_form(&text, list.as_array().map_or(0, Vec::len));
    opens_known(list.as_array().map_or(&[], Vec::as_slice));
    let pages = list
        .as_array()
        .expect("modes file is a list")
        .iter()
        .map(|mode| {
            format!(
                "qml/modes/{}.qml",
                mode["file"].as_str().expect("mode has file")
            )
        })
        .collect();

    let js = out.join("modes.js");
    std::fs::write(&js, format!(".pragma library\nvar modes = {list}\n")).unwrap();
    let qrc = out.join("modes.qrc");
    let text = format!(
        "<RCC>\n  <qresource prefix=\"/qt/qml/org/shrippen/klang/qml\">\n    <file alias=\"modes.js\">{}</file>\n  </qresource>\n</RCC>\n",
        js.display()
    );
    std::fs::write(&qrc, text).unwrap();
    age(&out, &[PathBuf::from(MODES_FILE)]);
    (qrc, pages)
}

/// What a mode's `opens` may say, see `MODES_FILE`.
const OPENS: [&str; 3] = ["queue", "song", "ambience"];

/// `ShellWindow` acts on `opens`: a missing or unknown value fails the build.
fn opens_known(modes: &[serde_json::Value]) {
    for mode in modes {
        if !mode["opens"].as_str().is_some_and(|o| OPENS.contains(&o)) {
            panic!("{MODES_FILE}: `opens` must be one of {OPENS:?}: {mode}");
        }
    }
}

/// The shell tools read the ids with sed, so every mode line must keep the one-line form
/// `- {id: lowercase, ...}`; a line the tools would skip fails the build instead.
fn sed_form(text: &str, modes: usize) {
    let lines: Vec<&str> = text.lines().filter(|l| l.starts_with("- ")).collect();
    if lines.len() != modes {
        panic!(
            "{MODES_FILE}: {modes} modes, but {} lines in the form `- {{id: ...}}` at column 0",
            lines.len()
        );
    }
    for line in lines {
        let id = line
            .strip_prefix("- {id: ")
            .and_then(|rest| rest.split(',').next())
            .unwrap_or("");
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_lowercase()) {
            panic!("{MODES_FILE}: keep the form `- {{id: lowercase, ...}}`: {line}");
        }
    }
}

/// Compiles every `qml/shaders/*.frag` and `*.vert` with Qt's `qsb` into OUT_DIR and lists
/// them in a qrc under `qrc:/klang/shaders/<name>.qsb` (e.g. `wind.frag.qsb`).
fn shaders() -> std::path::PathBuf {
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("shaders");
    std::fs::create_dir_all(&out).unwrap();
    println!("cargo:rerun-if-changed=qml/shaders");
    println!("cargo:rerun-if-env-changed={QSB_VAR}");
    let qsb = std::env::var(QSB_VAR).unwrap_or(QSB.into());

    let mut files = String::new();
    let mut sources: Vec<_> = std::fs::read_dir("qml/shaders")
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    sources.sort();
    for source in &sources {
        let name = source.file_name().unwrap().to_string_lossy().to_string();
        if !(name.ends_with(".frag") || name.ends_with(".vert")) {
            continue;
        }
        let target = out.join(format!("{name}.qsb"));
        let status = std::process::Command::new(&qsb)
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
            .arg(source)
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
    // The folder too: it changes when a shader goes.
    sources.push(PathBuf::from("qml/shaders"));
    age(&out, &sources);
    qrc
}

/// Qt's shader baker, as Arch installs it.
const QSB: &str = "/usr/lib/qt6/bin/qsb";
/// Names another one, where a distribution keeps it elsewhere (Fedora: /usr/lib64).
const QSB_VAR: &str = "QSB";

/// The QML files besides the modes' pages.
const SHELL: &[&str] = &[
    "qml/App.qml",
    "qml/Windows.qml",
    "qml/OwnTheme.qml",
    "qml/CoverAccent.qml",
    "qml/theme.js",
    "qml/Main.qml",
    "qml/ShellWindow.qml",
    "qml/MiniPlayer.qml",
    "qml/AirLine.qml",
    "qml/HistoryNote.qml",
    "qml/LeaveLiveButton.qml",
    "qml/RadioList.qml",
    "qml/KeptList.qml",
    "qml/KeepButton.qml",
    "qml/SortGrip.qml",
    "qml/kept.js",
    "qml/RadioNotice.qml",
    "qml/RadioConsent.qml",
    "qml/MiniWindow.qml",
    "qml/MiniCorner.qml",
    "qml/Seek.qml",
    "qml/Wheel.qml",
    "qml/SideWheel.qml",
    "qml/scroll.js",
    "qml/Controls.qml",
    "qml/SleepButton.qml",
    "qml/TempoButton.qml",
    "qml/tempo.js",
    "qml/PlayerPage.qml",
    "qml/Welcome.qml",
    "qml/NavidromeRows.qml",
    "qml/SecretField.qml",
    "qml/SentField.qml",
    "qml/AddressField.qml",
    "qml/ConnectRow.qml",
    "qml/connection.js",
    "qml/troubles.js",
    "qml/QuitKey.qml",
    "qml/PlayKey.qml",
    "qml/PageRowKeys.qml",
    "qml/NowTab.qml",
    "qml/QueueRow.qml",
    "qml/PressGuard.qml",
    "qml/HeadKeys.qml",
    "qml/HeadphoneButton.qml",
    "qml/HeadphonePanel.qml",
    "qml/HeadphoneCard.qml",
    "qml/HapticsCard.qml",
    "qml/HeadphoneCurve.qml",
    "qml/HeadSection.qml",
    "qml/HeadView.qml",
    "qml/ExposureStage.qml",
    "qml/WindowSeen.qml",
    "qml/headtracking.js",
    "qml/PathBadge.qml",
    "qml/signalpath.js",
    "qml/magic.js",
    "qml/LyricsView.qml",
    "qml/Waveform.qml",
    "qml/Displays.qml",
    "qml/DisplayView.qml",
    "qml/DisplayNames.qml",
    "qml/DisplayMark.qml",
    "qml/LiveDisplay.qml",
    "qml/SpectrumDisplay.qml",
    "qml/SpectrogramDisplay.qml",
    "qml/LoudnessDisplay.qml",
    "qml/VuDisplay.qml",
    "qml/SampleDisplay.qml",
    "qml/ScopeDisplay.qml",
    "qml/GridLoad.qml",
    "qml/NotchWheel.qml",
    "qml/RunningData.qml",
    "qml/RunningLane.qml",
    "qml/RunningDisplay.qml",
    "qml/StereoDisplay.qml",
    "qml/CoverDisplay.qml",
    "qml/DisplayChoice.qml",
    "qml/VisualDisplay.qml",
    "qml/NightDisplay.qml",
    "qml/MountainDisplay.qml",
    "qml/PrismDisplay.qml",
    "qml/ClockDisplay.qml",
    "qml/MilkdropState.qml",
    "qml/VisualMirror.qml",
    "qml/MilkdropDisplay.qml",
    "qml/MilkdropStage.qml",
    "qml/MilkdropBar.qml",
    "qml/MilkdropSettings.qml",
    "qml/MilkdropFull.qml",
    "qml/MilkdropWindow.qml",
    "qml/PresetCount.qml",
    "qml/SearchTab.qml",
    "qml/MixPage.qml",
    "qml/MixEnd.qml",
    "qml/DjSwitch.qml",
    "qml/AlbumsTab.qml",
    "qml/StationsTab.qml",
    "qml/StationDial.qml",
    "qml/AlbumLibrary.qml",
    "qml/AlbumFilterPopup.qml",
    "qml/AlbumReadLine.qml",
    "qml/KeptFilters.qml",
    "qml/albumfilter.js",
    "qml/ModesTab.qml",
    "qml/TabPages.qml",
    "qml/AlbumView.qml",
    "qml/ArtistView.qml",
    "qml/PlaylistSuggestions.qml",
    "qml/LongText.qml",
    "qml/Booklet.qml",
    "qml/CreditRow.qml",
    "qml/DecadeView.qml",
    "qml/AlbumGrid.qml",
    "qml/AlbumTile.qml",
    "qml/BackButton.qml",
    "qml/AddButton.qml",
    "qml/LaterButton.qml",
    "qml/PlaylistButton.qml",
    "qml/PlaylistNaming.qml",
    "qml/RadioButton.qml",
    "qml/HeartButton.qml",
    "qml/StarPicker.qml",
    "qml/AlbumStrip.qml",
    "qml/StartView.qml",
    "qml/LookBack.qml",
    "qml/Diary.qml",
    "qml/ClockRing.qml",
    "qml/BegunList.qml",
    "qml/PlaylistList.qml",
    "qml/PlaylistView.qml",
    "qml/NumberField.qml",
    "qml/PlaylistRules.qml",
    "qml/RuleRow.qml",
    "qml/Cover.qml",
    "qml/VolumeRow.qml",
    "qml/TroubleMessage.qml",
    "qml/UndoToast.qml",
    "qml/ModePage.qml",
    "qml/EarsHint.qml",
    "qml/ModeBar.qml",
    "qml/LoadState.qml",
    "qml/SettingsPage.qml",
    "qml/LookCard.qml",
    "qml/PageSlider.qml",
    "qml/LastRow.qml",
    "qml/MagicPicture.qml",
    "qml/MagicPopup.qml",
    "qml/MagicRow.qml",
    "qml/ScrollLater.qml",
    "qml/OutputRow.qml",
    "qml/ExclusiveRow.qml",
    "qml/EqEditor.qml",
    "qml/HeadphoneSearch.qml",
    "qml/HeadphoneHit.qml",
    "qml/OpraCredit.qml",
    "qml/EqDeviceRow.qml",
    "qml/EqGraph.qml",
    "qml/eq.js",
    "qml/outputs.js",
    "qml/Thought.qml",
    "qml/NowLine.qml",
    "qml/modes/EcholotTimeline.qml",
    "qml/modes/GlobusCard.qml",
    "qml/modes/GlobusPanel.qml",
    "qml/modes/GlobusRadio.qml",
    "qml/modes/GlobusStage.qml",
    "qml/modes/globus.js",
    "qml/modes/EcholotEmpty.qml",
    "qml/modes/LinieSign.qml",
    "qml/modes/LinieRide.qml",
    "qml/modes/LinieStage.qml",
    "qml/modes/LinieCarriage.qml",
    "qml/modes/LinieMap.qml",
    "qml/modes/LinieRows.qml",
    "qml/modes/LinieGrip.qml",
    "qml/modes/LiniePlatform.qml",
    "qml/modes/linie.js",
    "qml/modes/BlockHouse.qml",
    "qml/modes/BlockWindow.qml",
    "qml/modes/BlockFlat.qml",
    "qml/modes/BlockRoof.qml",
    "qml/modes/BlockGround.qml",
    "qml/modes/BlockBoard.qml",
    "qml/modes/block.js",
    "qml/modes/ThekeScene.qml",
    "qml/modes/ThekeRoom.qml",
    "qml/modes/ThekeRuna.qml",
    "qml/modes/ThekeArms.qml",
    "qml/modes/ThekeCounter.qml",
    "qml/modes/ThekeInk.qml",
    "qml/modes/ThekeSearch.qml",
    "qml/modes/ThekeTalk.qml",
    "qml/modes/ThekeAnswer.qml",
    "qml/modes/theke.js",
    "qml/modes/theke-lines.js",
    "qml/lang.js",
    "qml/commands.js",
    "qml/stations.js",
    "qml/begun.js",
    "qml/comingqueue.js",
    "qml/dj.js",
    "qml/radio.js",
    "qml/time.js",
    "qml/range.js",
    "qml/colors.js",
    "qml/songs.js",
    "qml/volume.js",
    "qml/displays.js",
    "qml/running.js",
    "qml/scope.js",
    "qml/visual.js",
    "qml/albums.js",
    "qml/lookback.js",
    "qml/diary.js",
    "qml/booklet.js",
    "qml/marks.js",
    "qml/playlists.js",
    "qml/rules.js",
    "qml/soundpath.js",
    "qml/mini.js",
    "qml/framerate.js",
    "qml/modes/labels.js",
];

/// cxx-qt's note for the QML language server. The first build of a checkout writes it here.
const QMLLS: &str = ".qmlls.ini";

/// cxx-qt has Cargo watch this whole folder, and then writes `QMLLS` into it: the second build
/// of a fresh checkout would compile the window anew. Gives the note the age of this script,
/// and the folder, if the note is new, the age it had `before`.
fn age_note(before: Option<SystemTime>) {
    let time = Path::new("build.rs")
        .metadata()
        .unwrap()
        .modified()
        .unwrap();
    // Fails where the file is another user's: that costs a second build, not this one.
    let _ = File::open(QMLLS).and_then(|note| note.set_modified(time));
    if let Some(before) = before {
        let _ = File::open(".").and_then(|folder| folder.set_modified(before));
    }
}

fn main() {
    let folder = Path::new(".").metadata().unwrap().modified().unwrap();
    let before = (!Path::new(QMLLS).exists()).then_some(folder);
    let shaders = shaders();
    let (modes_qrc, pages) = modes();
    let shell = SHELL.iter().map(|file| file.to_string());
    CxxQtBuilder::new_qml_module(
        QmlModule::new("org.shrippen.klang").qml_files(shell.chain(pages)),
    )
    .qrc(modes_qrc)
    // Kante, copied unchanged by tools/sync-kante.sh, compiled in under qrc:/qt/qml/Kante.
    .qrc("qml/kante.qrc")
    // The heart: Breeze has no filled one, and Plasma's button draws files only.
    .qrc("qml/icons.qrc")
    .qrc(shaders)
    .file("src/app.rs")
    // Breeze where the desktop has no symbols of its own (`src/icons.rs`).
    .file("src/icons.rs")
    // What QML may load (`src/offline.rs`).
    .qt_module("Network")
    .cpp_file("src/offline.cpp")
    // The items whose pictures Rust draws (`src/stage.rs`).
    .qt_module("Quick")
    .cpp_file("src/exposure.h")
    .cpp_file("src/exposure.cpp")
    .cpp_file("src/vulkan_item.h")
    .cpp_file("src/vulkan_item.cpp")
    .cpp_file("src/train_ride.h")
    .cpp_file("src/train_ride.cpp")
    .cpp_file("src/globe_item.h")
    .cpp_file("src/globe_item.cpp")
    .cpp_file("src/milkdrop_item.h")
    .cpp_file("src/milkdrop_item.cpp")
    .cpp_file("src/preset_folder.h")
    .cpp_file("src/preset_folder.cpp")
    .cpp_file("src/stage.cpp")
    .build();

    age_note(before);
}
