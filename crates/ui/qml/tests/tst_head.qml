import QtQuick
import QtTest
import Kante

// The head beside the song's name: its buttons, one row or two, and nothing that jumps.
Item {
    id: root
    width: 460
    height: 900

    QtObject {
        id: fakeWindow
        property var modes: [{ id: "jetzt", de: "Jetzt", en: "Now" }]
        function openMode(id) {}
    }

    TestCase {
        name: "Head"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))

        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../PlayerPage.qml"))
        property Component keysMaker: Qt.createComponent(Qt.resolvedUrl("../HeadKeys.qml"))
        readonly property var names: ["heart", "read", "booklet", "magic", "sleep", "headphones", "tempo"]

        function playing(tempo) {
            var song = { id: "a", title: "A rather long title that wants all the room there is", artist: "Ada",
                         duration: 100, cover: null, starred: false }
            return JSON.stringify({ song: song, position: 10, length: 100, paused: false, tempo: tempo })
        }
        function open(tempo, wide, width, height) {
            var entries = []
            for (var i = 1; i <= 8; i++) {
                entries.push({ key: i, broken: false, next: false, guest: null,
                               song: { id: "q" + i, title: "Song " + i, artist: "Ada", duration: 100, cover: null } })
            }
            var app = createTemporaryObject(fakeMaker, root, { status: playing(tempo),
                                                               queue: JSON.stringify({ playing: 1, waits: null, entries: entries }) })
            verify(app, fakeMaker.errorString())
            var page = createTemporaryObject(maker, root, { app: app, wide: wide === true,
                                                            width: width || root.width, height: height || root.height })
            verify(page, maker.errorString())
            waitForRendering(page)
            return { app: app, page: page }
        }
        // {name: its place in the page} of the buttons shown.
        function places(page) {
            var out = {}
            names.forEach(function (name) {
                var button = findChild(page, name)
                if (button && button.visible) {
                    var at = button.mapToItem(page, 0, 0)
                    out[name] = { x: at.x, y: at.y, width: button.width, height: button.height }
                }
            })
            return out
        }
        function rows(found) {
            var ys = []
            Object.keys(found).forEach(function (name) {
                var y = Math.round(found[name].y + found[name].height / 2)
                if (ys.indexOf(y) < 0) {
                    ys.push(y)
                }
            })
            return ys.length
        }

        // A station that names no song has no heart: the fewest a page shows.
        function test_a_station_without_a_song_has_two_by_two() {
            var t = open(null)
            var onAir = { id: "r1", name: "Welle Eins", cover: null, homePage: null, state: "playing",
                          title: "", song: null, why: "" }
            t.app.status = JSON.stringify({ song: null, position: 65, length: null, paused: false, onAir: onAir })
            waitForRendering(t.page)
            var found = places(t.page)
            compare(Object.keys(found), ["read", "magic", "sleep", "headphones"])
            compare(rows(found), 2)
        }

        function test_more_stand_in_two_rows_data() {
            return [{ tag: "a song", tempo: null, wide: false, shown: 5 },
                    { tag: "with tempo", tempo: 100, wide: false, shown: 6 },
                    { tag: "wide", tempo: null, wide: true, shown: 6 },
                    { tag: "wide with tempo", tempo: 100, wide: true, shown: 7 }]
        }
        function test_more_stand_in_two_rows(data) {
            var t = open(data.tempo, data.wide)
            var found = places(t.page)
            compare(Object.keys(found).length, data.shown)
            compare(rows(found), 2)
            // What is used most stands first, above.
            verify(found.heart.y <= found.sleep.y && found.heart.x < found.read.x, JSON.stringify(found))
            verify(found.read.y < found.sleep.y, JSON.stringify(found))
            // The name keeps the room up to the buttons.
            var line = findChild(t.page, "nowLine")
            var left = Math.min.apply(null, Object.keys(found).map(function (name) { return found[name].x }))
            verify(line.width >= left - line.mapToItem(t.page, 0, 0).x - 20, line.width + " " + left)
        }

        // {wide, on, song, air, status} of HeadKeys in each state of the page.
        function state(of) {
            var song = { id: "a", title: "T", artist: "A", duration: 100, cover: null, starred: false }
            var station = { id: "r1", name: "Welle", song: null }
            var named = { id: "r1", name: "Welle", song: song }
            return { "narrow": { wide: false, on: true, song: song, air: null, status: {} },
                     "wide": { wide: true, on: true, song: song, air: null, status: {} },
                     "wide tempo": { wide: true, on: true, song: song, air: null, status: { tempo: 100 } },
                     "station": { wide: false, on: true, song: null, air: station, status: {} },
                     "station with song": { wide: true, on: true, song: null, air: named, status: { onAir: named, path: { changes: [], origin: "radio", file: { samples: "lossy" } } } },
                     "next station": { wide: true, on: true, song: null, air: station, status: { onAir: station, path: null } },
                     "station wide": { wide: true, on: true, song: null, air: station, status: {} },
                     "off": { wide: false, on: false, song: song, air: null, status: {} } }[of]
        }
        function keys(of) {
            var app = createTemporaryObject(fakeMaker, root)
            var made = createTemporaryObject(keysMaker, root, Object.assign({ app: app }, state(of)))
            verify(made, keysMaker.errorString())
            waitForRendering(made)
            return made
        }
        function stood(item) {
            var out = [[item.implicitWidth, item.implicitHeight]]
            for (var i = 0; i < item.children.length; i++) {
                var button = item.children[i]
                if (button.visible) {
                    out.push([i, Math.round(button.x), Math.round(button.y), button.width, button.height])
                }
            }
            return JSON.stringify(out)
        }

        // Each visible button has a place of its own.
        function apart(item, at) {
            var seen = []
            for (var i = 0; i < item.children.length; i++) {
                var b = item.children[i]
                if (!b.visible) {
                    continue
                }
                var said = at + ": " + b.objectName + " " + stood(item)
                verify(b.x >= 0 && b.x + b.width <= item.implicitWidth, said)
                verify(b.y >= 0 && b.y + b.height <= item.implicitHeight, said)
                seen.forEach(function (o) {
                    verify(b.x >= o.x + o.width || o.x >= b.x + b.width
                           || b.y >= o.y + o.height || o.y >= b.y + b.height, said + " over " + o.objectName)
                })
                seen.push(b)
            }
        }
        function change(item, name) {
            var to = state(name)
            for (var key in to) {
                item[key] = to[key]
            }
            wait(50)
        }
        function asAnew(item, name) {
            var fresh = keys(name)
            wait(50)
            compare(stood(item), stood(fresh), name)
            fresh.destroy()
        }

        // Changed while it runs, each state looks as if loaded in it.
        function test_a_change_arranges_as_anew() {
            failOnWarning(/.?/)
            var order = ["narrow", "wide", "wide tempo", "station", "station with song", "station wide",
                         "off", "station with song", "narrow", "station", "wide tempo", "off", "wide"]
            var changed = keys(order[0])
            order.forEach(function (name) {
                change(changed, name)
                apart(changed, name)
                asAnew(changed, name)
            })
        }

        // Another station has no way yet: the badge stays a while, in its own place.
        function test_a_held_badge_keeps_a_place() {
            failOnWarning(/.?/)
            var changed = keys("station with song")
            var badge = findChild(changed, "pathBadge")
            verify(badge.visible)
            change(changed, "next station")
            verify(badge.visible)
            apart(changed, "held")
            tryVerify(function () { return !badge.visible }, 5000)
            wait(50)
            apart(changed, "let go")
            asAnew(changed, "next station")
        }

        // Another tab covers the page: nothing of it may move, not even in the first frame back.
        function test_a_covered_page_keeps_its_place_data() {
            return [{ tag: "5 px", down: 5 }, { tag: "20 px", down: 20 }]
        }
        function test_a_covered_page_keeps_its_place(data) {
            var t = open(100, false, 460, 300)
            var list = findChild(t.page, "coming")
            var keys = findChild(t.page, "heart").parent
            list.contentY = list.originY + data.down
            wait(50)
            function stands() {
                return [keys.width, keys.height, list.headerItem.height, list.contentY - list.originY].join(" ")
            }
            var before = stands()
            compare(list.contentY - list.originY, data.down)

            t.page.visible = false
            wait(50)
            compare(stands(), before, "covered")
            t.page.visible = true
            compare(stands(), before, "first frame")
            wait(50)
            compare(stands(), before, "shown again")
        }

        function test_a_long_name_runs_until_it_is_scrolled_away() {
            var t = open(null, false, 460, 300)
            var title = findChild(t.page, "nowTitle")
            tryVerify(function () { return title.running })
            var list = findChild(t.page, "coming")
            list.contentY = list.originY + list.contentHeight - list.height
            var bottom = findChild(t.page, "nowLine").mapToItem(list, 0, 0).y + 60
            verify(bottom < 0, "the page is too short to scroll the name away: " + bottom)
            tryVerify(function () { return !title.running })
        }

        // Over several turns: the line that waits for its turn stands at its start.
        function test_one_name_runs_at_a_time_in_the_page() {
            var song = { id: "a", title: "Lieder eines fahrenden Gesellen für Kammerorchester",
                         artist: "Symphonieorchester des Norddeutschen Rundfunks",
                         album: "Die vollständigen Aufnahmen aus dem Funkhaus", cover: null, duration: 214 }
            var app = createTemporaryObject(fakeMaker, root, { settings: "{}",
                queue: JSON.stringify({ playing: 1, waits: null,
                                        entries: [{ key: 1, broken: false, next: false, guest: null, song: song }] }),
                status: JSON.stringify({ song: song, position: 61, length: 214, paused: false }) })
            var page = createTemporaryObject(pageMaker, root, { app: app, window: fakeWindow,
                                                                width: root.width, height: root.height })
            verify(page, pageMaker.errorString())
            var title = findChild(page, "nowTitle"), about = findChild(page, "nowAbout")
            tryVerify(function () { return title.cut && about.cut })
            // Started anew while it runs, as with another width or song.
            tryVerify(function () { return title.running })
            wait(500)
            title.pauseMs = about.pauseMs = 300
            title.pace = about.pace = 4
            title.rewind()
            about.rewind()
            for (var i = 0; i < 320; i++) {
                wait(25)
                verify(title.allowed || title.offset === 0, "title runs out of turn")
                verify(about.allowed || about.offset === 0, "artist runs out of turn")
            }
        }

        // Also on speakers: the panel behind it is the way back to headphones.
        function test_the_headphones_button_always_stands_there() {
            var t = open(null, false, 360)
            var button = findChild(t.page, "headphones")
            verify(button && button.visible, "no headphones button")
            var at = button.mapToItem(t.page, 0, 0)
            verify(at.x >= 0 && at.x + button.width <= t.page.width, at.x + " + " + button.width)
        }

        // The camera goes off 10 s after a pause and on again: the page must not jump.
        function test_the_camera_changes_no_height_data() {
            return [{ tag: "a song at 360", wide: false, width: 360, station: false },
                    { tag: "a song, wide", wide: true, width: 460, station: false },
                    { tag: "a station at 360", wide: false, width: 360, station: true },
                    { tag: "a station, wide", wide: true, width: 460, station: true }]
        }
        function test_the_camera_changes_no_height(data) {
            var t = open(100, data.wide, data.width)
            // On speakers the button shows nothing of the camera.
            t.app.settings = JSON.stringify({ dsp: { hearing: "headphones" } })
            var told = JSON.parse(playing(100))
            if (data.station) {
                // Its song is in the library and its way is known: the most a station shows.
                told = { song: null, position: 65, length: null, paused: false, path: { changes: [] },
                         onAir: { id: "r1", name: "Welle Eins", cover: null, homePage: null, state: "playing",
                                  title: "Ada - A title", song: told.song, why: "" } }
            }
            var line = findChild(t.page, "nowLine")
            function measured(state) {
                told.head = { state: state, yaw: 0 }
                t.app.status = JSON.stringify(told)
                waitForRendering(t.page)
                wait(50)
                return [line.parent.height, JSON.stringify(places(t.page))]
            }
            var off = measured("rests")
            compare(findChild(t.page, "headSign").visible, false)
            ;["opens", "seen"].forEach(function (state) {
                var on = measured(state)
                verify(findChild(t.page, "headSign").visible, state)
                compare(on[0], off[0], "height with the camera " + state)
                compare(on[1], off[1], "the other buttons stay")
            })
            compare(measured("rests")[0], off[0])
        }

        function test_nothing_moves_with_the_tempo_data() {
            return [{ tag: "narrow", wide: false }, { tag: "wide", wide: true }]
        }
        function test_nothing_moves_with_the_tempo(data) {
            var t = open(100, data.wide)
            var line = findChild(t.page, "nowLine")
            var before = JSON.stringify([places(t.page), line.width, line.parent.height])
            ;[110, 200, 50, 100].forEach(function (tempo) {
                t.app.status = playing(tempo)
                waitForRendering(t.page)
                wait(30)
                compare(JSON.stringify([places(t.page), line.width, line.parent.height]), before, tempo + " %")
            })
        }
    }
}
