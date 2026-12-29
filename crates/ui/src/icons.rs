//! klang names its symbols as Breeze does. A desktop whose Qt knows no theme to fall back on
//! (GNOME, a bare window manager) gets Breeze: else a button shows its words instead, and a
//! row of buttons runs out of the card.

#[cxx::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;

        include!(<QtGui/QIcon>);
        type QIcon;

        #[Self = "QIcon"]
        fn fallbackThemeName() -> QString;
        #[Self = "QIcon"]
        fn setFallbackThemeName(name: &QString);
        // Only the test says where themes lie: a desktop's platform theme does that.
        #[allow(dead_code)]
        #[Self = "QIcon"]
        fn setThemeSearchPaths(paths: &QStringList);
    }
}

/// What Qt names when a platform has no theme of its own to fall back on; `gnome` without
/// GTK's plugin, a theme GNOME itself has given up.
const NONE: [&str; 3] = ["", "hicolor", "gnome"];

fn has_symbols(theme: &str) -> bool {
    !NONE.contains(&theme)
}

/// To be called once the application is there, before the first page is loaded. Plasma names
/// its own (`breeze`) and keeps it.
pub(crate) fn fall_back_to_breeze() {
    let named = ffi::QIcon::fallbackThemeName().to_string();
    if has_symbols(&named) {
        return;
    }
    ffi::QIcon::setFallbackThemeName(&cxx_qt_lib::QString::from("breeze"));
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QStringList, QUrl};

    /// Set for the process that has the application: Qt reads its theme once.
    const CHILD: &str = "KLANG_ICONS_CHILD";

    /// The page quits with 0 when the symbol is there, as `KanteToolButton` asks for it.
    const PAGE: &str = r#"import QtQuick
import QtQuick.Window
import QtQuick.Controls.impl
Window {
    visible: true; width: 100; height: 100
    IconImage { id: icon; name: "media-playlist-append"; sourceSize: Qt.size(22, 22) }
    Timer { interval: 100; running: true; onTriggered: Qt.exit(icon.status === Image.Ready ? 0 : 1) }
}"#;

    fn show_the_page() {
        let dir = tempfile::tempdir().unwrap();
        let page = dir.path().join("icons.qml");
        std::fs::write(&page, PAGE).unwrap();

        let mut app = QGuiApplication::new();
        // Offscreen knows none; GNOME or a bare window manager name these, and no Breeze.
        let mut paths = QStringList::default();
        paths.append(QString::from("/usr/share/icons"));
        super::ffi::QIcon::setThemeSearchPaths(&paths);
        super::fall_back_to_breeze();
        let mut engine = QQmlApplicationEngine::new();
        let file = QUrl::from_local_file(&QString::from(page.to_str().unwrap()));
        engine.as_mut().unwrap().load(&file);
        assert_eq!(app.as_mut().unwrap().exec(), 0, "no symbol");
    }

    #[test]
    fn only_a_theme_that_names_the_symbols_is_kept() {
        assert!(super::has_symbols("breeze"));
        for none in ["", "hicolor", "gnome"] {
            assert!(!super::has_symbols(none), "{none}");
        }
    }

    #[test]
    fn a_desktop_without_a_theme_shows_symbols() {
        if std::env::var_os(CHILD).is_some() {
            show_the_page();
            return;
        }

        let name = "icons::tests::a_desktop_without_a_theme_shows_symbols";
        let out = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture"])
            .env(CHILD, "1")
            .env("QT_QPA_PLATFORM", "offscreen")
            .env("QT_QPA_PLATFORMTHEME", "none")
            .env_remove("XDG_CURRENT_DESKTOP")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{said}");
    }
}
