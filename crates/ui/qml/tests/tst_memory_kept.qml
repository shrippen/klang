import QtQuick
import QtQuick.Window
import QtTest
import QtCore
import "data.js" as Data

// What the person made and the window keeps, read by the page that wrote it, out of
// `fixtures/0.1/window.conf` in the form version 0.1 writes. **A red test means a page no
// longer reads what people have.** Read that form too; a new form gets its own file (see
// `src/memory/tests.rs`, which holds the names). Milkdrop's favourites are not held yet.
Item {
    id: root
    width: 900
    height: 700

    // The window keeps the filters, as Main.qml does.
    Component {
        id: keeping
        Window {
            property alias uiAlbumFilters: ui.albumFilters
            property alias file: ui.location
            width: 460
            height: 760
            visible: true
            Settings {
                id: ui
                category: "ui"
                property string albumFilters: ""
            }
        }
    }

    ModeCase {
        name: "MemoryKept"
        host: root

        property int files: 0
        property Component albumsMaker: Qt.createComponent(Qt.resolvedUrl("../AlbumsTab.qml"))

        // The text of `url`, once it is there; with `text`, written there first.
        function file(url, text) {
            var request = new XMLHttpRequest()
            var done = false
            request.onreadystatechange = function () { done = request.readyState === XMLHttpRequest.DONE }
            request.open(text === undefined ? "GET" : "PUT", url)
            request.send(text)
            tryVerify(function () { return done })
            return request.responseText
        }

        // A copy of the file, as Qt may write into the one it reads. `change` edits its text.
        function copy(change) {
            var text = file(Qt.resolvedUrl("../../fixtures/0.1/window.conf"))
            files++
            var to = StandardPaths.writableLocation(StandardPaths.CacheLocation) + "/kept-" + Date.now() + "-" + files + ".conf"
            file(to, change ? change(text) : text)
            return to
        }

        function start(mode) {
            var m = open(mode, { memoryFile: copy() })
            m.app.catalog = Data.songs("so-", 12)
            m.app.end("catalog", "ok", "")
            return m
        }

        function test_sternbild_shows_the_constellations() {
            var m = start("Sternbild")
            compare(m.page.kept.length, 1)
            compare(m.page.kept[0].name.de, "Der Schlafende Zug")
            compare(m.page.kept[0].p.length, 3)

            tryVerify(function () { return m.page.stars.length === 12 })
            m.page.reload(m.page.kept[0])
            compare(m.page.chain.map(function (s) { return s.id }), ["so-1", "so-4", "so-7"])
        }

        function test_bonsai_does_not_grow_what_was_cut() {
            var m = start("Bonsai")
            tryVerify(function () { return m.page.started })
            compare(m.page.cutIds, ["so-1"])
            verify(!m.page.nodes.some(function (n) { return n.song.id === "so-1" }))
        }

        function test_webstuhl_shows_the_pattern() {
            var m = start("Webstuhl")
            var cells = m.page.pattern.map(function (row) {
                return row.map(function (on) { return on ? "1" : "0" }).join("")
            })
            compare(cells, ["101000011100", "000011100001", "011100001110",
                            "100001110000", "001110000111", "110000111001"])
        }

        // The ashes hold for their day: the copy says today.
        function test_feuer_remembers_what_burned() {
            var d = new Date()
            var pad = function (n) { return (n < 10 ? "0" : "") + n }
            var today = d.getFullYear() + "-" + pad(d.getMonth() + 1) + "-" + pad(d.getDate())
            var file = copy(function (text) { return text.replace(/(\[feuer\]\nday=).*/, "$1" + today) })
            var m = open("Feuer", { memoryFile: file })
            compare(m.page.stateOf("al-1"), "ash")
            compare(m.page.stateOf("al-2"), "ash")
            compare(m.page.stateOf("al-3"), "wood")
        }

        // A cut-off list: the ashes are lost, the wood is not.
        function test_feuer_loads_its_wood_with_damaged_ashes() {
            var today = Qt.formatDate(new Date(), "yyyy-MM-dd")
            var file = copy(function (text) {
                return text.replace(/(\[feuer\]\nday=).*/, "$1" + today).replace(/(\[feuer\]\n(?:.*\n)*?ids=).*/, '$1"[\\"al-1"')
            })
            var m = open("Feuer", { memoryFile: file })
            compare(m.page.stateOf("al-1"), "wood")
            compare(m.app.count("shelf"), 1)
        }

        function test_the_albums_show_the_kept_filter() {
            var app = createTemporaryObject(fakeMaker, root)
            var window = createTemporaryObject(keeping, root, { file: copy() })
            var tab = createTemporaryObject(albumsMaker, window.contentItem, { app: app, width: 460, height: 760 })
            verify(tab, albumsMaker.errorString())
            var kept = findChild(tab, "keptFilters")
            tryCompare(kept.filters, "length", 1)
            compare(kept.filters[0].name, "Abends")
            compare(kept.filters[0].picks, [{ kind: "genre", value: "Ambient" }, { kind: "starred", value: true }])
            compare(kept.filters[0].order, [{ key: "year", desc: true }, { key: "name", desc: false }])
            verify(findChild(tab, "kept:Abends"), "its chip")
        }
    }
}
