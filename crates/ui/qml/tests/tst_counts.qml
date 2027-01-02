import QtQuick
import QtTest
import "../lang.js" as Lang
import "../begun.js" as Begun
import "../rules.js" as Rules
import "../lookback.js" as Back

// One of a thing is said in the singular: "1 day ago", never "1 days ago".
Item {
    id: root
    width: 900
    height: 700

    function album(id, lastDays, plays) {
        return { id: id, name: "Name " + id, artist: "X", plays: plays, lastDays: lastDays,
                 songs: [{ id: id + "s", title: id, artist: "X" }] }
    }

    ModeCase {
        name: "Counts"
        host: root

        property Component listMaker: Qt.createComponent(Qt.resolvedUrl("../PlaylistList.qml"))
        property Component toastMaker: Qt.createComponent(Qt.resolvedUrl("../UndoToast.qml"))
        property Component readMaker: Qt.createComponent(Qt.resolvedUrl("../AlbumReadLine.qml"))

        function garden(albums, width) {
            var m = open("Garten", {}, { width: width || 800 })
            m.app.shelf = JSON.stringify(albums)
            m.app.end("shelf", "ok", "")
            waitForRendering(m.page)
            return m
        }

        // The visible text items of the page.
        function texts(item) {
            var out = typeof item.text === "string" && item.visible ? [item.text] : []
            for (var i = 0; i < item.children.length; i++) {
                out = out.concat(texts(item.children[i]))
            }
            return out
        }

        function has(page, german, english) {
            var wanted = Lang.t(german, english)
            var all = texts(page)
            verify(all.some(function (s) { return s.indexOf(wanted) >= 0 }), wanted + " not in " + all.join(" | "))
        }

        function test_garden_one_day() {
            var m = garden([root.album("a", 1, 1)])
            has(m.page, "blüht · vor 1 Tag", "in bloom · 1 day ago")
            verify(!texts(m.page).some(function (s) { return /1 Tagen|1 days/.test(s) }))
        }

        function test_garden_one_album_blooms_and_one_is_dry() {
            var m = garden([root.album("a", 1, 3), root.album("b", 900, 3)])
            has(m.page, "1 Album blüht, 1 braucht Wasser.", "1 album in bloom, 1 needs water.")
        }

        function test_garden_note_is_whole_data() {
            return [{ tag: "narrow", width: 360 }, { tag: "wide", width: 1440 }]
        }

        // Nothing of the note is cut off, also after years, and it stays below the plant.
        function test_garden_note_is_whole(data) {
            var m = garden([root.album("a", 520, 3), root.album("b", 1500, 3)], data.width)
            var notes = []
            var find = function (item) {
                if (item.objectName === "note") {
                    notes.push(item)
                }
                for (var i = 0; i < item.children.length; i++) {
                    find(item.children[i])
                }
            }
            find(m.page)
            compare(notes.length, 2)
            for (var i = 0; i < notes.length; i++) {
                var card = notes[i].parent.parent
                tryVerify(function () { return !notes[i].truncated })
                verify(notes[i].paintedWidth <= notes[i].width, notes[i].text)
                var art = findChild(card, "art")
                verify(notes[i].mapToItem(card, 0, 0).y >= art.y + art.height, notes[i].text + " covers the plant")
            }
        }

        function test_block_one_month() {
            var m = open("Block")
            compare(m.page.agoText(root.album("a", 60, 1)),
                    Lang.t("zuletzt vor 1 Monat", "last heard 1 month ago"))
        }

        function test_one_song_laid_aside() {
            compare(Begun.title({ kind: "songs", count: 1 }), Lang.t("1 Song", "1 song"))
        }

        function test_one_song_in_the_toast() {
            var toast = createTemporaryObject(toastMaker, root, { app: createTemporaryObject(fakeMaker, root), undo: null })
            verify(toast, toastMaker.errorString())
            compare(toast.name({ kind: "songs", count: 1 }), Lang.t("1 Song", "1 song"))
        }

        function test_one_song_in_a_playlist() {
            var list = createTemporaryObject(listMaker, root, { app: createTemporaryObject(fakeMaker, root) })
            verify(list, listMaker.errorString())
            compare(list.factsOf({ count: 1, duration: 0 }), Lang.t("1 Song", "1 song"))
        }

        function test_one_album_read() {
            var line = createTemporaryObject(readMaker, root, { read: 1 })
            compare(findChild(line, "readCount").text, Lang.t("1 Album gelesen", "1 album read"))
        }

        function test_rules_with_one() {
            var said = function (rule) { return Rules.sentence({ match: "all", conditions: [rule], sort: "random" }) }
            var holds = function (rule, german, english) {
                var wanted = Lang.t(german, english)
                verify(said(rule).indexOf(wanted) >= 0, said(rule))
            }
            holds({ field: "added", op: "inTheLast", value: 1 }, "im letzten Tag hinzugefügt", "added in the last day")
            holds({ field: "lastPlayed", op: "inTheLast", value: 1 }, "im letzten Tag gehört", "heard in the last day")
            holds({ field: "stars", op: "atLeast", value: 1 }, "mindestens 1 Stern.", "at least 1 star.")
        }

        function test_one_play_by_the_album_board() {
            var m = open("Block")
            m.app.albums = JSON.stringify([root.album("a", 3, 1)])
            m.app.end("albums", "ok", "")
            var board = createTemporaryObject(Qt.createComponent(Qt.resolvedUrl("../modes/BlockBoard.qml")), root,
                                              { host: { shown: { songs: [{ id: "s", duration: 60 }] }, rung: null,
                                                        song: null, t: Lang.t, status: {},
                                                        yearText: function () { return "" },
                                                        statusText: function () { return "" },
                                                        agoText: function () { return "" } }, width: 300, height: 400 })
            verify(board)
            verify(board.takes.indexOf(Lang.t("1 Lied ·", "1 song ·")) === 0, board.takes)
        }
    }
}
