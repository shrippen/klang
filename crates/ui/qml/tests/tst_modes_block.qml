import QtQuick
import QtTest
import "../modes/block.js" as Block

// The mode "Block": albums as a house. A ring plays one album to its end, then silence.
Item {
    id: root
    width: 1100
    height: 760

    ModeCase {
        name: "Block"
        host: root

        function init() {
            Block.remember(null)
        }

        function album(id, year, lastDays, artist) {
            return { id: id, name: "Name " + id, artist: artist || "Artist " + id, year: year,
                     lastDays: lastDays, cover: "c-" + id, duration: 600, songs: [] }
        }
        // Two decades and the attic; "a" and "c" are by the same hands.
        function shelf() {
            return [album("a", 2021, 2, "Twin"), album("b", 2024, 400), album("c", 1998, 90, "Twin"),
                    album("d", 1995, null), album("e", null, 30)]
        }
        function songs(id) {
            return [1, 2, 3].map(function (i) {
                return { id: id + i, title: "Song " + i, artist: "Artist " + id, albumId: id, duration: 200 }
            })
        }

        // The house with its albums in.
        function move_in(list, width, height) {
            var m = open("Block")
            m.page.width = width || root.width
            m.page.height = height || root.height
            m.app.albums = JSON.stringify(list || shelf())
            m.app.end("albums", "ok", "")
            waitForRendering(m.page)
            return m
        }
        // Rows and windows are made at the next frame.
        function find(m, name) {
            tryVerify(function () { return findChild(m.page, name) !== null }, 1000, name)
            var item = findChild(m.page, name)
            return item
        }
        function calls(m, kind) {
            return m.app.calls.filter(function (c) { return c.kind === kind }).map(function (c) { return c.args })
        }
        // The player answers the album asked for.
        function answer(m, id) {
            var one = album(id, 2000, 10)
            one.songs = songs(id)
            m.app.shelf = JSON.stringify([one])
            m.app.end("album", "ok", "")
        }
        function ring(m, id) {
            mouseClick(find(m, "window-" + id))
            answer(m, id)
        }
        // The queue and status as the player tells them for album `id`, its song `at` sounding.
        function sound(m, id, at, position, firstKey, paused) {
            var list = songs(id)
            var key = firstKey || 10
            m.app.queue = JSON.stringify({ playing: key + at, waits: null, entries: list.map(function (s, i) {
                return { key: key + i, broken: false, next: false, song: s }
            }) })
            m.app.status = JSON.stringify({ song: list[at], position: position, length: 200, paused: paused === true })
        }
        function hush(m) {
            m.app.status = JSON.stringify({ song: null, position: 0, length: null, paused: false })
        }

        // An internet radio is on; the album waits behind it.
        function station(m, id) {
            var list = songs(id)
            m.app.queue = JSON.stringify({ playing: 10, waits: 40, entries: list.map(function (s, i) {
                return { key: 10 + i, broken: false, next: false, song: s }
            }) })
            m.app.status = JSON.stringify({ song: null, position: 130, length: null, paused: false,
                                            onAir: { id: "r", name: "R", state: "playing", title: "", why: "" } })
        }

        function test_the_album_behind_a_station_is_played_by_its_window() {
            var m = move_in()
            station(m, "a")
            m.app.calls = []
            mouseClick(find(m, "window-a"))
            var kinds = m.app.calls.map(function (c) { return c.kind })
                .filter(function (k) { return ["leaveLive", "resume", "playFrom"].indexOf(k) >= 0 })
            compare(kinds, ["leaveLive", "resume"])
        }

        function test_the_board_says_no_silence_while_a_station_runs() {
            var m = move_in()
            ring(m, "a")
            sound(m, "a", 0, 10)
            station(m, "a")
            var said = find(m, "boardStatus").text
            verify(said.indexOf(m.page.t("Sender", "station")) >= 0, said)
            verify(said.indexOf(m.page.t("Stille", "silence")) < 0, said)
            var bar = findChild(m.page, "songBar")
            verify(!bar || !bar.visible || bar.width === 0, "the station's seconds as a place")
        }

        function test_the_board_says_how_the_station_is() {
            var m = move_in()
            ring(m, "a")
            sound(m, "a", 0, 10)
            station(m, "a")
            var now = JSON.parse(m.app.status)
            now.paused = true
            now.onAir.state = "paused"
            m.app.status = JSON.stringify(now)
            compare(find(m, "boardStatus").text,
                    m.page.t("Ein Sender ist angehalten, das Album wartet.", "A station is paused, the album waits."))
        }

        function test_opening_changes_nothing() {
            var m = move_in()
            var touched = m.app.calls.filter(function (c) {
                return ["playFrom", "playList", "queueList", "toQueue", "scene", "stop", "pause", "repeat"].indexOf(c.kind) >= 0
            })
            compare(touched.length, 0)
        }

        function test_floors_by_decade_with_the_attic_on_top() {
            var m = move_in()
            var attic = find(m, "sign--1")
            var young = find(m, "sign-2020")
            var old = find(m, "sign-1990")
            verify(attic.mapToItem(root, 0, 0).y < young.mapToItem(root, 0, 0).y)
            verify(young.mapToItem(root, 0, 0).y < old.mapToItem(root, 0, 0).y)
        }

        function test_brightness_by_last_heard() {
            var m = move_in()
            verify(find(m, "window-a").lit > find(m, "window-c").lit)
            compare(find(m, "window-b").lit, 0)
            compare(find(m, "window-d").lit, 0)
        }

        function test_a_ring_plays_the_album_whole_then_stops() {
            var m = move_in()
            m.app.status = JSON.stringify({ song: null, repeat: "all" })
            mouseClick(find(m, "window-c"))
            compare(calls(m, "album")[0][0], "c")
            compare(calls(m, "playFrom").length, 0)
            answer(m, "c")
            compare(calls(m, "playFrom").length, 1)
            compare(calls(m, "playFrom")[0].join(" "), '["c1","c2","c3"] 0 stop never')
            compare(calls(m, "repeat")[0][0], "off")
        }

        function test_the_playing_window_again_does_nothing() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 1, 20)
            mouseClick(find(m, "window-c"))
            compare(calls(m, "playFrom").length, 1)
            compare(calls(m, "album").length, 1)
            compare(calls(m, "jump").length, 0)
        }

        // Put on elsewhere: a click shows its songs and leaves it alone.
        function test_a_playing_window_not_rung_is_only_shown() {
            var m = move_in()
            sound(m, "c", 1, 20)
            verify(find(m, "window-c").playing)
            mouseClick(find(m, "window-c"))
            answer(m, "c")
            compare(calls(m, "playFrom").length, 0)
            mouseClick(find(m, "song-2"))
            compare(calls(m, "playFrom")[0].join(" "), '["c1","c2","c3"] 2 stop never')
        }

        function test_a_paused_window_goes_on() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 1, 20, 10, true)
            mouseClick(find(m, "window-c"))
            compare(m.app.count("resume"), 1)
            compare(calls(m, "playFrom").length, 1)
        }

        function test_a_song_on_the_board_goes_on_from_there() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 0, 5)
            mouseClick(find(m, "song-2"))
            compare(calls(m, "jump")[0][0], 12)
            compare(calls(m, "playFrom").length, 1)
        }

        function test_the_board_says_when_silence_comes() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 1, 50)
            m.page.now = new Date(2026, 0, 1, 3, 45, 0).getTime() / 1000
            var text = find(m, "boardStatus").text
            // 150 s of this song and 200 of the last.
            verify(text.indexOf("03:50") >= 0, text)
            verify(find(m, "boardAlbum").text.indexOf("Name c") >= 0)
        }

        function test_after_the_last_song_silence() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 2, 190)
            verify(!m.page.silent)
            verify(!find(m, "window-a").dimmed)
            hush(m)
            verify(m.page.silent)
            verify(find(m, "boardStatus").text.indexOf(m.page.t("Stille", "Silence")) >= 0)
            verify(find(m, "window-a").dimmed)
            verify(!find(m, "window-c").dimmed)
            compare(find(m, "window-c").lit, 1)
            compare(calls(m, "playFrom").length, 1)
            compare(m.app.count("radio") + m.app.count("play"), 0)
            // Rung again, it plays again.
            mouseClick(find(m, "window-c"))
            answer(m, "c")
            compare(calls(m, "playFrom").length, 2)
        }

        // A stop in the middle of the album is no end of it.
        function test_a_stop_is_not_the_end() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 1, 20)
            var queue = JSON.parse(m.app.queue)
            queue.waits = 20
            m.app.queue = JSON.stringify(queue)
            hush(m)
            verify(!m.page.silent)
        }

        function test_another_queue_ends_the_visit() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 0, 5)
            verify(m.page.rung)
            sound(m, "a", 0, 1, 40)
            verify(!m.page.rung)
            hush(m)
            verify(!m.page.silent)
        }

        // The same album put on before the ring is not taken for the rung one.
        function test_the_old_queue_is_not_taken_for_the_ring() {
            var m = move_in()
            sound(m, "c", 2, 100, 3, true)
            m.app.status = JSON.stringify({ song: null })
            ring(m, "c")
            verify(!m.page.silent)
            sound(m, "c", 0, 1, 10)
            verify(m.page.rung)
            verify(find(m, "boardStatus").text !== "")
        }

        function test_opened_again_it_still_knows_the_ring() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 1, 50)
            var queue = m.app.queue
            var status = m.app.status
            m.page.destroy()
            var again = open("Block", { queue: queue, status: status })
            answer(again, "c")
            verify(again.page.rung)
        }

        function test_windows_of_the_same_artist_are_marked_while_it_plays() {
            var m = move_in()
            verify(!find(m, "window-a").mark)
            sound(m, "c", 0, 5)
            verify(find(m, "window-a").mark)
            verify(!find(m, "window-b").mark)
            verify(!find(m, "window-c").mark)
        }

        function test_nothing_moves_unless_it_sounds() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 0, 5)
            var glass = find(m, "window-c")
            compare(glass.lively, glass.motion)
            sound(m, "c", 0, 5, 10, true)
            verify(!glass.lively)
            hush(m)
            verify(!glass.lively)
            verify(!find(m, "window-a").lively)
        }

        function test_keys_walk_the_windows_and_ring() {
            var m = move_in()
            // From the attic down: e; b, a (newest floor: 2021 before 2024); d, c.
            compare(m.page.selected, "e")
            keyClick(Qt.Key_Down)
            var row = m.page.selected
            verify(row === "a" || row === "b", row)
            keyClick(Qt.Key_Home)
            compare(m.page.selected, "a")
            keyClick(Qt.Key_Right)
            compare(m.page.selected, "b")
            keyClick(Qt.Key_Left)
            compare(m.page.selected, "a")
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_End)
            compare(m.page.selected, "c")
            tryVerify(function () { return find(m, "window-c").activeFocus })
            keyClick(Qt.Key_Return)
            compare(calls(m, "album")[0][0], "c")
            keyClick(Qt.Key_Up)
            keyClick(Qt.Key_Up)
            compare(m.page.selected, "e")
        }

        function test_windows_are_named_for_the_ear() {
            var m = move_in()
            var name = find(m, "window-c").Accessible.name
            ;["Name c", "Twin", "1998"].forEach(function (part) { verify(name.indexOf(part) >= 0, name) })
            verify(name.indexOf("2 ") >= 0, name)
        }

        function test_the_bell_into_the_dark() {
            var m = move_in()
            mouseClick(find(m, "dark"))
            var id = calls(m, "album")[0][0]
            verify(id === "b" || id === "d", id)
            answer(m, id)
            compare(calls(m, "playFrom").length, 1)
        }

        function test_the_whole_library_comes_in_pages() {
            var m = open("Block")
            var page = m.page.pageSize
            var list = []
            for (var i = 0; i < page; i++) {
                list.push(album("p" + i, 1980, 5))
            }
            m.app.albums = JSON.stringify(list)
            m.app.end("albums", "ok", "")
            compare(calls(m, "albums").length, 2)
            compare(calls(m, "albums")[1][2], page)
            m.app.albums = JSON.stringify([album("last", 1970, 5)])
            m.app.end("albums", "ok", "")
            compare(m.page.albums.length, page + 1)
            compare(calls(m, "albums").length, 2)
        }

        // 300 albums: windows stay large enough, and only those in sight ask for covers.
        function test_three_hundred_albums() {
            var list = []
            for (var i = 0; i < 300; i++) {
                list.push(album("n" + i, 1960 + i % 66, i % 500))
            }
            var m = move_in(list)
            var first = find(m, "window-" + m.page.selected)
            verify(first.glassSize >= 44, first.glassSize)
            var asked = m.app.count("cover")
            verify(asked > 0 && asked < 150, asked)
            keyClick(Qt.Key_End)
            for (var k = 0; k < 40; k++) {
                keyClick(Qt.Key_Down)
            }
            tryVerify(function () { return find(m, "window-" + m.page.selected).activeFocus })
        }

        // The board opens below and the house gets lower: the window rung stays in sight.
        function test_narrow_the_rung_window_stays_in_sight() {
            var list = []
            for (var i = 0; i < 60; i++) {
                list.push(album("n" + i, 1960 + i, i))
            }
            var m = move_in(list, 460, 760)
            var house = find(m, "house")
            for (var k = 0; k < 30; k++) {
                keyClick(Qt.Key_Down)
            }
            var id = m.page.selected
            ring(m, id)
            sound(m, id, 0, 1)
            wait(50)
            tryVerify(function () {
                var window = findChild(m.page, "window-" + id)
                var y = window ? window.mapToItem(house, 0, 0).y : -1
                return y >= 0 && y + window.height <= house.height + 1
            }, 1000)
        }

        function test_the_board_says_how_long_the_album_takes() {
            var m = move_in()
            ring(m, "c")
            verify(labelSays(m.page, "3 " + m.page.t("Lieder", "songs") + " · 10 min"))
        }

        // The queue of `m` waits at `at` s of its entry `index`; `voice`: an album's song a
        // mode's scene sings over it.
        function wait_at(m, at, index, voice) {
            var queue = JSON.parse(m.app.queue)
            queue.waits = at
            queue.playing = queue.entries[index].key
            m.app.queue = JSON.stringify(queue)
            m.app.status = JSON.stringify({ song: voice ? songs(voice)[0] : null, position: 0, length: null, paused: false })
        }
        function said(m) { return find(m, "boardStatus").text }
        function opening(m) { return m.page.t("Die Tür", "The door") }

        function test_under_a_scene_no_time_is_named() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 1, 50)
            wait_at(m, 50, 1, "a")
            verify(!/\d\d:\d\d/.test(said(m)), said(m))
        }

        // The window brings the queue back (tst_ambience); the page does not resume another one.
        function test_opened_under_a_scene_another_queue_stays_waiting() {
            var m = move_in()
            sound(m, "c", 1, 50)
            wait_at(m, 50, 1, "a")
            var again = open("Block", { queue: m.app.queue, status: m.app.status })
            compare(again.app.count("toQueue") + again.app.count("resume"), 0)
        }

        function test_the_last_song_still_loading_is_no_silence() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 0, 5)
            var queue = JSON.parse(m.app.queue)
            queue.playing = queue.entries[2].key
            m.app.queue = JSON.stringify(queue)
            hush(m)
            verify(!m.page.silent, said(m))
            sound(m, "c", 2, 5)
            hush(m)
            verify(m.page.silent)
        }

        function test_the_last_song_started_anew_is_no_silence() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 2, 100)
            mouseClick(find(m, "song-2"))
            hush(m)
            verify(!m.page.silent, said(m))
        }

        function test_an_album_that_ended_while_away_is_silent() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 0, 5)
            var queue = JSON.parse(m.app.queue)
            queue.playing = queue.entries[2].key
            m.page.destroy()
            var again = open("Block", { queue: JSON.stringify(queue) })
            verify(again.page.silent)
        }

        function test_the_dark_bell_knows_what_was_heard_here() {
            var m = move_in()
            sound(m, "b", 0, 5)
            sound(m, "d", 0, 5, 20)
            hush(m)
            mouseClick(find(m, "dark"))
            var id = calls(m, "album")[0][0]
            verify(id !== "b" && id !== "d", id)
        }

        function test_a_paused_window_not_rung_goes_on() {
            var m = move_in()
            sound(m, "c", 1, 20, 10, true)
            mouseClick(find(m, "window-c"))
            compare(m.app.count("resume"), 1)
            compare(calls(m, "playFrom").length, 0)
        }

        function test_a_stopped_window_goes_on() {
            var m = move_in()
            sound(m, "c", 1, 20)
            wait_at(m, 20, 1)
            mouseClick(find(m, "window-c"))
            compare(m.app.count("resume"), 1)
            compare(calls(m, "playFrom").length, 0)
        }

        function test_stopped_the_time_left_counts_from_where_it_waits() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 1, 50)
            wait_at(m, 150, 1)
            // 50 s of this song and 200 of the last.
            verify(said(m).indexOf("4 min") >= 0, said(m))
        }

        function test_an_album_that_cannot_be_loaded_says_so() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 0, 0)
            var queue = JSON.parse(m.app.queue)
            queue.entries.forEach(function (e) { e.broken = true })
            hush(m)
            m.app.queue = JSON.stringify(queue)
            verify(said(m).indexOf(opening(m)) < 0 && said(m) !== "", said(m))
            verify(said(m).indexOf(m.page.t("laden", "load")) >= 0, said(m))
        }

        // The songs before it are fine: not "none of them".
        function test_a_last_song_that_cannot_be_loaded_is_the_rest() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 2, 0)
            var queue = JSON.parse(m.app.queue)
            queue.entries[2].broken = true
            hush(m)
            m.app.queue = JSON.stringify(queue)
            compare(said(m), m.page.t("Der Rest lässt sich nicht laden.", "The rest cannot be loaded."))
        }

        // The queue halts at a song of "c" but goes on with others: the ring plays the album.
        function test_a_mixed_queue_is_not_the_album_data() {
            return [{ tag: "paused", stopped: false }, { tag: "stopped", stopped: true }]
        }
        function test_a_mixed_queue_is_not_the_album(data) {
            var m = move_in()
            sound(m, "c", 1, 20, 10, true)
            var queue = JSON.parse(m.app.queue)
            queue.entries[2].song.albumId = "b"
            m.app.queue = JSON.stringify(queue)
            if (data.stopped) {
                wait_at(m, 20, 1)
            }
            ring(m, "c")
            compare(m.app.count("resume"), 0)
            compare(calls(m, "playFrom").length, 1)
        }

        // Another mode sings a song of "c" over a queue that waits.
        function test_a_voice_of_a_scene_is_not_the_album() {
            var m = move_in()
            sound(m, "a", 1, 20)
            var queue = JSON.parse(m.app.queue)
            queue.waits = 20
            m.app.queue = JSON.stringify(queue)
            m.app.status = JSON.stringify({ song: songs("c")[0], position: 5, length: 200, paused: false })
            ring(m, "c")
            compare(calls(m, "playFrom").length, 1)
        }

        function test_in_the_silence_no_window_is_framed() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 2, 190)
            var frame = findChild(find(m, "window-c"), "playFrame")
            verify(frame.visible)
            hush(m)
            verify(!frame.visible)
            compare(find(m, "window-c").lit, 1)
        }

        function test_narrow_the_board_stands_below() {
            var m = move_in(null, 460, 760)
            var house = find(m, "house")
            var board = find(m, "board")
            verify(house.width > 440, house.width)
            verify(board.mapToItem(root, 0, 0).y >= house.mapToItem(root, 0, 0).y + house.height - 1)
            verify(find(m, "window-a").glassSize >= 44)
        }

        function test_an_empty_library_has_no_house() {
            var m = open("Block")
            m.app.end("albums", "empty", "")
            verify(says(m.page, m.page.t("Noch wohnt hier niemand", "Nobody lives here yet")))
            verify(!find(m, "house").visible)
        }

        function test_a_failed_load_says_why() {
            var m = open("Block")
            m.app.trouble = "no server"
            m.app.end("albums", "failed", "no server")
            verify(says(m.page, "no server"))
        }

        function test_the_silence_counts_the_tempo() {
            var m = move_in()
            ring(m, "c")
            sound(m, "c", 1, 50)
            var status = JSON.parse(m.app.status)
            status.tempo = 200
            m.app.status = JSON.stringify(status)
            m.page.now = new Date(2026, 0, 1, 3, 45, 0).getTime() / 1000
            // 350 s of songs: 175.
            var text = find(m, "boardStatus").text
            verify(text.indexOf("03:47") >= 0, text)
        }
    }
}
