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
    // before the page starts, `given` more of the page's. Returns {app, page}.
    function open(file, props, given) {
        var app = createTemporaryObject(fakeMaker, host, props || {})
        verify(app, fakeMaker.errorString())
        var maker = Qt.createComponent(Qt.resolvedUrl("../modes/" + file + ".qml"))
        var values = Object.assign({ app: app, window: win, width: 800, height: 600 }, given || {})
        var page = createTemporaryObject(maker, host, values)
        verify(page, maker.errorString())
        return { app: app, page: page }
    }

    // True when a visible empty state (title and text) has `part` in either.
    function says(page, part) {
        return Probe.states(page).some(function (s) {
            return s.title !== "" && (s.title + " | " + s.text).indexOf(part) >= 0
        })
    }

    // The visible item of that objectName, or null.
    function shown(page, name) { return Probe.named(page, name) }

    // True when a visible label (or empty state) has `part` in its text.
    function labelSays(page, part) {
        return Probe.states(page).some(function (s) { return s.text.indexOf(part) >= 0 })
    }
}
