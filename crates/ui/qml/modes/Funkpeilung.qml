import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Funkpeilung: a shortwave radio. Stations are songs the person has rarely or never
// played, spread over the band by their energy (calm low, loud high). Between stations
// there is none: only the two nearest are heard, far and muffled. Tuning near one brings
// its song up out of the murk:
//
//   MHz  88      92      96      100     104     108
//        |.. . . |.. ▌ . |.. . ▌ .|.. . . |. ▌ . .|          ▌ station
//                         ▲ needle           tuned: gain and lowpass by accuracy q
//
//   q = 1 - distance / tuneMHz            gain      lowpass
//   far (q = 0)  two neighbours           faint     250 Hz   (the "noise": murk, not hiss)
//   near (q → 1) the station              0.9       open
//
// The player has no noise source; the murk is real songs, quiet and dull. A detuned
// station wobbles a little in level and lowpass (the drift).
//
// Screenshot hook (demo build only, window.arg): --act tuned  tunes the second station in.
ModePage {
    id: page

    title: t("Funkpeilung", "Radio direction finder")
    thought: t(
        "Ein Kurzwellenradio. Zwischen den Sendern ist nichts, nur fernes Dumpfes. Drehe langsam, und Lieder tauchen heraus. Die Sender sind Lieder, die du kaum oder nie gehört hast.",
        "A shortwave radio. Between stations there is nothing, only something far and dull. Turn slowly and songs rise out of it. The stations are songs you have rarely or never played.")
    needs: t(
        "Pegel und Tiefpass je Quelle als Empfangsstärke; mehrere Quellen gleichzeitig, nur Pegel gleiten; Katalog mit Energie (AudioMuse-AI) als Frequenzband. Ein Rauschgenerator fehlt im Player: statt Rauschen hörst du zwei Nachbarsender leise und dumpf.",
        "Level and lowpass per source as reception; several sources at once, only levels glide; a catalog with energy (AudioMuse-AI) as the band. The player has no noise generator: instead of hiss you hear two neighbouring stations, quiet and dull.")

    readonly property real bandLow: 88
    readonly property real bandHigh: 108
    // Stations sit between these, one every `stepMHz` by rank, nudged by their energy.
    readonly property real firstMHz: 90
    readonly property int stationCount: 8
    readonly property real stepMHz: 2.4
    readonly property real nudgeMHz: 0.6
    // The catalog asked for, and the pool of least-played songs the stations come from.
    readonly property int catalogCount: 300
    readonly property int poolFactor: 3
    // Tuning: a station is heard within `tuneMHz`; named when q passes the two limits.
    readonly property real tuneMHz: 0.5
    readonly property real nameQ: 0.82
    readonly property real guessQ: 0.4
    readonly property real stepKeyMHz: 0.05
    readonly property real scanMHzPerS: 0.9
    readonly property real scanStopMHz: 0.03
    readonly property real scanFrameS: 0.03
    // Sound: the station (gain, lowpass), the murk, the drift.
    readonly property real stationGain: 0.9
    readonly property real murkGain: 0.12
    readonly property real murkHz: 250
    readonly property real openHz: 16000
    readonly property real driftMs: 90
    readonly property real driftGain: 0.3
    readonly property real driftHz: 0.4
    readonly property real silentGain: 0.005
    readonly property int heardStations: 3
    readonly property int sceneMs: 120
    readonly property real glideS: 0.15

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: app ? JSON.parse(app.catalog) : []

    property var stations: []
    property real freq: bandLow
    property bool scanning: false
    property bool started: false

    // The nearest station and how well it is tuned in, 0..1.
    readonly property var best: nearestTo(freq)
    readonly property real quality: best ? Math.max(0, 1 - Math.abs(best.f - freq) / tuneMHz) : 0

    function nearestTo(f) {
        var pick = null
        for (var i = 0; i < stations.length; i++) {
            if (!pick || Math.abs(stations[i].f - f) < Math.abs(pick.f - f)) {
                pick = stations[i]
            }
        }
        return pick
    }

    function fmt(f) { return f.toFixed(1).replace(".", t(",", ".")) + " MHz" }

    function energyOf(song) { return song.energy !== undefined && song.energy !== null ? song.energy : 0.5 }

    // Eight stations from the least played songs, spread over their energy, calm low.
    function build() {
        if (started || songs.length < stationCount) {
            return
        }
        var pool = songs.slice().sort(function (a, b) { return (a.plays || 0) - (b.plays || 0) })
            .slice(0, stationCount * poolFactor)
        pool.sort(function (a, b) { return energyOf(a) - energyOf(b) })

        var list = []
        for (var i = 0; i < stationCount; i++) {
            var song = pool[Math.round(i * (pool.length - 1) / (stationCount - 1))]
            var nudge = ((energyOf(song) * 10) % 1 - 0.5) * nudgeMHz
            list.push({ song: song, f: firstMHz + i * stepMHz + nudge })
        }
        stations = list
        started = true
        if (act === "tuned") {
            freq = list[1].f + scanStopMHz
        }
        sing()
    }

    function tune(f) { freq = Math.max(bandLow, Math.min(bandHigh, f)) }

    function jump(step) {
        scanning = false
        var pick = null
        for (var i = 0; i < stations.length; i++) {
            var d = (stations[i].f - freq) * step
            if (d > scanStopMHz && (!pick || d < (pick.f - freq) * step)) {
                pick = stations[i]
            }
        }
        if (pick) {
            tune(pick.f)
        }
    }

    // The scan runs up the band and stops at the next station; at the top it wraps.
    function scan() {
        if (!started) {
            return
        }
        tune(freq + scanStopMHz * 2)
        scanning = true
    }

    function advance() {
        tune(freq + scanMHzPerS * scanFrameS)
        if (freq >= bandHigh) {
            tune(bandLow)
        }
        var s = nearestTo(freq)
        if (s && Math.abs(s.f - freq) < scanStopMHz) {
            scanning = false
        }
    }

    // The scene: the nearest stations at their level; the tuned one climbs out of the murk.
    function sing() {
        if (!started) {
            return
        }
        var near = stations.slice().sort(function (a, b) { return Math.abs(a.f - freq) - Math.abs(b.f - freq) })
            .slice(0, heardStations)
        var drift = Math.sin(Date.now() / driftMs) * (1 - quality)
        var parts = near.map(function (s, i) {
            var part = { id: s.song.id }
            if (i === 0) {
                var q2 = quality * quality
                part.gain = Math.max(murkGain * (1 - quality), q2 * stationGain) * (1 + drift * driftGain)
                part.strip = { lowpass: (murkHz + q2 * openHz) * (1 + drift * driftHz) }
                return part
            }
            part.gain = Math.max(silentGain, murkGain * 0.5 * (1 - quality * quality))
            part.strip = { lowpass: murkHz }
            return part
        })
        app.scene(JSON.stringify(parts), glideS)
    }

    function nameShown() {
        if (!best || quality < guessQ) {
            return t("Kein Sender", "No station")
        }
        if (quality < nameQ) {
            return "…" + best.song.title.slice(0, 3) + "…"
        }
        return best.song.title + " · " + best.song.artist
    }

    // Red is the needle's: the stations take the other six labels.
    function colorOf(i) { return KanteStyle.stageLabelColor(KanteStyle.labels[1 + i % (KanteStyle.labels.length - 1)]) }

    Component.onCompleted: {
        app.loadCatalog(catalogCount)
        build()
        stage.forceActiveFocus()
    }
    onSongsChanged: build()

    Keys.onLeftPressed: { scanning = false; tune(freq - stepKeyMHz) }
    Keys.onRightPressed: { scanning = false; tune(freq + stepKeyMHz) }
    Keys.onUpPressed: jump(1)
    Keys.onDownPressed: jump(-1)
    Keys.onSpacePressed: scan()

    Timer {
        interval: page.sceneMs
        running: page.started && !page.paused
        repeat: true
        onTriggered: page.sing()
    }
    Timer {
        interval: page.scanFrameS * 1000
        running: page.scanning
        repeat: true
        onTriggered: page.advance()
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0
        visible: page.started

        Rectangle {
            id: stage
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: KanteStyle.stageColor
            clip: true
            activeFocusOnTab: true
            Accessible.role: Accessible.Slider
            Accessible.name: page.t("Senderwahl; Pfeil links und rechts dreht, hoch und runter springt zum nächsten Sender, Leertaste sucht",
                                    "Tuning; arrow left and right turn, up and down jump to the next station, space scans")

            readonly property real pad: KanteStyle.unit(16)
            readonly property real scaleHeight: KanteStyle.unit(170)
            readonly property real markTop: KanteStyle.unit(20)
            readonly property real markHeight: KanteStyle.unit(48)
            readonly property color needle: KanteStyle.stageLabelColor("red")
            readonly property color ink: KanteStyle.stageTextColor
            readonly property color dim: Qt.alpha(KanteStyle.stageTextColor, 0.55)

            function px(f) { return (f - page.bandLow) / (page.bandHigh - page.bandLow) * dial.width }

            // The readout: frequency, and the station once it is tuned in.
            RowLayout {
                id: readout
                anchors { left: parent.left; right: parent.right; top: parent.top; margins: stage.pad }
                spacing: KanteStyle.unit(16)

                Text {
                    text: page.fmt(page.freq)
                    color: stage.ink
                    font: KanteStyle.monoFont(Kirigami.Theme.defaultFont.pointSize * 2, true)
                }
                Text {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignRight
                    text: KanteStyle.caps(page.nameShown(), font)
                    color: page.quality >= page.nameQ ? stage.ink : stage.dim
                    font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
                    elide: Text.ElideRight
                }
            }

            // The dial: scale, station marks and needle.
            Item {
                id: dial
                anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: stage.pad }
                height: stage.scaleHeight

                KanteCanvas {
                    anchors.fill: parent
                    repaintOn: [page.stations, width, height]
                    onWidthChanged: requestPaint()

                    onPaint: {
                        var g = getContext("2d")
                        g.reset()
                        g.strokeStyle = stage.dim
                        g.fillStyle = stage.dim
                        g.lineWidth = 1
                        g.font = Math.max(12, Kirigami.Units.gridUnit * 0.75) + "px monospace"
                        g.textAlign = "center"

                        // Ticks every 0.5 MHz, long at 2, a number every 4.
                        for (var m = page.bandLow; m <= page.bandHigh + 0.01; m += 0.5) {
                            var x = Math.round(stage.px(m)) + 0.5
                            var len = m % 2 === 0 ? 18 : m % 1 === 0 ? 10 : 5
                            g.beginPath()
                            g.moveTo(x, height)
                            g.lineTo(x, height - len)
                            g.stroke()
                            if (m % 4 === 0) {
                                g.fillText(m, Math.min(width - 12, Math.max(12, x)), height - 28)
                            }
                        }
                        g.textAlign = "right"
                        g.fillText("MHz", width, height - 48)

                        for (var i = 0; i < page.stations.length; i++) {
                            g.fillStyle = page.colorOf(i)
                            g.fillRect(stage.px(page.stations[i].f) - 3, stage.markTop, 6, stage.markHeight)
                        }
                    }
                }

                Rectangle {
                    x: stage.px(page.freq) - width / 2
                    width: KanteStyle.unit(3)
                    height: parent.height
                    color: stage.needle
                }

                MouseArea {
                    id: knob
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.SizeHorCursor
                    readonly property real at: page.bandLow + Math.max(0, Math.min(1, mouseX / width)) * (page.bandHigh - page.bandLow)
                    onPressed: { page.scanning = false; page.tune(at); stage.forceActiveFocus() }
                    onPositionChanged: if (pressed) { page.tune(at) }
                    Accessible.role: Accessible.Slider
                    Accessible.name: page.t("Frequenz", "Frequency")
                }
                KanteHoverTip {
                    target: knob
                    readonly property var near: page.nearestTo(knob.at)
                    text: page.fmt(knob.at) + (near && Math.abs(near.f - knob.at) < page.tuneMHz
                        ? " · " + near.song.title + " · " + near.song.artist : "")
                }
            }

            // The tuning eye: how well the station is tuned in.
            ColumnLayout {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: stage.pad }
                spacing: KanteStyle.unit(4)

                Text {
                    text: KanteStyle.caps(page.t("Abstimmanzeige", "Tuning eye"), font) + " · " + Math.round(page.quality * 100) + " %"
                    color: stage.dim
                    font: KanteStyle.labelFont()
                }
                Rectangle {
                    Layout.fillWidth: true
                    height: KanteStyle.unit(8)
                    color: Qt.alpha(stage.ink, 0.15)
                    Rectangle {
                        width: parent.width * page.quality
                        height: parent.height
                        color: page.quality >= page.nameQ ? KanteStyle.stageLabelColor("green") : KanteStyle.stageLabelColor("yellow")
                    }
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing

            QQC2.Label {
                Layout.fillWidth: true
                text: page.t("Zwischen den Sendern hörst du nur zwei Nachbarn, leise und dumpf: das Rauschen ist ihr Stand-in, der Player hat keines.",
                             "Between stations you hear only two neighbours, quiet and dull: that stands in for noise, the player has none.")
                color: KanteStyle.mutedTextColor
                wrapMode: Text.WordWrap
            }
            KanteLegend {
                Layout.fillWidth: true
                model: [
                    { color: stage.needle, text: page.t("Nadel: deine Frequenz in MHz", "Needle: your frequency in MHz") },
                    { color: page.colorOf(0), text: page.t("Marke: ein Sender, ein Lied, das dir fehlt; rechts lauter", "Mark: a station, a song you lack; louder to the right") },
                    { color: KanteStyle.stageLabelColor("green"), text: page.t("Abstimmanzeige: wie genau der Sender sitzt", "Tuning eye: how exactly the station sits") }
                ]
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: Kirigami.Units.smallSpacing

                KanteButton {
                    text: page.t("← Sender", "← Station")
                    onClicked: { page.jump(-1); stage.forceActiveFocus() }
                }
                KanteButton {
                    text: page.scanning ? page.t("Suche …", "Scanning …") : page.t("Suchlauf", "Scan")
                    onClicked: { page.scan(); stage.forceActiveFocus() }
                }
                KanteButton {
                    text: page.t("Sender →", "Station →")
                    onClicked: { page.jump(1); stage.forceActiveFocus() }
                }
            }
        }
    }

    ColumnLayout {
        anchors.centerIn: parent
        visible: !page.started
        spacing: Kirigami.Units.largeSpacing

        KanteBusyIndicator {
            Layout.alignment: Qt.AlignHCenter
            running: page.app.busy !== ""
        }
        KanteEmptyState {
            Layout.preferredWidth: Kirigami.Units.gridUnit * 20
            title: page.app.busy !== "" ? page.t("Lade die Sender", "Loading the stations")
                : page.t("Kein Empfang", "No reception")
            text: page.app.busy !== "" ? ""
                : page.app.failed !== "" ? page.app.trouble
                : !page.app.muse
                    ? page.t("AudioMuse-AI fehlt: ohne Analyse kennt klang die Energie nicht und kann das Band nicht belegen.",
                             "AudioMuse-AI is missing: without analysis klang does not know the energy and cannot fill the band.")
                    : page.t("Zu wenige Lieder im Katalog.", "Too few songs in the catalog.")
        }
    }
}
