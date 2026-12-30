//! Who klang is to Qt and to the desktop.

use std::pin::Pin;

use cxx_qt_lib::{QGuiApplication, QString};

/// The name of klang's starter file, without its ending.
const DESKTOP_ID: &str = "org.shrippen.klang";

/// To be called once the application is there, before anything reads a setting.
pub(crate) fn name(mut app: Pin<&mut QGuiApplication>) {
    // Qt's names for klang's folders (cache). QML's Settings name their own file (`memory.rs`).
    app.as_mut()
        .set_organization_name(&QString::from("shrippen"));
    app.as_mut().set_application_name(&QString::from("klang"));

    QGuiApplication::set_desktop_file_name(&QString::from(DESKTOP_ID));
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use cxx_qt_lib::QGuiApplication;

    /// Set for the process that has the application: one per process.
    const CHILD: &str = "KLANG_IDENTITY_CHILD";

    /// Wayland finds a window's symbol and starter by this name.
    #[test]
    fn the_desktop_knows_the_window_by_its_id() {
        if std::env::var_os(CHILD).is_some() {
            let mut app = QGuiApplication::new();
            super::name(app.as_mut().unwrap());
            let id = QGuiApplication::desktop_file_name().to_string();
            assert_eq!(id, "org.shrippen.klang");
            return;
        }

        let name = "identity::tests::the_desktop_knows_the_window_by_its_id";
        let out = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture"])
            .env(CHILD, "1")
            .env("QT_QPA_PLATFORM", "offscreen")
            .env("QT_QPA_PLATFORMTHEME", "none")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{said}");
        // Renamed, this test would run none in the child and still succeed.
        let ran = String::from_utf8_lossy(&out.stdout);
        assert!(ran.contains("1 passed"), "{ran}");
    }
}
