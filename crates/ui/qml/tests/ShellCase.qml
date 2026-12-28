import QtQuick
import QtTest
import ".."

// A TestCase over klang's real window (`ShellWindow`) on a fake app, with the real list of
// modes/modes.yaml and the real mode files. `parent` of the windows is `host`.
TestCase {
    id: shell

    property Item host
    property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
    property Component windowMaker: Qt.createComponent(Qt.resolvedUrl("ShellStage.qml"))
    // Set by a test that waits for the bar to leave: not the real 2.5 s.
    readonly property int quickMs: 250

    when: windowShown

    // The modes of modes.yaml, in its one-line form (build.rs enforces it).
    function listed() {
        var request = new XMLHttpRequest()
        request.open("GET", Qt.resolvedUrl("../modes/modes.yaml"), false)
        request.send()
        var form = /^- \{id: ([a-z]+), file: (\w+), de: "([^"]*)", en: "([^"]*)", opens: (\w+)\}/
        return request.responseText.split("\n").map(function (line) { return form.exec(line) })
            .filter(function (hit) { return hit !== null })
            .map(function (hit) { return { id: hit[1], file: hit[2], de: hit[3], en: hit[4], opens: hit[5] } })
    }

    // The window started on the mode `id`; returns {app, window}. `props` sets the window's.
    function start(id, props, state) {
        var app = createTemporaryObject(fakeMaker, host, state || {})
        verify(app, fakeMaker.errorString())
        var player = { id: "jetzt", file: "../PlayerPage", de: "Jetzt", en: "Now playing" }
        var values = Object.assign({ klang: app, modes: [player].concat(listed()) }, props || {})
        var window = createTemporaryObject(windowMaker, null, values)
        verify(window, windowMaker.errorString())
        window.requestActivate()
        tryCompare(window, "active", true)
        window.begin(id)
        return { app: app, window: window }
    }

    function page(t) { return t.window.pageStack.currentItem }
    function part(t, name) {
        var found = findChild(page(t), name)
        verify(found, name)
        return found
    }
    function bar(t) { return part(t, "modeBar") }
    // The settings slide in: wait until they lie where they stay.
    function settings(t) {
        tryVerify(function () { return page(t).objectName === "settings" && page(t).isCurrentPage }, 5000)
        tryVerify(function () { return page(t).mapToItem(null, 0, 0).x === 0 }, 5000)
    }

    // Waits until the open page is `id`'s.
    function arrive(t, id) {
        tryCompare(t.window, "mode", id)
        tryVerify(function () { return page(t) !== null && page(t).isCurrentPage }, 5000, id)
        wait(20)
    }

    // The row of `id` in a `ModesTab`.
    function row(tab, id) {
        var at = (tab.model || []).map(function (mode) { return mode.id }).indexOf(id)
        verify(at >= 0, id + " is not listed")
        tab.forceLayout()
        tab.positionViewAtIndex(at, GridView.Contain)
        var found = null
        tryVerify(function () { found = tab.itemAtIndex(at); return found !== null }, 1000, id)
        return found
    }

    // From the player, over its modes tab.
    function openFromPlayer(t, id) {
        var player = page(t)
        player.tab = 4
        var tab = null
        tryVerify(function () { tab = findChild(player, "modes"); return tab !== null && tab.width > 0 })
        mouseClick(row(tab, id))
        arrive(t, id)
    }

    // The bar's button back to the player.
    function backByBar(t) {
        var button = part(t, "barPlayer")
        tryVerify(function () { return bar(t).shown }, 1000)
        tryCompare(button, "visible", true)
        tryVerify(function () { return part(t, "barStrip").y === 0 })
        mouseClick(button)
        arrive(t, "jetzt")
    }

    // From one mode to another over the bar's list.
    function openFromBar(t, id) {
        tryVerify(function () { return part(t, "barStrip").y === 0 }, 1000)
        var popup = part(t, "barList")
        mouseClick(part(t, "barModes"))
        tryCompare(popup, "opened", true)
        var tab = findChild(popup.contentItem, "modes")
        verify(tab, "no modes in the list")
        mouseClick(row(tab, id))
        arrive(t, id)
    }
}
