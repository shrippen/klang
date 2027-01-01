import QtQuick
import QtTest

// The equalizer in the settings: handles by pointer and keyboard, presets and undo, the
// limit of bands, the clip hint. The curve itself is klang-dsp's, tested in Rust.
Item {
    id: root
    width: 600
    height: 1600

    QtObject {
        id: fakeWindow
        function closeSettings() {}
        function quit() {}
    }

    TestCase {
        name: "Equalizer"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../SettingsPage.qml"))

        readonly property var one: [{ kind: "peak", hz: 1000, "gain-db": 0, q: 1 }]

        // Settings that keep what is set, as the service does.
        function make(eq, more) {
            var app = createTemporaryObject(fakeMaker, root)
            app.settings = JSON.stringify({ dsp: Object.assign({ eq: eq }, more || {}) })
            app.calls = []
            var page = createTemporaryObject(pageMaker, root, { app: app, window: fakeWindow, width: root.width, height: root.height })
            verify(page, pageMaker.errorString())
            var editor = findChild(page, "eqEditor")
            editor.soundSet.connect(function (device, changes) {
                var settings = JSON.parse(app.settings)
                for (var key in changes) {
                    var path = key.split(".")
                    var name = path.pop()
                    var at = path.reduce(function (node, part) { return node[part] }, settings)
                    at[name] = changes[key]
                }
                app.settings = JSON.stringify(settings)
            })
            waitForRendering(page)
            return { app: app, page: page, editor: editor, graph: findChild(page, "eqGraph") }
        }
        function sets(app, key) {
            return app.calls.filter(function (c) { return c.kind === "setSound" })
                .map(function (c) { return JSON.parse(c.args[1]) })
                .filter(function (changes) { return key in changes })
                .map(function (changes) { return changes[key] })
        }
        function handle(t, i) {
            var dot = t.graph.handleAt(i)
            verify(dot, "no handle " + i)
            return dot
        }
        // Scrolls so that `item` is on screen.
        function reveal(t, item) {
            var flick = t.page.flickable
            var y = item.mapToItem(flick.contentItem, 0, 0).y
            flick.contentY = Math.max(0, Math.min(y - 100, flick.contentHeight - flick.height))
        }

        function test_dragging_changes_frequency_and_gain_and_writes_seldom() {
            var t = make({ enabled: true, bands: one })
            var dot = handle(t, 0)
            reveal(t, dot)
            var x = dot.width / 2, y = dot.height / 2
            mousePress(dot, x, y)
            for (var i = 1; i <= 20; i++) {
                mouseMove(dot.parent, dot.x + x + 4, dot.y + y - 3)
            }
            mouseRelease(dot, x, y)
            var band = t.editor.bands[0]
            verify(band.hz > 1500, "hz " + band.hz)
            verify(band["gain-db"] > 1, "gain " + band["gain-db"])
            var written = sets(t.app, "dsp.eq.bands")
            verify(written.length >= 1 && written.length <= 5, "writes: " + written.length)
            tryVerify(function () { return JSON.stringify(sets(t.app, "dsp.eq.bands").pop()) === JSON.stringify(t.editor.bands) })
        }

        function test_the_keys_move_the_band_and_delete_removes_it() {
            var t = make({ enabled: true, bands: one })
            var dot = handle(t, 0)
            dot.forceActiveFocus()
            keyClick(Qt.Key_Up)
            compare(t.editor.bands[0]["gain-db"], 0.5)
            keyClick(Qt.Key_Right)
            verify(t.editor.bands[0].hz > 1000)
            keyClick(Qt.Key_Left)
            keyClick(Qt.Key_Left)
            verify(t.editor.bands[0].hz < 1000)
            keyClick(Qt.Key_Plus)
            compare(t.editor.bands[0].q, 1.2)
            keyClick(Qt.Key_Minus)
            compare(t.editor.bands[0].q, 1)
            verify(dot.Accessible.name.indexOf("Hz") > 0 && dot.Accessible.name.indexOf("dB") > 0, dot.Accessible.name)
            keyClick(Qt.Key_Delete)
            compare(t.editor.bands.length, 0)
            tryVerify(function () { return JSON.stringify(sets(t.app, "dsp.eq.bands").pop()) === "[]" })
        }

        function test_tab_reaches_each_handle_and_picks_it() {
            var t = make({ enabled: true, bands: one.concat([{ kind: "peak", hz: 4000, "gain-db": 0, q: 1 }]) })
            handle(t, 0).forceActiveFocus()
            keyClick(Qt.Key_Tab)
            verify(handle(t, 1).activeFocus)
            compare(t.editor.selected, 1)
        }

        function test_a_preset_replaces_the_bands_and_undo_brings_them_back() {
            var t = make({ enabled: false, bands: one })
            var undo = findChild(t.page, "eqUndo")
            verify(!undo.visible)
            findChild(t.page, "preset-bass").clicked()
            findChild(t.page, "preset-voice").clicked()
            compare(t.editor.bands[0].kind, "high-pass")
            verify(t.editor.on, "a preset is to be heard")
            verify(undo.visible)
            undo.clicked()
            compare(t.editor.bands, one)
            verify(!t.editor.on)
            verify(!undo.visible)
            tryVerify(function () { return JSON.stringify(sets(t.app, "dsp.eq.bands").pop()) === JSON.stringify(one) })
        }

        function test_another_change_ends_the_undo() {
            var t = make({ enabled: true, bands: one })
            findChild(t.page, "preset-treble").clicked()
            findChild(t.page, "eqAdd").clicked()
            verify(!findChild(t.page, "eqUndo").visible)
        }

        function test_there_are_ten_bands_at_most() {
            var t = make({ enabled: true, bands: [] })
            var add = findChild(t.page, "eqAdd")
            for (var i = 0; i < 12; i++) {
                add.clicked()
            }
            compare(t.editor.bands.length, 10)
            verify(!add.enabled)
            compare(t.editor.selected, 9)
        }

        function test_typed_values_change_the_chosen_band() {
            var t = make({ enabled: true, bands: one })
            t.editor.typed("hz", "250")
            t.editor.typed("gain-db", "-2,5")
            t.editor.typed("q", "99")
            t.editor.typed("hz", "abc")
            compare(t.editor.bands[0], { kind: "peak", hz: 250, "gain-db": -2.5, q: 12 })
        }

        function test_a_boost_without_limiter_warns() {
            var boost = { enabled: true, bands: [{ kind: "peak", hz: 1000, "gain-db": 6, q: 1 }] }
            var hint = function (t) { return findChild(t.page, "eqClips") }
            verify(!hint(make(boost)).visible, "the limiter is on")
            verify(hint(make(boost, { limiter: { enabled: false } })).visible)
            verify(!hint(make(boost, { limiter: { enabled: false }, "preamp-db": -7 })).visible)
        }

        function test_a_change_of_preamp_by_hand_ends_undo() {
            var t = make({ enabled: true, bands: one })
            findChild(t.page, "preset-bass").clicked()
            var settings = JSON.parse(t.app.settings)
            settings.dsp["preamp-db"] = 0
            t.app.settings = JSON.stringify(settings)
            verify(findChild(t.page, "eqUndo").visible)
            settings.dsp["preamp-db"] = -3
            t.app.settings = JSON.stringify(settings)
            verify(!findChild(t.page, "eqUndo").visible)
        }

        // The headphones' curve is a stage of its own: a boost of both together can clip.
        function test_the_headphones_curve_counts_for_the_clip_hint() {
            var boost = [{ kind: "peak", hz: 1000, "gain-db": 6, q: 1 }]
            var curve = { enabled: true, "preamp-db": -6, bands: boost }
            var more = { limiter: { enabled: false }, hearing: "headphones", "headphone-curve": curve,
                         "preamp-db": -1 }
            var t = make({ enabled: true, bands: boost }, more)
            verify(findChild(t.page, "eqClips").visible, "12 dB of boost, 7 of preamp")
            var speakers = make({ enabled: true, bands: boost }, Object.assign({}, more, { hearing: "speakers", "preamp-db": -7 }))
            verify(!findChild(speakers.page, "eqClips").visible)
        }

        function test_the_graph_names_both_axes() {
            var t = make({ enabled: true, bands: one })
            verify(findChild(t.page, "hzTitle").text.length > 0)
            verify(findChild(t.page, "dbTitle").text.length > 0)
        }
    }
}
