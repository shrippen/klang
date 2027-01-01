import QtQuick
import QtQuick.Controls as QQC2
import QtTest
import org.kde.kirigami as Kirigami
import Kante
import "../lang.js" as Lang
import "probe.js" as Probe

// No control of the everyday player's pages reaches past its card, in either language and at
// any width the window can have, in Kante, the app's own style. Strips that scroll sideways may.
Item {
    id: root
    width: 1200
    height: 900

    QtObject {
        id: fakeWindow
        property var modes: [{ id: "jetzt", de: "Jetzt", en: "Now" }, { id: "wetter", de: "Wetter", en: "Weather" }]
        function openMode(id) {}
        function openSettings() {}
        function closeSettings() {}
    }

    TestCase {
        name: "Overflow"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component playerMaker: Qt.createComponent(Qt.resolvedUrl("../PlayerPage.qml"))
        property Component settingsMaker: Qt.createComponent(Qt.resolvedUrl("../SettingsPage.qml"))

        // As `Main.qml`'s minimumWidth.
        readonly property real narrowest: Kirigami.Units.gridUnit * 24

        readonly property string longName: "Die Vermessung der nächtlichen Küstenlandschaft"

        function song(id) {
            return { id: id, title: longName, artist: longName, album: longName, albumId: "al", duration: 4000,
                     cover: null, track: 12, plays: 12, seconds: 900, at: Date.now() / 1000 - 60 }
        }
        function album(id) {
            return { id: id, name: longName, artist: longName, artistId: "ar", year: 2016, cover: null,
                     songs: [song("a"), song("b")], reason: "often", lastDays: 400, plays: 12, seconds: 900 }
        }
        function albums() { return ["a", "b", "c", "d", "e", "f"].map(album) }

        // Answers the load of `kind` with `data`.
        function give(app, kind, property, data) {
            app[property] = JSON.stringify(data)
            app.end(kind, "ok")
        }

        // One function per page: brings the player there and fills it.
        readonly property var pages: ({
            now: function (app, page) {},
            start: function (app, page) {
                page.tab = 1
                give(app, "lately", "lately", { heard: albums(), added: albums() })
                give(app, "later", "later", albums())
                give(app, "unheard", "unheard", albums())
                give(app, "picks", "picks", albums().slice(0, 3))
                give(app, "playlists", "playlists", [{ id: "p", name: longName, comment: longName, count: 500, duration: 90000, cover: null }])
                app.begun = JSON.stringify([{ id: "x", kind: "album", named: { album: longName }, position: 100, at: 0, song: song("a") }])
            },
            search: function (app, page) {
                page.searchFor("neon")
                tryVerify(function () { return app.count("find") === 1 })
                give(app, "find", "found", { songs: [song("a")], albums: albums(), artists: [{ id: "ar", name: longName, count: 12 }] })
            },
            albums: function (app, page) {
                page.tab = 2
                give(app, "albums", "albums", albums())
            },
            album: function (app, page) {
                page.searching().openAlbum("al")
                give(app, "album", "shelf", [album("al")])
                give(app, "albumNotes", "albumNotes", { id: "al", notes: new Array(20).join(longName + " ") })
            },
            artist: function (app, page) {
                page.searching().openArtist("ar")
                give(app, "artist", "artist", { id: "ar", name: longName, albums: albums(), bio: longName, cover: "c",
                                                similar: [{ id: "ar2", name: longName }], top: [song("a")] })
            },
            playlist: function (app, page) {
                page.searching().openPlaylist("p")
                give(app, "playlist", "playlist", { id: "p", name: longName, comment: longName, owner: "me", duration: 900,
                                                    readonly: false, cover: null, songs: [song("a"), song("b")] })
            },
            stations: function (app, page) {
                app.stations = JSON.stringify([{ id: "mood:calm", kind: "mood" }, { id: "dusty", kind: "mix" }])
                app.radios = JSON.stringify([{ id: "r", name: longName }])
                page.tab = 3
            },
            lookback: function (app, page) {
                page.openLookBack()
                var now = Date.now() / 1000
                give(app, "heard", "heard", { first: now - 100000, before: 3600, songCount: 1200, songs: [song("a")],
                                              artists: [{ id: "ar", name: longName, plays: 11, seconds: 2400 }],
                                              albums: albums().slice(0, 2), hours: [{ at: now - 3600, seconds: 5400 }] })
            },
            diary: function (app, page) {
                page.searching().openDiary()
                var day = Date.now() / 1000
                give(app, "diary", "diary", { missing: null, unread: 2, gone: 2,
                                              days: [{ from: day - 3600, runs: [{ kind: "album", songs: [song("a"), song("b")] }] }] })
            }
        })

        function isControl(item) {
            return item instanceof QQC2.AbstractButton || item instanceof QQC2.Slider || item instanceof QQC2.TextField
                || item instanceof QQC2.ComboBox || item.activeFocusOnTab === true
        }

        // What shows that a page is there and filled.
        readonly property var marks: ({ now: "now", start: "today", search: "hit", albums: "albums", album: "albumHeart",
                                        artist: "similar", playlist: "playAll", stations: "dial", lookback: "lookBackScroll",
                                        diary: "diaryList" })

        // The controls under `item` that reach past `card` sideways, as "name x..right".
        function outside(item, card, found) {
            if (!item.visible || item.opacity === 0 || item.contentWidth > item.width + 1 && item.contentX !== undefined) {
                return found
            }
            if (isControl(item) && item.width > 0) {
                var x = item.mapToItem(card, 0, 0).x
                if (x < -0.5 || x + item.width > card.width + 0.5) {
                    found.push((item.objectName || String(item)) + " \"" + (item.text || "") + "\" "
                               + Math.round(x) + ".." + Math.round(x + item.width) + " of " + Math.round(card.width))
                }
            }
            for (var i = 0; i < item.children.length; i++) {
                outside(item.children[i], card, found)
            }
            return found
        }

        function rows(names) {
            var out = []
            names.forEach(function (name) {
                [narrowest, 800, 1200].forEach(function (width) {
                    [true, false].forEach(function (de) {
                        out.push({ tag: name + " " + width + (de ? " de" : " en"), page: name, width: width, de: de })
                    })
                })
            })
            return out
        }

        function initTestCase() { KanteStyle.kind = KanteStyle.Kind.Kante }
        function cleanupTestCase() { KanteStyle.kind = KanteStyle.Kind.System }

        // The texts are read when a page is made.
        function make(maker, data, properties) {
            Lang.de = data.de
            var item = createTemporaryObject(maker, root, Object.assign({ window: fakeWindow, width: data.width, height: root.height }, properties))
            verify(item, maker.errorString())
            return item
        }

        function test_no_control_reaches_past_its_card_data() { return rows(Object.keys(pages)) }

        function test_no_control_reaches_past_its_card(data) {
            var status = { song: song("a"), playing: true, position: 30 }
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify(data.page === "now" ? status : { song: null }) })
            var page = make(playerMaker, data, { app: app })
            pages[data.page](app, page)
            // A page slid over another: wait until the one below is gone.
            var stack = findChild(page, "pages")
            if (stack) {
                tryVerify(function () { return !stack.busy })
            }
            wait(50)
            verify(Probe.named(page, marks[data.page]), marks[data.page] + " is not shown")
            var now = findChild(page, "now")
            var rest = findChild(page, "rest")
            var found = []
            if (now.visible) {
                outside(now, now, found)
            }
            if (rest.visible) {
                outside(rest, rest, found)
            }
            compare(found.join("\n"), "")
        }

        function test_no_setting_reaches_past_the_window_data() { return rows(["settings"]) }

        function test_no_setting_reaches_past_the_window(data) {
            var app = createTemporaryObject(fakeMaker, root)
            var page = make(settingsMaker, data, { app: app })
            wait(50)
            compare(outside(page, page, []).join("\n"), "")
        }
    }
}
