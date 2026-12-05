import QtQuick
import QtTest
import "probe.js" as Probe

// A TestCase that loads a real mode page from modes/ against a FakeApp. `host` is the Item
// the pages hang from.
TestCase {
    id: mode

    property Item host
    property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))

    when: windowShown

    QtObject {
        id: win
        function arg(name, fallback) { return fallback }
    }

    // The page of modes/<file>.qml on a new fake app; `props` sets the fake's properties
    // before the page starts. Returns {app, page}.
    function open(file, props) {
        var app = createTemporaryObject(fakeMaker, host, props || {})
        verify(app, fakeMaker.errorString())
        var maker = Qt.createComponent(Qt.resolvedUrl("../modes/" + file + ".qml"))
        var page = createTemporaryObject(maker, host, { app: app, window: win, width: 800, height: 600 })
        verify(page, maker.errorString())
        return { app: app, page: page }
    }

    // The empty states the page shows now, as "title | text" lines.
    function shown(page) {
        return Probe.states(page).map(function (s) { return s.title + " | " + s.text })
    }

    // True when a visible empty state has `part` in its title or text.
    function says(page, part) {
        return shown(page).some(function (line) { return line.indexOf(part) >= 0 })
    }
}
