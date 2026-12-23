import QtQuick

// A mode's ambience: asked for as its page is made, and left from the bar.
Item {
    id: root
    width: 100
    height: 100

    ShellCase {
        name: "Ambience"
        host: root

        function asked(t) {
            return t.app.calls.filter(function (c) { return c.kind === "ambience" })
        }
        // A window that opens in a mode on an app that is so far.
        function begun(status, ready) {
            return start("haiku", {}, { status: JSON.stringify(status), ready: ready })
        }
        // In the mode `id` with `status` and the queue waiting at `waits`.
        function inside(status, waits) {
            var t = start("haiku")
            arrive(t, "haiku")
            t.app.status = JSON.stringify(status)
            t.app.queue = JSON.stringify({ playing: 1, waits: waits, entries: [] })
            t.app.calls = []
            return t
        }
        function press(t) {
            tryVerify(function () { return part(t, "barStrip").y === 0 }, 5000)
            mouseClick(part(t, "barPlay"))
            return t.app.calls.map(function (c) { return c.kind })
        }

        function test_a_mode_opened_asks_for_its_ambience_once() {
            var t = begun({ song: null, paused: false }, true)
            arrive(t, "haiku")
            compare(asked(t).length, 1)
            compare(asked(t)[0].args, ["haiku", 1.5])

            openFromBar(t, "garten")
            compare(asked(t).length, 2)
            compare(asked(t)[1].args, ["garten", 1.5])
        }

        // The big window comes back from the miniplayer, or finds the service playing.
        function test_a_window_that_opens_leaves_the_music_on() {
            var t = begun({ song: { id: "a", title: "A" }, paused: false }, true)
            arrive(t, "haiku")
            compare(asked(t).length, 0)

            openFromBar(t, "garten")
            compare(asked(t).length, 1)
        }

        // klang starts in a mode: the player opens after its page.
        function test_a_start_in_a_mode_waits_for_the_player() {
            var t = begun({}, false)
            arrive(t, "haiku")
            compare(asked(t).length, 0)

            t.app.status = JSON.stringify({ song: null, paused: false })
            t.app.ready = true
            tryVerify(function () { return asked(t).length === 1 })
            compare(asked(t)[0].args, ["haiku", 1.5])
        }

        // Left before the player was there: only the mode now open asks.
        function test_a_mode_left_early_asks_no_more() {
            var t = begun({}, false)
            arrive(t, "haiku")
            t.window.openMode("jetzt")
            arrive(t, "jetzt")
            t.app.status = JSON.stringify({ song: null, paused: false })
            t.app.ready = true
            wait(50)
            compare(asked(t).length, 0)
        }

        function test_neither_the_player_nor_the_settings_ask() {
            var t = start("jetzt")
            arrive(t, "jetzt")
            compare(asked(t).length, 0)

            openFromPlayer(t, "haiku")
            t.window.openSettings()
            settings(t)
            keyClick(Qt.Key_Escape)
            tryVerify(function () { return page(t).objectName !== "settings" })
            compare(asked(t).length, 1)
        }

        function test_play_in_an_ambience_brings_the_waiting_music() {
            var t = inside({ ambience: "haiku", paused: false }, 40)
            compare(part(t, "barPlay").icon.name, "media-playback-start")
            compare(part(t, "barPlay").enabled, true)
            compare(press(t), ["toQueue", "resume"])
            compare(t.app.calls[0].args, [1.5])
        }

        function test_with_nothing_waiting_it_pauses_the_ambience() {
            var t = inside({ ambience: "haiku", paused: false }, null)
            compare(part(t, "barPlay").enabled, true)
            compare(press(t), ["pause"])
        }

        // A mode that shows the queue leaves it to the ambience as it opens.
        function test_a_mode_of_the_queue_keeps_its_ambience_data() {
            return [{ tag: "linie" }, { tag: "theke" }]
        }
        function test_a_mode_of_the_queue_keeps_its_ambience(data) {
            var t = start("jetzt")
            arrive(t, "jetzt")
            t.app.settings = JSON.stringify({ ambience: true })
            t.app.calls = []
            openFromPlayer(t, data.tag)
            compare(t.app.count("toQueue"), 0)
        }
    }
}
