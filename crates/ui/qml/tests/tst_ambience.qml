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

            openFromBar(t, "wetter")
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

        // How a mode opens: `opens` in modes.yaml.
        function song(id) { return { id: id, title: id.toUpperCase() } }
        function entries(id) {
            return [{ key: 1, broken: false, next: false, song: song(id) }]
        }
        // From the player into `id`, with `status` and the queue's song "q" waiting at `waits`.
        function into(id, status, waits) {
            var t = start("jetzt")
            arrive(t, "jetzt")
            t.app.status = JSON.stringify(status)
            t.app.queue = JSON.stringify({ playing: 1, waits: waits, entries: entries("q") })
            t.app.calls = []
            openFromPlayer(t, id)
            return t
        }
        function kinds(t) {
            return t.app.calls.map(function (c) { return c.kind }).filter(function (k) {
                return ["ambience", "toQueue"].indexOf(k) >= 0
            })
        }

        function test_opening_data() {
            var playing = { song: song("q"), paused: false }
            var paused = { song: song("q"), paused: true }
            var silent = { song: null, paused: false }
            var under = { song: null, paused: false, ambience: "wetter" }
            var held = { song: null, paused: true, ambience: "wetter" }
            var rests = { song: null, paused: false, ambience: "wetter", rests: true }
            var scene = { song: song("x"), paused: false, scene: true, voices: [{ id: "x", level: 1, heard: 0 }] }
            var alone = Object.assign({}, scene, { rests: true })
            // Asked for, its sound still on the way: the queue's song plays.
            var ordered = { song: song("q"), paused: false, scene: true, ambience: "wetter", rests: false }
            return [
                { tag: "queue, playing", mode: "linie", status: playing, waits: null, kinds: ["toQueue"], carried: null },
                { tag: "queue, under an ambience", mode: "linie", status: under, waits: 40, kinds: ["toQueue"], carried: null },
                { tag: "queue, held under an ambience", mode: "linie", status: held, waits: 40, kinds: ["toQueue"], carried: null },
                { tag: "queue, not playing before the ambience", mode: "linie", status: rests, waits: 40, kinds: ["ambience"], carried: null },
                { tag: "queue, under a scene", mode: "linie", status: scene, waits: 40, kinds: ["toQueue"], carried: null },
                { tag: "queue, under a scene without a queue", mode: "linie", status: alone, waits: null, kinds: ["ambience"], carried: null },
                { tag: "queue, a mode's sound on its way", mode: "linie", status: ordered, waits: null, kinds: ["toQueue"], carried: null },
                { tag: "song, a mode's sound on its way", mode: "lauschen", status: ordered, waits: null, kinds: [], carried: "q" },
                { tag: "queue, silent", mode: "linie", status: silent, waits: null, kinds: ["ambience"], carried: null },
                { tag: "queue, silent queue after a restart", mode: "linie", status: silent, waits: 40, kinds: ["ambience"], carried: null },
                { tag: "queue, paused", mode: "linie", status: paused, waits: null, kinds: ["ambience"], carried: null },
                { tag: "song, playing", mode: "lauschen", status: playing, waits: null, kinds: [], carried: "q" },
                { tag: "song, under an ambience", mode: "lauschen", status: under, waits: 40, kinds: ["toQueue"], carried: "q" },
                { tag: "song, not playing before the ambience", mode: "lauschen", status: rests, waits: 40, kinds: ["ambience"], carried: null },
                { tag: "song, under a scene", mode: "lauschen", status: scene, waits: 40, kinds: [], carried: "x" },
                { tag: "song, under a scene without a queue", mode: "lauschen", status: alone, waits: null, kinds: [], carried: "x" },
                { tag: "song, held under an ambience", mode: "lauschen", status: held, waits: 40, kinds: ["ambience"], carried: null },
                { tag: "song, silent", mode: "lauschen", status: silent, waits: null, kinds: ["ambience"], carried: null },
                { tag: "song, paused", mode: "lauschen", status: paused, waits: null, kinds: ["ambience"], carried: null },
                { tag: "ambience, playing", mode: "wetter", status: playing, waits: null, kinds: ["ambience"], carried: null },
            ]
        }
        function test_opening(data) {
            var t = into(data.mode, data.status, data.waits)
            compare(kinds(t), data.kinds)
            var carried = page(t).carried
            compare(carried ? carried.id : null, data.carried)
        }

        // An internet radio goes on under a mode of the queue (`toQueue` leaves it alone); a mode of a song cannot take it.
        function station(state) {
            return { song: null, paused: state === "paused", onAir: { id: "r", name: "R", state: state, title: "", why: "" } }
        }
        function test_a_mode_opens_over_an_internet_radio_data() {
            return [{ tag: "queue", mode: "linie", state: "playing", asks: ["toQueue"] },
                    { tag: "queue, buffering", mode: "theke", state: "buffering", asks: ["toQueue"] },
                    { tag: "queue, paused", mode: "linie", state: "paused", asks: ["ambience"] },
                    { tag: "queue, failed", mode: "linie", state: "failed", asks: ["ambience"] },
                    { tag: "song", mode: "lauschen", state: "playing", asks: ["ambience"] },
                    { tag: "ambience", mode: "wetter", state: "playing", asks: ["ambience"] }]
        }
        function test_a_mode_opens_over_an_internet_radio(data) {
            compare(kinds(into(data.mode, station(data.state), 12)), data.asks)
        }

        // From a mode with its own sound into one that takes a song: a station waits under it,
        // not the queue's song.
        function test_a_song_mode_over_a_waiting_station() {
            var waiting = { song: null, paused: false, ambience: "wetter", rests: false,
                            airWaits: { id: "r", name: "R", state: "paused", title: "", why: "" } }
            var t = into("lauschen", waiting, 40)
            compare(kinds(t), ["ambience"])
            compare(page(t).carried, null)
        }

        function test_the_bar_brings_a_waiting_station_like_the_media_key() {
            var t = inside({ ambience: "haiku", paused: false,
                             airWaits: { id: "r", name: "R", state: "paused", title: "", why: "" } }, null)
            compare(press(t), ["toQueue", "resume"])
        }

        function test_linie_and_theke_open_on_the_queue_with_ambience_off_too_data() {
            return [{ tag: "linie" }, { tag: "theke" }, { tag: "block" }]
        }
        function test_linie_and_theke_open_on_the_queue_with_ambience_off_too(data) {
            var t = start("jetzt", {}, { settings: JSON.stringify({ ambience: false }) })
            arrive(t, "jetzt")
            t.app.status = JSON.stringify({ song: song("x"), paused: false, voices: [{ id: "x" }] })
            t.app.queue = JSON.stringify({ playing: 1, waits: 40, entries: entries("q") })
            t.app.calls = []
            openFromPlayer(t, data.tag)
            compare(t.app.count("toQueue"), 1)
        }
    }
}
