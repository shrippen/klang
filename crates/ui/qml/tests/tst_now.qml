import QtQuick
import QtTest

// The tab "Jetzt" against the fake app: what it shows of status and queue, and what its
// controls ask of the player.
Item {
    id: root
    width: 460
    height: 1400

    TestCase {
        name: "NowTab"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))

        property Component spyMaker: Component { SignalSpy {} }

        function song(id) {
            return { id: id, title: "Title " + id, artist: "Artist " + id, album: "Album", duration: 100, cover: "al-" + id }
        }

        // The queue of these ids, keys 1, 2, …; `playing` is a key or null.
        function queueOf(ids, playing, waits) {
            var entries = ids.map(function (id, i) { return { key: i + 1, broken: false, song: song(id) } })
            return JSON.stringify({ playing: playing, waits: waits === undefined ? null : waits, entries: entries })
        }

        function playing(id, position, paused) {
            return JSON.stringify({ song: song(id), next: null, position: position, length: 100, paused: paused === true })
        }

        function open(props) {
            var app = createTemporaryObject(fakeMaker, root, props || {})
            verify(app, fakeMaker.errorString())
            var page = createTemporaryObject(maker, root, { app: app, width: root.width, height: root.height })
            verify(page, maker.errorString())
            waitForRendering(page)
            return { app: app, page: page }
        }

        function find(page, name) {
            var item = findChild(page, name)
            verify(item, name)
            return item
        }

        function titles(page) {
            var model = find(page, "coming").model
            var out = []
            for (var i = 0; i < model.count; i++) {
                out.push(model.get(i).title.substring(6))
            }
            return out.join(" ")
        }

        function last(app) {
            var call = app.calls[app.calls.length - 1]
            return call.kind + " " + call.args.join(",")
        }

        function test_what_comes_is_listed_without_the_song_playing() {
            var t = open({ status: playing("b", 10), queue: queueOf(["a", "b", "c", "d"], 2) })
            compare(titles(t.page), "c d")
            compare(t.page.song.id, "b")
            compare(find(t.page, "position").text, "0:10")
            // 90 s of b and 200 s to come.
            compare(t.page.comingSeconds, 200)
            verify(find(t.page, "comingText").text.indexOf("2 Songs") >= 0
                || find(t.page, "comingText").text.indexOf("2 songs") >= 0)
        }

        // The headings of the list: the text of each visible group heading.
        function headings(page) {
            var out = []
            var items = find(page, "coming").contentItem.children
            for (var i = 0; i < items.length; i++) {
                if (items[i].objectName === "group" && items[i].height > 0) {
                    out.push(items[i].children[0].text)
                }
            }
            return out
        }

        function test_songs_added_next_stand_under_their_own_heading() {
            var entries = ["a", "x", "y", "b"].map(function (id, i) {
                return { key: i + 1, broken: false, next: id === "x" || id === "y", song: song(id) }
            })
            var queue = JSON.stringify({ playing: 1, waits: null, entries: entries })
            var t = open({ status: playing("a", 5), queue: queue })
            compare(titles(t.page), "x y b")
            verify(t.page.hasNext)
            var texts = headings(t.page)
            compare(texts.length, 2)
            verify(texts[0] === "Als Nächstes" || texts[0] === "Up next", texts[0])
            verify(texts[1] === "Danach" || texts[1] === "Later", texts[1])
        }

        // After going back: a comes again before x and y, without a heading of its own.
        function test_a_song_coming_again_before_the_marked_has_no_heading() {
            var entries = ["z", "a", "x", "y", "b"].map(function (id, i) {
                return { key: i + 1, broken: false, next: id === "x" || id === "y", song: song(id) }
            })
            var queue = JSON.stringify({ playing: 1, waits: null, entries: entries })
            var t = open({ status: playing("z", 5), queue: queue })
            compare(titles(t.page), "a x y b")
            var texts = headings(t.page)
            compare(texts.length, 2)
            verify(texts[0] === "Als Nächstes" || texts[0] === "Up next", texts[0])
            verify(texts[1] === "Danach" || texts[1] === "Later", texts[1])
        }

        function test_without_marked_songs_there_is_no_heading() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a", "b", "c"], 1) })
            verify(!t.page.hasNext)
            compare(headings(t.page).length, 0)
            // The list shows its section items whatever they say: the words must hide themselves.
            var items = find(t.page, "coming").contentItem.children
            for (var i = 0; i < items.length; i++) {
                if (items[i].objectName === "group") {
                    verify(!items[i].children[0].visible, items[i].children[0].text)
                }
            }
        }

        // After a restart: nothing sounds, the song and its second are there, play goes on.
        function test_a_waiting_queue_shows_its_song_and_goes_on() {
            var t = open({ status: JSON.stringify({ song: null }), queue: queueOf(["a", "b", "c"], 2, 63) })
            compare(t.page.song.id, "b")
            compare(find(t.page, "position").text, "1:03")
            verify(!find(t.page, "seek").enabled)
            mouseClick(find(t.page, "play"))
            compare(last(t.app), "resume ")
        }

        // With smart mix "next" may wait for the bar line: the button says so until then.
        function test_a_waiting_skip_shows_on_its_button() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a", "b"], 1) })
            verify(!find(t.page, "skip").checked)
            var waits = JSON.parse(playing("a", 5))
            waits.skipWaits = true
            t.app.status = JSON.stringify(waits)
            verify(find(t.page, "skip").checked)
            mouseClick(find(t.page, "skip"))
            compare(last(t.app), "skip ")
            verify(find(t.page, "skip").checked, "the click keeps the binding")
        }

        function test_the_buttons() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a", "b"], 1) })
            mouseClick(find(t.page, "play"))
            compare(last(t.app), "pause ")
            t.app.status = playing("a", 5, true)
            mouseClick(find(t.page, "play"))
            compare(last(t.app), "resume ")
            mouseClick(find(t.page, "skip"))
            compare(last(t.app), "skip ")
            mouseClick(find(t.page, "back"))
            compare(last(t.app), "back ")
            mouseClick(find(t.page, "clear"))
            compare(last(t.app), "queueClear ")
        }

        function test_the_volume_stands_below_the_controls_of_a_song() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a"], 1) })
            var row = find(t.page, "volumeRow")
            var play = find(t.page, "play")
            verify(row.visible)
            verify(row.mapToItem(t.page, 0, 0).y >= play.mapToItem(t.page, 0, play.height).y)
            verify(row.width < find(t.page, "coming").inner)
            t.app.status = JSON.stringify({ song: null })
            t.app.queue = queueOf([], null)
            verify(!row.visible)
        }

        function test_save_queue_is_off_for_an_empty_queue() {
            var t = open({})
            compare(find(t.page, "saveQueue").enabled, false)
        }

        function test_save_queue_asks_a_name_and_sends_all_but_broken() {
            var queue = JSON.parse(queueOf(["a", "b", "c", "d"], 2))
            queue.entries[2].broken = true
            var t = open({ status: playing("b", 5), queue: JSON.stringify(queue) })
            var button = find(t.page, "saveQueue")
            compare(button.enabled, true)
            button.clicked()
            var dialog = find(t.page, "playlistNaming")
            tryCompare(dialog, "visible", true)
            var field = find(t.page, "playlistName")
            verify(field.text.indexOf(Qt.formatDate(new Date(), "yyyy-MM-dd")) >= 0)
            compare(field.selectedText, field.text)
            field.text = "Evening"
            dialog.accept()
            compare(last(t.app), 'newPlaylist Evening,["a","b","d"]')
            compare(button.icon.name, "document-save-as")
            t.app.end("toPlaylist", "ok")
            compare(button.icon.name, "checkmark")
        }

        // The song's position must not pull the handle from under the hand.
        function test_seeking_asks_once_on_release() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a"], 1) })
            var seek = find(t.page, "seek")
            mousePress(seek, seek.width / 2, seek.height / 2)
            mouseMove(seek, seek.width * 0.75, seek.height / 2)
            t.app.status = playing("a", 6)
            verify(seek.value > 50, "pulled back to " + seek.value)
            compare(t.app.count("seek"), 0)
            mouseRelease(seek, seek.width * 0.75, seek.height / 2)
            compare(t.app.count("seek"), 1)
            // The status from before the answer does not throw it back.
            t.app.status = playing("a", 7)
            verify(seek.value > 50, "thrown back to " + seek.value)
            t.app.status = playing("a", 80)
            tryCompare(seek, "value", 80)
        }

        function test_a_row_jumps_and_its_button_removes() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a", "b", "c"], 1) })
            var slot = find(t.page, "coming").itemAtIndex(1)
            mouseClick(find(slot, "song"))
            compare(last(t.app), "jump 3")
            var calls = t.app.calls.length
            mouseClick(find(slot, "remove"))
            compare(last(t.app), "queueRemove 3")
            compare(t.app.calls.length, calls + 1, "removing also jumped")
        }

        // Space on the handle, then the arrow keys.
        function test_a_row_is_moved_by_keys() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a", "b", "c", "d"], 1) })
            var handle = find(find(t.page, "coming").itemAtIndex(0), "handle")
            if (!("reorderModeActive" in handle)) {
                skip("Kirigami before 6.33: the handle takes no keys")
            }
            handle.forceActiveFocus()
            keyClick(Qt.Key_Space)
            keyClick(Qt.Key_Down)
            compare(titles(t.page), "c b d")
            compare(last(t.app), "queueMove 2,4")
            keyClick(Qt.Key_Down)
            compare(titles(t.page), "c d b")
            compare(last(t.app), "queueMove 2,-1")
        }

        // While a row is dragged the queue's older answers do not move the rows back.
        function test_a_drag_is_not_disturbed_by_the_queue() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a", "b", "c", "d"], 1) })
            var list = find(t.page, "coming")
            var handle = find(list.itemAtIndex(0), "handle")
            var step = list.itemAtIndex(0).height
            mousePress(handle)
            for (var y = 0; y <= step * 1.5; y += 4) {
                mouseMove(handle, handle.width / 2, handle.height / 2 + y)
            }
            verify(t.page.dragging)
            verify(t.app.count("queueMove") > 0, "nothing moved")
            var moved = titles(t.page)
            t.app.queue = queueOf(["a", "b", "c", "d"], 1, null)
            compare(titles(t.page), moved)
            mouseRelease(handle)
            verify(!t.page.dragging)
            // Nor the one from before the answer, right after letting go.
            compare(titles(t.page), moved)
            // What the player says in the end counts.
            tryVerify(function () { return titles(t.page) === "b c d" })
        }

        // A new song takes its row away and leaves the list where it was scrolled to.
        function test_the_next_song_keeps_the_place_in_the_list() {
            var ids = []
            for (var i = 0; i < 60; i++) {
                ids.push("s" + i)
            }
            var t = open({ status: playing("s0", 5), queue: queueOf(ids, 1) })
            var list = find(t.page, "coming")
            list.positionViewAtIndex(40, ListView.Beginning)
            var before = list.contentY
            t.app.queue = queueOf(ids, 2)
            compare(list.count, 58)
            verify(Math.abs(list.contentY - before) < 200, before + " became " + list.contentY)
        }

        // Put on from an empty page: the cover comes in above the albums and is seen.
        function test_the_first_song_is_shown_from_the_top() {
            var t = open({ status: JSON.stringify({ song: null }) })
            t.app.queue = queueOf(["a", "b"], 1)
            t.app.status = playing("a", 1)
            waitForRendering(t.page)
            wait(50)
            var list = find(t.page, "coming")
            var cover = find(t.page, "cover")
            verify(cover.mapToItem(list, 0, 0).y >= 0, "cover at " + cover.mapToItem(list, 0, 0).y)
        }

        function test_the_arrow_keys_seek_by_seconds() {
            var t = open({ status: playing("a", 50), queue: queueOf(["a"], 1) })
            find(t.page, "seek").forceActiveFocus()
            keyClick(Qt.Key_Right)
            compare(last(t.app), "seek 55")
        }

        // Plasma's slider takes the wheel: scrolling past it must not move the song.
        function test_the_wheel_does_not_seek() {
            var t = open({ status: playing("a", 50), queue: queueOf(["a"], 1) })
            var seek = find(t.page, "seek")
            var list = find(t.page, "coming")
            // Low enough to scroll, the slider still on the page under the waveform's room.
            t.page.height = 620
            waitForRendering(t.page)
            var before = list.contentY
            mouseWheel(seek, seek.width / 2, seek.height / 2, 0, -120)
            compare(t.app.count("seek"), 0)
            tryVerify(function () { return list.contentY > before }, 1000, "the page did not scroll")
        }

        // While they glide out the page shows the queue's song, and can pause.
        function test_under_a_mode_s_voices_the_queue_is_shown() {
            var t = open({ status: playing("x", 5), queue: queueOf(["a", "b"], 1, 63) })
            compare(t.page.song.id, "a")
            compare(t.page.position, 63)
            t.page.toggle()
            compare(last(t.app), "pause ")
        }

        function test_with_nothing_on_it_leads_to_the_albums() {
            var t = open({ status: JSON.stringify({ song: null }) })
            var wanted = createTemporaryObject(spyMaker, root, { target: t.page, signalName: "albumsWanted" })
            mouseClick(find(t.page, "toAlbums"))
            compare(wanted.count, 1)
        }

        // Songs added while nothing is on: they wait to be played.
        function test_a_queue_not_begun_is_played() {
            var t = open({ status: JSON.stringify({ song: null }), queue: queueOf(["a", "b"], null) })
            verify(!find(t.page, "toAlbums").visible)
            mouseClick(find(t.page, "begin"))
            compare(last(t.app), "resume ")
        }

        function test_the_cover_comes_by_signal_and_only_its_own() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a"], 1) })
            var asked = t.app.calls.filter(function (c) { return c.kind === "cover" })
            compare(asked.length, 1)
            compare(asked[0].args[0], "al-a")
            var cover = find(t.page, "cover")
            t.app.coverReady("al-b", asked[0].args[1], "file:///b")
            compare(cover.url, "")
            t.app.coverReady("al-a", asked[0].args[1], "file:///a")
            compare(cover.url, "file:///a")
        }

        function sleeping(kind, left) {
            return JSON.stringify({ song: song("a"), next: null, position: 5, length: 100, paused: false,
                                    sleep: { kind: kind, left: left } })
        }

        function test_the_sleep_menu_sets_the_timer() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a", "b"], 1) })
            verify(!find(t.page, "sleepText").visible)
            mouseClick(find(t.page, "sleep"))
            find(t.page, "sleep45").triggered()
            compare(last(t.app), "sleep after,45")
            find(t.page, "sleepSong").triggered()
            compare(last(t.app), "sleep song,0")
            find(t.page, "sleepOff").triggered()
            compare(last(t.app), "sleep off,0")
        }

        function test_the_sleep_timer_shows_what_is_left() {
            var t = open({ status: sleeping("after", 754.2), queue: queueOf(["a", "b"], 1) })
            verify(find(t.page, "sleepText").visible)
            verify(find(t.page, "sleepText").text.indexOf("12:35") >= 0, find(t.page, "sleepText").text)
            t.app.status = sleeping("song", null)
            var text = find(t.page, "sleepText").text
            verify(text.indexOf("Songende") >= 0 || text.indexOf("song ends") >= 0, text)
            t.app.status = sleeping("off", null)
            verify(!find(t.page, "sleepText").visible)
        }

        function test_the_shuffle_button_asks_for_a_shuffle() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a", "b"], 1) })
            mouseClick(find(t.page, "shuffle"))
            compare(last(t.app), "shuffle ")
        }

        function test_the_repeat_button_goes_off_all_one_off() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a", "b"], 1) })
            var button = find(t.page, "repeat")
            verify(!button.checked)
            mouseClick(button)
            compare(last(t.app), "repeat all")

            var status = JSON.parse(playing("a", 5))
            status.repeat = "all"
            t.app.status = JSON.stringify(status)
            verify(button.checked)
            compare(button.icon.name, "media-playlist-repeat")
            mouseClick(button)
            compare(last(t.app), "repeat one")

            status.repeat = "one"
            t.app.status = JSON.stringify(status)
            verify(button.checked)
            compare(button.icon.name, "media-repeat-single")
            mouseClick(button)
            compare(last(t.app), "repeat off")
        }

        function paced(tempo) {
            return JSON.stringify({ song: song("a"), next: null, position: 50, length: 100, paused: false, tempo: tempo })
        }

        function test_without_the_setting_there_is_no_tempo_button() {
            var t = open({ status: paced(null), queue: queueOf(["a", "b"], 1) })
            verify(!find(t.page, "tempo").visible)
        }

        function test_the_tempo_button_shows_another_tempo_as_a_mark() {
            var t = open({ status: paced(100), queue: queueOf(["a", "b"], 1) })
            var button = find(t.page, "tempo")
            verify(button.visible)
            verify(!button.marked)
            t.app.status = paced(110)
            verify(button.marked)
            compare(button.text, "110 %")
        }

        function test_the_tempo_popup_steps_picks_and_resets() {
            // The mark comes while the button is there, as when the tempo is first changed.
            var t = open({ status: paced(100), queue: queueOf(["a", "b"], 1) })
            t.app.status = paced(110)
            waitForRendering(t.page)
            mouseClick(find(t.page, "tempo"))
            var popup = find(t.page, "tempoPopup")
            tryCompare(popup, "opened", true)
            compare(find(t.page, "tempoValue").text, "110 %")
            // Opening it leaves the mark as it is.
            verify(find(t.page, "tempo").checked)
            mouseClick(find(t.page, "tempoFaster"))
            compare(last(t.app), "setTempo 115")
            mouseClick(find(t.page, "tempoSlower"))
            compare(last(t.app), "setTempo 105")
            find(t.page, "tempoPresets").select(0)
            compare(last(t.app), "setTempo 50")
            mouseClick(find(t.page, "tempoNormal"))
            compare(last(t.app), "setTempo 100")
        }

        function test_the_tempo_ends_at_its_bounds() {
            var t = open({ status: paced(200), queue: queueOf(["a", "b"], 1) })
            mouseClick(find(t.page, "tempo"))
            tryCompare(find(t.page, "tempoPopup"), "opened", true)
            verify(!find(t.page, "tempoFaster").enabled)
            t.app.status = paced(50)
            verify(!find(t.page, "tempoSlower").enabled)
            verify(find(t.page, "tempoFaster").enabled)
        }

        // 110 % is no preset: the arrows go to the next one on their side.
        function test_the_arrows_find_the_next_preset_data() {
            return [{ tag: "right", key: Qt.Key_Right, want: 125 }, { tag: "left", key: Qt.Key_Left, want: 100 }]
        }
        function test_the_arrows_find_the_next_preset(row) {
            var t = open({ status: paced(110), queue: queueOf(["a", "b"], 1) })
            mouseClick(find(t.page, "tempo"))
            tryCompare(find(t.page, "tempoPopup"), "opened", true)
            find(t.page, "tempoPresets").forceActiveFocus()
            keyClick(row.key)
            compare(last(t.app), "setTempo " + row.want)
        }

        function test_the_tempo_popup_closes_with_its_button_data() {
            return [
                { tag: "tempo fixed", status: { song: { id: "a" }, tempo: null } },
                { tag: "nothing on", status: { song: null, tempo: 100 } }
            ]
        }
        function test_the_tempo_popup_closes_with_its_button(row) {
            var t = open({ status: paced(100), queue: queueOf(["a", "b"], 1) })
            mouseClick(find(t.page, "tempo"))
            var popup = find(t.page, "tempoPopup")
            tryCompare(popup, "opened", true)
            if (row.status.song === null) {
                t.app.queue = JSON.stringify({ playing: null, waits: null, entries: [] })
            }
            t.app.status = JSON.stringify(row.status)
            tryCompare(popup, "visible", false)
        }

        // 50 s of the song and 100 to come: 75 s at double speed.
        function test_the_end_of_the_queue_counts_the_tempo() {
            var t = open({ status: paced(200), queue: queueOf(["a", "b"], 1) })
            var before = Date.now()
            var text = t.page.comingText()
            var want = [0, 1].map(function (late) {
                return Qt.formatTime(new Date(before + 75000 + late * 1000), "hh:mm")
            })
            verify(text.indexOf(want[0]) >= 0 || text.indexOf(want[1]) >= 0, text + " " + want)
        }
    }
}
