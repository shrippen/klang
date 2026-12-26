import QtQuick
import QtTest
import "data.js" as Data

// The modes that take the playing song along (`opens: song`), and Satz, which leaves the
// queue alone until one uses it.
Item {
    id: root
    width: 900
    height: 700

    ModeCase {
        name: "Carried"
        host: root

        readonly property var song: ({ id: "c", title: "Carried", artist: "C", duration: 200 })
        readonly property var sound: Object.assign({ energy: 0.5, valence: 0.5, bpm: 101 }, song)
        // Commands that would end or replace what plays.
        readonly property var ending: ["stop", "pause", "play", "playList", "playFrom", "fadeTo", "queueList", "toQueue", "ambience"]

        function data_() {
            return [{ tag: "Atemzug" }, { tag: "Lauschen" }, { tag: "Schaerfe" }, { tag: "Webstuhl" },
                    { tag: "Dirigent" }, { tag: "Pendel" }]
        }
        function playing() {
            return { status: JSON.stringify({ song: song, paused: false }) }
        }
        // Answers the mode's one load. As from the player, the song stands in it with its rank.
        function answer(m, catalog) {
            if (m.app.pending.catalog === undefined) {
                return
            }
            m.app.catalog = catalog
            m.app.end("catalog", catalog === "[]" ? "empty" : "ok", "")
        }
        function withSong(own) {
            return JSON.stringify(JSON.parse(Data.songs("a", 12)).concat([own]))
        }
        function scenes(m) {
            return m.app.calls.filter(function (c) { return c.kind === "scene" })
        }
        function parts(m) {
            verify(scenes(m).length > 0, "no scene")
            return JSON.parse(scenes(m)[0].args[0])
        }
        function part(m, id) {
            return parts(m).find(function (p) { return p.id === id })
        }
        function ends(m) {
            return m.app.calls.map(function (c) { return c.kind })
                .filter(function (k) { return ending.indexOf(k) >= 0 })
        }

        // The song ends while the mode still asks for its catalog: the next one is taken along.
        function test_a_song_that_ended_meanwhile_does_not_come_back_data() {
            return data_().filter(function (d) { return d.tag !== "Atemzug" })
        }
        function test_a_song_that_ended_meanwhile_does_not_come_back(data) {
            var m = open(data.tag, playing(), { carried: song })
            m.app.status = JSON.stringify({ song: { id: "d", title: "Next", artist: "D", duration: 200 }, paused: false })
            answer(m, withSong(sound))
            verify(part(m, "d"), "the scene leaves the song that plays out")
            verify(!part(m, "c"), "the ended song comes back")
        }

        function test_the_first_scene_names_the_carried_song_data() { return data_() }
        function test_the_first_scene_names_the_carried_song(data) {
            var m = open(data.tag, playing(), { carried: song })
            answer(m, withSong(sound))
            verify(part(m, "c"), "the scene leaves the song out")
            compare(ends(m), [])
        }

        function test_a_song_audiomuse_does_not_know_is_still_taken_data() { return data_() }
        function test_a_song_audiomuse_does_not_know_is_still_taken(data) {
            var m = open(data.tag, playing(), { carried: song })
            answer(m, Data.songs("a", 12))
            verify(part(m, "c"), "the scene leaves the song out")
        }

        // Nothing to add: the song plays on.
        function test_without_a_catalog_nothing_ends_the_song_data() { return data_() }
        function test_without_a_catalog_nothing_ends_the_song(data) {
            var m = open(data.tag, playing(), { carried: song })
            answer(m, "[]")
            verify(scenes(m).every(function (c) {
                return JSON.parse(c.args[0]).some(function (p) { return p.id === "c" })
            }))
            compare(ends(m), [])
        }

        // Ranks count within one load: asked alone, every song was the calmest and saddest.
        function test_the_song_is_ranked_within_the_catalog_data() {
            return data_().filter(function (d) { return d.tag !== "Atemzug" })
        }
        function test_the_song_is_ranked_within_the_catalog(data) {
            var m = open(data.tag, playing(), { carried: song })
            var loads = m.app.calls.filter(function (c) { return c.kind === "catalog" })
            compare(loads.length, 1)
            compare(loads[0].args[1], "c")
        }

        function test_a_mode_says_that_it_loads_data() {
            return data_().filter(function (d) { return d.tag !== "Atemzug" })
        }
        function test_a_mode_says_that_it_loads(data) {
            var m = open(data.tag, playing(), { carried: song })
            verify(["Lade", "Lädt", "Load"].some(function (w) { return says(m.page, w) }), "an empty page")
        }

        // AudioMuse knows the song, but no one its tempo.
        function test_a_song_without_tempo_borrows_one_data() {
            return [{ tag: "Dirigent", of: "refBpm" }, { tag: "Pendel", of: "tempo" }]
        }
        function test_a_song_without_tempo_borrows_one(data) {
            var m = open(data.tag, playing(), { carried: song })
            answer(m, withSong(Object.assign({}, sound, { bpm: 0 })))
            verify(m.page[data.of] > 0, "at " + m.page[data.of] + " bpm")
        }

        function test_without_a_carried_song_only_the_catalog_is_asked_data() { return data_() }
        function test_without_a_carried_song_only_the_catalog_is_asked(data) {
            var m = open(data.tag)
            compare(m.app.count("catalog"), 1)
            compare(typeof m.app.calls[0].args[0], "number")
        }

        function test_the_faced_and_the_focused_song_is_the_carried_one_data() {
            return [{ tag: "Lauschen" }, { tag: "Schaerfe" }]
        }
        function test_the_faced_and_the_focused_song_is_the_carried_one(data) {
            var m = open(data.tag, playing(), { carried: song })
            answer(m, withSong(sound))
            fuzzyCompare(part(m, "c").gain, 1, 0.001)
        }

        // The old fault: 20 s after opening, the drifting sentence replaced the queue.
        function test_the_sentence_leaves_the_queue_until_one_uses_it() {
            var m = open("Satz", { status: JSON.stringify({ song: { id: "a0" }, paused: false }) })
            m.app.catalog = Data.songs("a", 12)
            m.app.end("catalog", "ok", "")
            m.page.slip()
            compare(m.page.slipped, false)

            m.page.playFrom(0)
            m.page.slip()
            compare(m.page.slipped, true)
        }
    }
}
