import QtQuick
import QtTest
import "../signalpath.js" as Path
import "../soundpath.js" as Sound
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

        function test_crossfeed_is_said_on_headphones_only() {
            function said(hearing) {
                return Sound.klangText({ dsp: { hearing: hearing, crossfeed: "light" } }, {}, null)
            }
            verify(said("headphones").indexOf("Crossfeed") >= 0, said("headphones"))
            compare(said("speakers").indexOf("Crossfeed"), -1)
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
                         "tempo", "mixing", "replaygain", "fading", "preamp", "equalizer", "width", "crossfeed", "room",
                         "compressor", "magic", "upmix", "limiter", "volume", "sleep", "shared", "dither", "rounded"]
            var said = []
            Path.stations(way(names), song, {}, status(null)).forEach(function (station) {
                said = said.concat(station.changes)
            })
            compare(said.length, names.length)
            names.forEach(function (name) { verify(said.indexOf(name) < 0, name) })
        }

        // After a jump or a skip the path is gone for a moment: badge and card stay.
        function test_the_last_path_is_held_until_the_next_one() {
            var made = badge(way(["volume"]))
            made.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            var card = findChild(made, "pathCard")
            tryVerify(function () { return card.opened })

            made.status = status(null)
            verify(made.visible, "badge gone")
            verify(card.visible, "card closed")
            compare(made.text, Lang.t("Verändert", "Changed"))

            made.status = status(way([]))
            compare(made.text, Lang.t("Unverändert", "Unchanged"))

            made.status = status(null)
            made.song = null
            verify(!made.visible, "held without a song")
        }

        // A song that never gets a path, e.g. one that fails: the old one does not stay.
        function test_a_held_path_goes_after_a_while() {
            var made = badge(way([]))
            made.status = status(null)
            verify(made.visible)
            tryVerify(function () { return !made.visible }, 8000)
        }

        // A station is named by the status, not by a song.
        function test_a_station_holds_its_path_too() {
            var made = badge(way([], "lossy", "radio"))
            made.song = null
            made.status = { onAir: { id: "r" }, path: null, output: open, layout: "stereo" }
            verify(made.visible)
            made.status = ({})
            verify(!made.visible)
        }

        // A transition bends a tempo with the control at 100 % or not offered at all.
        function test_a_tempo_change_of_a_transition_says_so() {
            function said(tempo) {
                var now = status(way(["tempo"]))
                now.tempo = tempo
                return Path.stations(way(["tempo"]), song, {}, now)[2].changes[0]
            }
            var matched = Lang.t("Tempo angeglichen", "Tempo matched")
            compare(said(null), matched)
            compare(said(100), matched)
            compare(said(125), "Tempo 125 %")
        }

        // A song moved by a semitone keeps its tempo; both at once name both.
        function test_a_moved_pitch_says_so_and_not_a_tempo() {
            function said(changes) {
                return Path.stations(way(changes), song, {}, status(way(changes)))[2].changes
            }
            var moved = Lang.t("Tonhöhe angepasst (ein Halbton)", "Pitch matched (one semitone)")
            compare(said(["pitch"]), [moved])
            compare(said(["tempo", "pitch"]), [Lang.t("Tempo angeglichen", "Tempo matched"), moved])
        }

        // Nearly full is not "100 %".
        function test_a_volume_just_short_of_full_says_so() {
            function said(volume) {
                var path = way(["volume"])
                path.volume = volume
                return Path.stations(path, song, {}, status(null))[2].changes[0]
            }
            var comma = Lang.de ? "," : "."
            verify(said(0.997).indexOf("99" + comma + "7 %") >= 0, said(0.997))
            verify(said(0.99999).indexOf("99" + comma + "9 %") >= 0, said(0.99999))
            verify(said(0.8).indexOf("80 %") >= 0, said(0.8))
        }

        // The preamp alone would read as if the curve made it quieter.
        function test_the_curve_names_what_is_made_up_for() {
            var path = way(["headphone-curve"])
            path.curveMakeupDb = 4.8
            var settings = { dsp: { "headphone-curve": { name: "Studio", "preamp-db": -6.2 } } }
            var said = Path.stations(path, song, settings, status(path))[3].changes[0]
            var words = Lang.t("Vorverstärkung −6,2 dB, Ausgleich +4,8 dB", "preamp −6.2 dB, makeup +4.8 dB")
            verify(said.indexOf(words) >= 0, said)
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
