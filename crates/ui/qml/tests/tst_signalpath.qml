import QtQuick
import QtTest
import "../signalpath.js" as Path
import "../lang.js" as Lang

// The badge beside the song and its card: the verdict, the four stations, keys.
Item {
    id: root
    width: 360
    height: 700

    TestCase {
        name: "SignalPath"
        when: windowShown

        readonly property var song: ({ id: "s", title: "T",
            file: { format: "flac", bitrate: 900, rate: 44100, depth: 16, channels: 2 } })
        readonly property var open: ({ id: "alsa:front:CARD=USB,DEV=0", held: "asked",
            sharing: "exclusive", rate: 44100, format: "i32" })

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component badgeMaker: Qt.createComponent(Qt.resolvedUrl("../PathBadge.qml"))

        function way(changes, samples, origin) {
            return { origin: origin || "song", transfer: { format: "original", kbps: 0 },
                file: { codec: samples === "lossy" ? "MP3" : "FLAC", samples: samples || "int",
                        bits: samples === "lossy" ? null : 16, channels: 2, rate: 44100 },
                volume: 0.8, levelDb: -7.3, changes: changes }
        }
        function status(path) {
            return { path: path, output: open, layout: "stereo", tempo: null }
        }
        function badge(path) {
            var app = createTemporaryObject(fakeMaker, root)
            var made = createTemporaryObject(badgeMaker, root, { app: app, song: song, status: status(path) })
            verify(made, badgeMaker.errorString())
            return made
        }
        function texts(item, name) {
            var found = []
            function walk(one) {
                if (one.objectName === name) {
                    found.push(one.text)
                }
                for (var i = 0; i < one.children.length; i++) {
                    walk(one.children[i])
                }
            }
            walk(item)
            return found
        }

        function test_the_verdict() {
            compare(Path.verdict(way([])), "unchanged")
            compare(Path.verdict(way([], "lossy")), "decoded")
            compare(Path.verdict(way(["volume"])), "changed")
            compare(Path.verdict(way(["mode"], "int", "mode")), "mixed")
        }

        function test_without_a_path_there_is_no_badge() {
            var made = badge(null)
            verify(!made.visible)
        }

        function test_the_badge_says_the_verdict_and_follows_the_status() {
            var made = badge(way([]))
            verify(made.visible)
            compare(made.text, Lang.t("Unverändert", "Unchanged"))
            made.status = status(way(["volume", "limiter"]))
            compare(made.text, Lang.t("Verändert", "Changed"))
            verify(made.Accessible.name.indexOf("2") >= 0, made.Accessible.name)
        }

        function test_each_change_stands_at_its_station() {
            var stations = Path.stations(way(["transcoded", "volume", "shared"], "lossy"), song, {}, status(null))
            compare(stations.map(function (s) { return s.key }), ["file", "transfer", "klang", "out"])
            compare(stations.map(function (s) { return s.changes.length }), [0, 1, 1, 1])
            var neutral = Path.stations(way([]), song, {}, status(null))
            compare(neutral[2].lines.length, 1)
            verify(neutral[0].lines[0].indexOf("FLAC") === 0, neutral[0].lines[0])
        }

        function test_every_change_has_words() {
            var names = ["transcoded", "unknown", "mode", "channels", "precision", "resampled", "interpolated",
                         "tempo", "mixing", "replaygain", "fading", "preamp", "equalizer", "width", "crossfeed",
                         "compressor", "upmix", "limiter", "volume", "sleep", "shared", "dither", "rounded"]
            var said = []
            Path.stations(way(names), song, {}, status(null)).forEach(function (station) {
                said = said.concat(station.changes)
            })
            compare(said.length, names.length)
            names.forEach(function (name) { verify(said.indexOf(name) < 0, name) })
        }

        function test_keys_open_and_close_the_card() {
            var made = badge(way(["volume"]))
            made.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            var card = findChild(made, "pathCard")
            tryVerify(function () { return card.opened })
            compare(texts(card.contentItem, "change").length, 1)
            verify(card.width <= root.width, card.width + " of " + root.width)
            keyClick(Qt.Key_Escape)
            tryVerify(function () { return !card.visible })
        }
    }
}
