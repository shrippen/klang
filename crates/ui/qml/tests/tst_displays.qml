import QtQuick
import QtTest

// The displays over the seek slider in "Jetzt", against the fake app: the waveform, or one of
// the others chosen by its name.
Item {
    id: root
    width: 460
    height: 1400

    TestCase {
        name: "Displays"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))
        property Component playerMaker: Qt.createComponent(Qt.resolvedUrl("../PlayerPage.qml"))
        property Component spyMaker: Component { SignalSpy {} }
        property Component windowMaker: Component {
            QtObject {
                property var modes: []
                property string uiDisplay: "vu"
            }
        }

        readonly property var others: ["running", "spectrum", "spectrogram", "loudness", "vu", "oscilloscope"]

        function status(paused) {
            var song = { id: "a", title: "Title", artist: "Artist", album: "Album", duration: 200, cover: "al" }
            return JSON.stringify({ song: song, position: 50, length: 200, paused: paused === true })
        }

        function spectrum(value) {
            var out = []
            for (var i = 0; i < 32; i++) {
                out.push(value)
            }
            return JSON.stringify(out)
        }

        function open(props) {
            var app = createTemporaryObject(fakeMaker, root, { status: status(), level: 0.3, spectrum: spectrum(0.5) })
            verify(app, fakeMaker.errorString())
            var all = Object.assign({ app: app, width: root.width, height: root.height }, props || {})
            var page = createTemporaryObject(maker, root, all)
            verify(page, maker.errorString())
            waitForRendering(page)
            return { app: app, page: page }
        }

        function find(page, name) {
            var item = findChild(page, name)
            verify(item, name)
            return item
        }

        function waves(app) {
            return app.calls.filter(function (c) { return c.kind === "wave" }).length
        }

        // A thing in the popup: its cells lie in the window's overlay, not below the page.
        function inPopup(page, name) {
            return find(find(page, "displayChoice").contentItem, name)
        }

        function choose(page) {
            var popup = find(page, "displayChoice")
            mouseClick(find(page, "displayName"))
            tryCompare(popup, "opened", true)
            return popup
        }

        function test_the_waveform_is_the_default() {
            var o = open()
            compare(o.page.display, "wave")
            verify(find(o.page, "waveDisplay"))
            for (var i = 0; i < others.length; i++) {
                compare(findChild(o.page, others[i] + "Display"), null, others[i])
            }
            var name = find(o.page, "displayName")
            verify(name.text === "Wellenform" || name.text === "Waveform", name.text)
            verify(name.Accessible.name.indexOf(name.text) >= 0, name.Accessible.name)
        }

        // Without the song's waveform the display is empty, its name still leads to the others.
        function test_without_a_waveform_the_name_stays() {
            var o = open()
            compare(find(find(o.page, "bars"), "barRepeater").count, 0)
            verify(find(o.page, "displayName").visible)
        }

        function test_choosing_is_told_and_swaps() {
            var o = open()
            var told = createTemporaryObject(spyMaker, root, { target: o.page, signalName: "displayPicked" })
            var popup = choose(o.page)
            mouseClick(inPopup(o.page, "choose_spectrum"))
            compare(told.count, 1)
            compare(told.signalArguments[0][0], "spectrum")
            tryCompare(popup, "visible", false)
            o.page.display = "spectrum"
            verify(find(o.page, "spectrumDisplay"))
            tryVerify(function () { return findChild(o.page, "waveDisplay") === null })
        }

        function test_only_the_chosen_one_is_built_until_all_are_shown() {
            var o = open({ display: "vu" })
            verify(find(o.page, "vuDisplay").running)
            compare(findChild(o.page, "spectrumDisplay"), null)
            compare(findChild(find(o.page, "displayChoice").contentItem, "spectrumDisplay"), null)

            var popup = choose(o.page)
            var names = ["wave"].concat(others)
            for (var i = 0; i < names.length; i++) {
                var preview = inPopup(o.page, "preview_" + names[i])
                if (names[i] !== "wave") {
                    var shows = find(preview, names[i] + "Display")
                    verify(shows.posed, names[i])
                    compare(shows.running, names[i] === "vu", names[i])
                }
                compare(inPopup(o.page, "choose_" + names[i]).chosen, names[i] === "vu", names[i])
            }
            popup.close()
            tryVerify(function () { return findChild(popup.contentItem, "spectrumDisplay") === null })
        }

        // The preview draws the waveform the card has; only without it does it ask.
        function test_the_preview_asks_for_no_second_wave() {
            var o = open()
            o.app.wave = JSON.stringify({ id: "a", points: [0.5, 1] })
            o.app.end("wave", "ok")
            compare(waves(o.app), 1)
            choose(o.page)
            compare(waves(o.app), 1)
            verify(find(inPopup(o.page, "preview_wave"), "wave").visible)
        }

        function test_the_preview_asks_not_while_the_card_loads() {
            var o = open()
            choose(o.page)
            compare(waves(o.app), 1)
        }

        // What was heard in between would stand as if it were just now.
        function test_histories_begin_anew_after_unseen_music() {
            var names = ["loudness", "spectrogram"]
            var held = { loudness: function (d) { return d.history.length }, spectrogram: function (d) { return d.total } }
            for (var i = 0; i < names.length; i++) {
                var o = open({ display: names[i] })
                var shown = find(o.page, names[i] + "Display")
                tryVerify(function () { return held[names[i]](shown) > 3 }, 2000, names[i])
                o.app.status = status(true)
                o.page.visible = false
                o.page.visible = true
                verify(held[names[i]](shown) > 3, names[i] + ": a pause loses nothing")
                o.page.visible = false
                o.app.status = status()
                o.page.visible = true
                verify(held[names[i]](shown) <= 1, names[i])
            }
        }

        function test_the_slider_stays_under_each() {
            var names = ["wave"].concat(others)
            for (var i = 0; i < names.length; i++) {
                var o = open({ display: names[i] })
                var seek = find(o.page, "seek")
                var shown = find(o.page, names[i] + "Display")
                verify(seek.visible, names[i])
                verify(seek.mapToItem(o.page, 0, 0).y >= shown.mapToItem(o.page, 0, shown.height).y, names[i])
            }
        }

        function test_bars_rise_with_the_sound_and_rest_at_pause() {
            var o = open({ display: "spectrum" })
            var shown = find(o.page, "spectrumDisplay")
            tryVerify(function () { return shown.bars[0] > 0.49 })
            o.app.status = status(true)
            tryVerify(function () { return !shown.running }, 2000)
            compare(shown.bars[0], 0)
            compare(shown.peaks[0], 0)
            // Then nothing.
            var steps = shown.steps
            o.app.spectrum = spectrum(0.9)
            wait(200)
            compare(shown.steps, steps)
            compare(shown.bars[0], 0)
        }

        function test_the_needle_rests_at_pause() {
            var o = open({ display: "vu" })
            var shown = find(o.page, "vuDisplay")
            tryVerify(function () { return shown.deflection > 0.9 })
            o.app.status = status(true)
            tryCompare(shown, "deflection", 0, 2000)
            wait(100)
            compare(shown.deflection, 0)
        }

        function test_histories_stand_still_at_pause() {
            var names = ["loudness", "spectrogram"]
            for (var i = 0; i < names.length; i++) {
                var o = open({ display: names[i] })
                var shown = find(o.page, names[i] + "Display")
                tryVerify(function () { return shown.steps > 2 }, 2000, names[i])
                o.app.status = status(true)
                tryVerify(function () { return !shown.running }, 2000, names[i])
                var steps = shown.steps
                wait(250)
                compare(shown.steps, steps, names[i])
            }
        }

        // More columns than the picture is wide: it goes on.
        function test_the_spectrogram_goes_round() {
            var o = open({ display: "spectrogram" })
            var shown = find(o.page, "spectrogramDisplay")
            var full = shown.columns
            verify(full > 50, full)
            for (var i = 0; i < full + 5; i++) {
                shown.advance(0.033)
            }
            verify(shown.total > full, shown.total)
            verify(shown.travel >= shown.total, shown.travel)
        }

        function test_nothing_runs_while_not_seen() {
            var o = open({ display: "spectrum" })
            var shown = find(o.page, "spectrumDisplay")
            verify(shown.running)
            o.page.visible = false
            verify(!shown.running)
            o.page.visible = true
            verify(shown.running)
        }

        // The one under the cover too: scrolled out of the list, nothing runs.
        function test_scrolled_away_it_rests() {
            var o = open({ display: "spectrum", height: 500 })
            var entries = []
            for (var i = 0; i < 40; i++) {
                entries.push({ key: i + 1, broken: false, song: { id: "s" + i, title: "s" + i, artist: "x", duration: 100 } })
            }
            o.app.queue = JSON.stringify({ playing: 1, waits: null, entries: entries })
            waitForRendering(o.page)
            var shown = find(o.page, "spectrumDisplay")
            tryVerify(function () { return shown.running })
            find(o.page, "coming").positionViewAtEnd()
            tryVerify(function () { return !shown.running }, 2000)
            find(o.page, "coming").positionViewAtBeginning()
            tryVerify(function () { return shown.running })
        }

        function test_choosing_by_keyboard() {
            var o = open()
            var told = createTemporaryObject(spyMaker, root, { target: o.page, signalName: "displayPicked" })
            var name = find(o.page, "displayName")
            var popup = find(o.page, "displayChoice")
            name.forceActiveFocus()
            keyClick(Qt.Key_Return)
            tryCompare(popup, "opened", true)
            var first = inPopup(o.page, "choose_wave")
            tryCompare(first, "activeFocus", true)
            verify(first.Accessible.name !== "")
            keyClick(Qt.Key_Right)
            verify(inPopup(o.page, "choose_spectrum").activeFocus)
            keyClick(Qt.Key_Down)
            verify(inPopup(o.page, "choose_loudness").activeFocus)
            keyClick(Qt.Key_Return)
            tryCompare(told, "count", 1)
            compare(told.signalArguments[0][0], "loudness")
            tryCompare(popup, "visible", false)

            // The popover takes a press on its button right after closing for the one that closed it.
            wait(Qt.styleHints.mouseDoubleClickInterval + 50)
            name.forceActiveFocus()
            keyClick(Qt.Key_Space)
            tryCompare(popup, "opened", true)
            keyClick(Qt.Key_Escape)
            tryCompare(popup, "visible", false)
            compare(told.count, 1)
        }

        // The window keeps the choice: the page shows it and writes it back.
        function test_the_window_keeps_the_choice() {
            var app = createTemporaryObject(fakeMaker, root, { status: status() })
            var window = createTemporaryObject(windowMaker, root)
            var player = createTemporaryObject(playerMaker, root, { app: app, window: window, width: root.width, height: root.height })
            verify(player, playerMaker.errorString())
            waitForRendering(player)
            var now = find(player, "now")
            compare(now.display, "vu")
            now.displayPicked("loudness")
            compare(window.uiDisplay, "loudness")
            compare(now.display, "loudness")
        }
    }
}
