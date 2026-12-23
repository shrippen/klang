import QtQuick
import QtTest
import QtQuick.Window

// The song's words in "Jetzt", against the fake app.
Item {
    id: root
    width: 460
    height: 1400

    readonly property bool german: Qt.locale().name.substring(0, 2) === "de"

    Component {
        id: kept
        Window {
            property bool uiTranslation: false
            property bool uiPronunciation: true
            visible: true
            width: 460
            height: 460
        }
    }

    TestCase {
        name: "Lyrics"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))

        readonly property int lineSeconds: 10
        readonly property int lineCount: 40

        function status(id, position) {
            var song = { id: id, title: "Title", artist: "Artist", album: "Album", duration: 400, cover: "al" }
            return JSON.stringify({ song: song, position: position, length: 400, paused: false })
        }

        // A line every ten seconds from the tenth on; without `timed` only the words.
        function words(id, timed) {
            var lines = []
            for (var i = 1; i <= lineCount; i++) {
                lines.push({ at: timed ? i * lineSeconds : null, text: i === 3 ? "" : "Line " + i })
            }
            return JSON.stringify({ id: id, lines: lines })
        }

        // The page with the words of song "a" asked for and, if given, there.
        function open(lyrics, position) {
            var app = createTemporaryObject(fakeMaker, root, { status: status("a", position || 0) })
            verify(app, fakeMaker.errorString())
            var page = createTemporaryObject(maker, root, { app: app, width: root.width, height: root.height })
            verify(page, maker.errorString())
            waitForRendering(page)
            mouseClick(find(page, "cover"))
            if (lyrics) {
                app.lyrics = lyrics
                app.end("lyrics", "ok")
                waitForRendering(page)
            }
            return { app: app, page: page, view: find(page, "lyrics"), list: lyrics ? find(page, "lines") : null }
        }

        function find(page, name) {
            var item = findChild(page, name)
            verify(item, name)
            return item
        }

        function asked(app) {
            return app.calls.filter(function (c) { return c.kind === "lyrics" }).map(function (c) { return c.args[0] }).join(" ")
        }

        // Where the line sung now is, from 0 (top) to 1 (bottom).
        function place(t) {
            return (row(t, t.view.current).y - t.list.contentY) / t.list.height
        }

        function row(t, index) { return t.list.contentItem.children[0].children[index] }

        function test_the_cover_and_the_words_change_places() {
            var t = open(words("a", true))
            compare(asked(t.app), "a")
            verify(!find(t.page, "cover").visible)
            // On to the display, then the cover.
            mouseClick(find(t.page, "read"))
            tryVerify(function () { return !findChild(t.page, "lyrics") })
            mouseClick(find(t.page, "read"))
            verify(find(t.page, "cover").visible)
            mouseClick(find(t.page, "read"))
            compare(asked(t.app), "a a")
        }

        function test_the_line_sung_is_the_last_begun() {
            var t = open(words("a", true), 5)
            compare(t.view.current, -1)
            t.app.status = status("a", 10)
            compare(t.view.current, 0)
            t.app.status = status("a", 39.9)
            compare(t.view.current, 2)
            compare(row(t, 2).text, "♪")
            t.app.status = status("a", 399)
            compare(t.view.current, 38)
        }

        function test_the_line_sung_is_kept_in_the_middle() {
            var t = open(words("a", true), 5)
            t.app.status = status("a", 200)
            tryVerify(function () { return Math.abs(place(t) - 0.5) < 0.1 })
            // Gone back to the song's begin.
            t.app.status = status("a", 0)
            tryCompare(t.list, "contentY", 0)
        }

        // Read ahead: the words stay there for a while, then follow again.
        function test_words_moved_by_hand_stay_for_a_while() {
            var t = open(words("a", true), 15)
            var before = 0
            var back = 0
            t.list.contentYChanged.connect(function () {
                back = Math.max(back, before - t.list.contentY)
                before = t.list.contentY
            })
            // Notch by notch, as a wheel turns.
            for (var i = 0; i < 5; i++) {
                mouseWheel(t.list, 50, 50, 0, -120)
                wait(60)
            }
            wait(600)
            var there = t.list.contentY
            verify(there > 250, "moved only to " + there)
            verify(back < 1, "thrown back by " + back)
            t.app.status = status("a", 350)
            wait(700)
            compare(t.list.contentY, there)
            tryVerify(function () { return Math.abs(place(t) - 0.5) < 0.1 }, 6000)
        }

        function test_a_tap_on_a_line_goes_there() {
            var t = open(words("a", true), 5)
            mouseClick(row(t, 3))
            var call = t.app.calls[t.app.calls.length - 1]
            compare(call.kind + " " + call.args.join(","), "seek 40")
        }

        function test_words_without_times_are_only_read() {
            var t = open(words("a", false), 200)
            compare(t.view.current, -1)
            compare(t.list.contentY, 0)
            verify(!row(t, 3).enabled)
            t.list.forceActiveFocus()
            keyClick(Qt.Key_Down)
            tryVerify(function () { return t.list.contentY > 0 })
        }

        // Line "i" from i * 10 s on: two words of two seconds each, a transcription and two
        // translations; `timed` false: only lines.
        function sung(id, timed) {
            var lines = []
            for (var i = 1; i <= lineCount; i++) {
                var at = i * lineSeconds
                lines.push({
                    at: at, text: "Lanterns <&> " + i,
                    words: timed ? [{ text: "Lanterns ", at: at, end: at + 2 }, { text: "<&> " + i, at: at + 2, end: null }] : [],
                    also: { pronunciation: "lan-terns " + i,
                            translations: [{ lang: "fra", text: "Lanternes " + i },
                                           { lang: root.german ? "deu" : "eng", text: "Lamps " + i }] }
                })
            }
            return JSON.stringify({ id: id, lines: lines })
        }

        function part(t, index, name) { return findChild(row(t, index), name) }

        function test_the_words_light_up_as_they_are_sung() {
            var t = open(sung("a", true), 21)
            tryCompare(row(t, 1), "lit", [0.5, 0])
            t.app.status = status("a", 22)
            tryCompare(row(t, 1), "lit", [1, 0])
            // The last word, without an end of its own, is sung until the next line.
            t.app.status = status("a", 26)
            tryCompare(row(t, 1), "lit", [1, 0.5])
            // Only the line sung now is lit.
            t.app.status = status("a", 30)
            tryCompare(row(t, 1), "lit", [0, 0])
            tryCompare(row(t, 2), "lit", [0, 0])
        }

        // Lit or not, with words or without: the line stands where it stood.
        function test_the_words_do_not_move_the_line() {
            var t = open(sung("a", false), 0)
            var label = part(t, 1, "sung")
            var plain = [label.implicitWidth, label.height, row(t, 1).height]
            t.app.lyrics = sung("a", true)
            waitForRendering(t.page)
            label = part(t, 1, "sung")
            verify(label.text.indexOf("&lt;&amp;&gt;") >= 0, label.text)
            var unlit = label.text
            compare(label.height, plain[1])
            fuzzyCompare(label.implicitWidth, plain[0], 1)
            t.app.status = status("a", 21)
            tryCompare(row(t, 1), "lit", [0.5, 0])
            verify(label.text !== unlit)
            compare(row(t, 1).height, plain[2])
        }

        SignalSpy { id: repaints; signalName: "textChanged" }

        // At a pause the status goes on coming with the same second.
        function test_nothing_changes_at_a_pause() {
            var t = open(sung("a", true), 21)
            tryCompare(row(t, 1), "lit", [0.5, 0])
            wait(400)
            repaints.target = part(t, 1, "sung")
            repaints.clear()
            t.app.status = status("a", 21)
            wait(300)
            compare(repaints.count, 0)
            repaints.target = null
        }

        function test_transcription_and_translation_stand_below() {
            var t = open(sung("a", true), 5)
            var said = part(t, 1, "pronunciation")
            var meant = part(t, 1, "translation")
            compare(said.text, "lan-terns 2")
            compare(meant.text, "Lamps 2")
            verify(part(t, 1, "sung").y < said.y && said.y < meant.y)
            compare(row(t, 1).Accessible.name, "Lanterns <&> 2, lan-terns 2, Lamps 2")
            var tall = row(t, 1).height

            mouseClick(find(t.view, "showTranslation"))
            tryCompare(meant, "visible", false)
            tryVerify(function () { return row(t, 1).height < tall })
            verify(said.visible)
            compare(row(t, 1).Accessible.name, "Lanterns <&> 2, lan-terns 2")
            mouseClick(find(t.view, "showPronunciation"))
            tryCompare(said, "visible", false)
            mouseClick(find(t.view, "showTranslation"))
            tryCompare(meant, "visible", true)
        }

        function test_a_song_without_them_shows_no_chips() {
            var t = open(words("a", true), 5)
            verify(!find(t.view, "showTranslation").visible)
            verify(!find(t.view, "showPronunciation").visible)
        }

        // The window keeps the choice for the next time, as its other choices of look.
        function test_the_window_keeps_the_choice() {
            var window = createTemporaryObject(kept, root)
            var app = createTemporaryObject(fakeMaker, root, { status: status("a", 5) })
            var reader = Qt.createComponent(Qt.resolvedUrl("../LyricsView.qml"))
            var view = createTemporaryObject(reader, window.contentItem, { app: app, songId: "a", width: 460, height: 460 })
            verify(view, reader.errorString())
            app.lyrics = sung("a", true)
            app.end("lyrics", "ok")
            waitForRendering(view)
            verify(!find(view, "showTranslation").checked)
            verify(find(view, "showPronunciation").checked)
            mouseClick(find(view, "showTranslation"))
            compare(window.uiTranslation, true)
            verify(find(view, "showTranslation").checked)
        }

        function test_a_tap_on_a_translation_goes_there_too() {
            var t = open(sung("a", true), 5)
            mouseClick(part(t, 2, "translation"))
            var call = t.app.calls[t.app.calls.length - 1]
            compare(call.kind + " " + call.args.join(","), "seek 30")
        }

        // The next song's words are asked for; until they come the old ones are gone.
        function test_the_next_song_brings_its_own_words() {
            var t = open(words("a", true), 100)
            t.app.status = status("b", 0)
            compare(asked(t.app), "a b")
            compare(t.view.lines.length, 0)
            t.app.lyrics = words("b", true)
            t.app.end("lyrics", "ok")
            compare(t.view.lines.length, lineCount)
            // The status comes ten times a second: no new ask for the same song.
            t.app.status = status("b", 1)
            compare(asked(t.app), "a b")
        }

        function test_a_song_without_words_says_so() {
            var t = open(null)
            t.app.lyrics = JSON.stringify({ id: "a", lines: [] })
            t.app.end("lyrics", "empty")
            var texts = []
            var walk = function (item) {
                if (item.visible && typeof item.title === "string") {
                    texts.push(item.title)
                }
                for (var i = 0; i < item.children.length; i++) {
                    walk(item.children[i])
                }
            }
            walk(t.view)
            verify(texts.indexOf("No lyrics") >= 0 || texts.indexOf("Kein Songtext") >= 0, texts.join(","))
        }
    }
}
