//! QML loads nothing over the network: pictures come as files of the service.
//!
//! Qt shows a text with tags as rich text and fetches its pictures. A song title from a
//! hostile server, `<img src="http://elsewhere/x">`, would make klang ask that address.

use std::ffi::c_void;
use std::pin::Pin;

use cxx_qt_lib::QQmlApplicationEngine;

unsafe extern "C" {
    /// In `offline.cpp`; `engine` is a `QQmlApplicationEngine`.
    fn klang_keep_offline(engine: *mut c_void);
}

/// To be called before `engine` loads its first page.
pub(crate) fn keep(engine: Pin<&mut QQmlApplicationEngine>) {
    // SAFETY: the engine is alive for the call and is not moved.
    unsafe {
        let engine: *mut QQmlApplicationEngine = engine.get_unchecked_mut();
        klang_keep_offline(engine.cast());
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::time::Duration;

    use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

    const DOT: &str =
        "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='2' height='2'/>";

    /// The first line of every request that waits at `listener`, e.g. `GET /title.png HTTP/1.1`.
    fn asked(listener: &TcpListener) -> Vec<String> {
        let mut lines = Vec::new();
        while let Ok((stream, _)) = listener.accept() {
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            let mut line = String::new();
            // A connection without a request counts too: an empty line.
            let _ = BufReader::new(stream).read_line(&mut line);
            lines.push(line.trim_end().to_string());
        }
        lines.sort();
        lines
    }

    /// The page asks a listener on this machine three ways, then quits: 0 when its picture
    /// from a `data:` address is there and the one from the listener failed, 1 after 20 s.
    #[test]
    fn a_page_asks_no_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let there = format!("http://{}", listener.local_addr().unwrap());
        let base = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, Into::into);
        let page = base.join(format!("klang-offline-{}.qml", std::process::id()));
        let qml = format!(
            r#"import QtQuick
import QtQuick.Window
Window {{
    visible: true; width: 200; height: 200
    id: page
    // Texts do not say when their pictures failed: they get `grace` after the rest is done.
    readonly property bool done: dot.status === Image.Ready && far.status === Image.Error
    onDoneChanged: grace.start()
    Image {{ id: far; source: "{there}/image.png" }}
    Text {{ text: "Song <img src='{there}/title.png'>" }}
    Text {{ textFormat: Text.StyledText; text: "Song <img src='{there}/styled.png'>" }}
    Image {{ id: dot; source: "{DOT}" }}
    Timer {{ id: grace; interval: 500; onTriggered: Qt.exit(0) }}
    Timer {{ interval: 20000; running: true; onTriggered: Qt.exit(1) }}
}}"#
        );
        std::fs::write(&page, qml).unwrap();

        // SAFETY: before Qt starts; no other test of this crate reads or sets it.
        unsafe { std::env::set_var("QT_QPA_PLATFORM", "offscreen") };
        let mut app = QGuiApplication::new();
        let mut engine = QQmlApplicationEngine::new();
        super::keep(engine.as_mut().unwrap());
        let file = QUrl::from_local_file(&QString::from(page.to_str().unwrap()));
        engine.as_mut().unwrap().load(&file);
        let code = app.as_mut().unwrap().exec();
        let _ = std::fs::remove_file(&page);

        assert_eq!(asked(&listener), Vec::<String>::new(), "the page asked");
        assert_eq!(code, 0, "a picture did not settle");
    }
}
