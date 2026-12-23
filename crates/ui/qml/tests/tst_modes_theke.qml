import QtQuick
import QtTest

// The mode "Theke": the library as a person behind a counter. It holds the queue.
Item {
    id: root
    width: 1100
    height: 760

    ModeCase {
        name: "Theke"
        host: root

        function song(id, more) {
            return Object.assign({ id: id, title: "Title " + id, artist: "Vera", album: "Album " + id, albumId: "al-" + id,
                                   artists: [{ id: "vera", name: "Vera" }], contributors: [], year: 2020, plays: 3,
                                   duration: 200, cover: null }, more || {})
        }
        function status(one, more) {
            return JSON.stringify(Object.assign({ song: one, position: 50, length: 200, paused: false,
                                                  next: null, undo: null, sleep: { kind: "off" } }, more || {}))
        }
        function bar(one, props, width, height) {
            var m = open("Theke", Object.assign({ status: status(one === undefined ? song("s1") : one) }, props || {}))
            m.page.width = width || root.width
            m.page.height = height || root.height
            waitForRendering(m.page)
            return m
        }
        function find(m, name) {
            tryVerify(function () { return findChild(m.page, name) !== null }, 1000, name)
            return findChild(m.page, name)
        }
        function line(m) { return find(m, "line").text }
        function acts(m) { return m.page.answers.map(function (a) { return a.act }).join(" ") }
        function say(m, act) {
            // The buttons of the answers before are gone by now.
            wait(20)
            var at = m.page.answers.findIndex(function (a) { return a.act === act })
            verify(at >= 0, act + " not in " + acts(m))
            mouseClick(find(m, "answer" + at))
            waitForRendering(m.page)
        }
        function calls(m, kind) {
            return m.app.calls.filter(function (c) { return c.kind === kind }).map(function (c) { return c.args })
        }
        function catalog() {
            return JSON.stringify([{ id: "low", title: "Soft", artist: "X", energy: 0.2, valence: 0.5, duration: 100 },
                                   { id: "high", title: "Loud", artist: "Y", energy: 0.9, valence: 0.5, duration: 100 }])
        }
        // The player answers: first the mood of the song on, then the sample.
        function hear(m, energy) {
            m.app.catalog = JSON.stringify([{ id: "s1", energy: energy, valence: 0.5 }])
            m.app.end("catalog", "ok", "")
            m.app.catalog = catalog()
            m.app.end("catalog", "ok", "")
        }

        function test_opening_holds_the_queue_and_greets() {
            var m = bar()
            compare(m.app.count("toQueue"), 1)
            compare(m.app.count("scene"), 0)
            verify(line(m).length > 0)
            compare(acts(m), "calmer harder picks who after more")
        }

        function test_calmer_names_a_song_then_plays_it() {
            var m = bar()
            say(m, "calmer")
            hear(m, 0.6)
            verify(line(m).indexOf("Soft") >= 0, line(m))
            compare(calls(m, "playFrom").length, 0)
            say(m, "now")
            compare(calls(m, "playFrom")[0][0], '["low"]')
        }

        function test_calmer_after_the_song_queues_it() {
            var m = bar()
            say(m, "harder")
            hear(m, 0.6)
            say(m, "then")
            compare(calls(m, "queueAdd")[0].join(), '["high"],next')
        }

        function test_three_records_with_their_reasons_and_one_is_put_on() {
            var m = bar()
            say(m, "picks")
            m.app.picks = JSON.stringify([{ id: "p1", name: "Slow Light", artist: "A", reason: "often", songs: [] },
                                          { id: "p2", name: "Tide Table", artist: "B", reason: "barely", songs: [] }])
            m.app.end("picks", "ok", "")
            verify(line(m).indexOf("Slow Light") >= 0 && line(m).indexOf("Tide Table") >= 0, line(m))
            compare(acts(m), "pick pick back")
            keyClick(Qt.Key_2)
            m.app.shelf = JSON.stringify([{ id: "p2", name: "Tide Table", songs: [song("x"), song("y")] }])
            m.app.end("album", "ok", "")
            compare(calls(m, "playFrom")[0].join(), '["x","y"],0,next')
            verify(line(m).indexOf("Tide Table") >= 0, line(m))
        }

        function test_no_records_has_a_way_out() {
            var m = bar(null)
            say(m, "picks")
            m.app.end("picks", "empty", "")
            compare(acts(m), "retry settings back")
        }

        function test_where_was_i() {
            var m = bar(undefined, { begun: JSON.stringify([{ id: 7, kind: "album", named: { album: "Tide Table" }, song: song("t"), position: 65 }]) })
            say(m, "begun")
            verify(m.page.answers[0].text.indexOf("Tide Table") >= 0, m.page.answers[0].text)
            verify(m.page.answers[0].text.indexOf("1:05") >= 0, m.page.answers[0].text)
            keyClick(Qt.Key_1)
            compare(calls(m, "takeUp")[0].join(), "7")
        }

        function test_who_is_it_and_their_other_records() {
            var m = bar()
            say(m, "who")
            compare(calls(m, "artist")[0].join(), "vera")
            m.app.artist = JSON.stringify({ id: "vera", name: "Vera", albums: [{ id: "al-s1", name: "This" }, { id: "o", name: "Other", songs: [] }] })
            m.app.end("artist", "ok", "")
            compare(acts(m), "pick back")
            compare(m.page.answers[0].text, "Other")
        }

        function test_what_follows_and_sleeping() {
            var m = bar(undefined, { status: status(song("s1"), { next: { song: song("n") } }) })
            say(m, "after")
            verify(line(m).indexOf("Title n") >= 0, line(m))
            say(m, "back")
            say(m, "more")
            say(m, "sleep")
            compare(calls(m, "sleep")[0].join(), "song,0")
        }

        function test_undo_when_the_player_offers_it() {
            var m = bar(undefined, { status: status(song("s1"), { undo: { kind: "songs", count: 1 } }) })
            say(m, "undo")
            compare(m.app.count("undo"), 1)
        }

        function test_nothing_playing_and_no_server() {
            var m = bar(null)
            verify(line(m).length > 0)
            compare(acts(m), "picks surprise")
            var lost = bar(null, { ready: false, trouble: "No route to host" })
            verify(line(lost).indexOf("No route to host") >= 0, line(lost))
            compare(acts(lost), "retry settings")
        }

        function test_typing_finds_and_enter_takes_the_first() {
            var m = bar()
            keyClick(Qt.Key_S)
            var field = find(m, "field")
            verify(field.activeFocus)
            compare(field.text, "s")
            keyClick(Qt.Key_L)
            keyClick(Qt.Key_1)
            compare(field.text, "sl1")
            compare(calls(m, "find").pop()[0], "sl1")
            m.app.found = JSON.stringify({ songs: [{ id: "f1", title: "Slow", artist: "A" }], albums: [], artists: [] })
            m.app.end("find", "ok", "")
            compare(acts(m), "hit back")
            keyClick(Qt.Key_Return)
            compare(calls(m, "playFrom")[0].join(), '["f1"],0,next')
            compare(field.text, "")
        }

        function test_no_name_fits_then_the_sound_is_asked() {
            var m = bar()
            keyClick(Qt.Key_Slash)
            var field = find(m, "field")
            verify(field.activeFocus)
            compare(field.text, "")
            keyClick(Qt.Key_X)
            m.app.end("find", "empty", "")
            keyClick(Qt.Key_Return)
            compare(calls(m, "describe")[0][0], "x")
            keyClick(Qt.Key_Escape)
            verify(!field.activeFocus)
            compare(field.text, "")
        }

        function test_arrows_and_return_choose() {
            var m = bar()
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
            compare(calls(m, "picks").length, 1)
        }

        // The position is told several times a second.
        function test_the_answers_stay_while_the_song_goes_on() {
            var m = bar()
            var first = find(m, "answer0")
            first.forceActiveFocus()
            m.app.status = status(song("s1"), { position: 51 })
            wait(20)
            verify(find(m, "answer0") === first && first.activeFocus)
        }

        // A slow answer must not take over what was asked after it.
        function test_a_later_wish_drops_the_one_still_loading() {
            var m = bar()
            say(m, "calmer")
            say(m, "picks")
            var before = line(m)
            hear(m, 0.6)
            compare(line(m), before)
            m.app.picks = JSON.stringify([{ id: "p1", name: "Slow Light", artist: "A", reason: "often", songs: [] }])
            m.app.end("picks", "ok", "")
            compare(acts(m), "pick back")
        }

        function test_her_word_stays_when_the_waiting_song_comes_back() {
            var m = bar(null, { queue: JSON.stringify({ playing: 1, waits: 30, entries: [] }) })
            say(m, "resume")
            var word = line(m)
            m.app.status = status(song("s1"))
            compare(line(m), word)
        }

        function test_she_says_where_the_old_queue_went() {
            var m = bar()
            say(m, "harder")
            hear(m, 0.6)
            say(m, "now")
            var word = line(m)
            m.app.begun = JSON.stringify([{ id: 1, kind: "songs", count: 2, song: song("s1"), position: 50 }])
            verify(line(m).indexOf(word) === 0 && line(m).indexOf(m.page.t("Weiterhören", "Carry on")) > 0, line(m))
        }

        function test_an_album_not_heard_for_long_is_said() {
            var m = bar()
            m.app.shelf = JSON.stringify([{ id: "al-s1", name: "Album s1", lastDays: 900, songs: [] }])
            m.app.end("album", "ok", "")
            var year = String(new Date(Date.now() - 900 * 86400000).getFullYear())
            verify(line(m).indexOf(year) >= 0, line(m))
        }

        function test_paused_the_record_stands() {
            var m = bar()
            verify(find(m, "counter").turning)
            m.app.status = status(song("s1"), { paused: true })
            verify(!find(m, "counter").turning)
            compare(acts(m).split(" ")[0], "resume")
        }

        function test_a_record_put_aside_is_not_offered_again() {
            var m = bar()
            say(m, "more")
            say(m, "note")
            compare(calls(m, "noteLater")[0].join(), "al-s1")
            m.app.laterIds = '["al-s1"]'
            say(m, "more")
            verify(acts(m).indexOf("note") < 0, acts(m))
        }

        function test_narrow_scene_on_top_and_answers_inside() {
            var m = bar(undefined, {}, 460, 760)
            var scene = find(m, "scene")
            var talk = find(m, "talk")
            verify(scene.width > 440 && scene.height < 0.45 * 760, scene.width + "x" + scene.height)
            verify(talk.y >= scene.y + scene.height)
            var last = find(m, "answer5")
            verify(last.mapToItem(m.page, 0, last.height).y < 760)
        }
    }
}
