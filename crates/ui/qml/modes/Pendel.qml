import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."
import "../colors.js" as Colors

// Pendelwelle: eight pendulums of different lengths swing out of step and find back to it
// after a minute (pendulum i swings (24 + i) times in 60 s, so f = (24 + i) / 60 Hz).
// Each carries a song of nearly the same tempo. A song sounds only while its pendulum
// swings to the right, and it comes from where the pendulum is:
//
//   phase   p = 2 pi f t                    angle   0.55 sin p  (the picture)
//   gate    g = clamp(sin p / softGate)     gain    g x gateGain (0 on the left swing)
//   place   x = swingM x sin(p ahead)       y = frontM          (ahead: `leadS`)
//
// so rhythms arise from the phases: the songs come and go against each other and fall
// into one pattern every 60 s. The gate is a soft ramp (`softGate`) because the scene is
// sent 10 times a second and the engine only glides the gains between two scenes.
// Each message holds the state `leadS` ahead, so a gain lands when the picture is there.
//
// Screenshot hook (demo build only, window.arg): --act swing  starts the wave at 7.3 s.
ModePage {
    id: page

    title: t("Pendelwelle", "Pendulum wave")
    thought: t(
        "Acht Pendel unterschiedlicher Länge schwingen aus dem Gleichschritt und finden nach einer Minute zurück. Jedes trägt ein Lied von ähnlichem Tempo und klingt nur, solange es nach rechts schwingt, von dort, wo es gerade ist. Aus den Phasen entstehen Rhythmen, die es in keinem der Lieder gibt.",
        "Eight pendulums of different lengths swing out of step and find back to it after a minute. Each carries a song of similar tempo and sounds only while it swings to the right, from where it is. The phases make rhythms that are in none of the songs.")
    needs: t(
        "Lieder mit Tempo (AudioMuse-AI), jedes an seinem Ort. Der Pegel gleitet, deshalb setzt ein Lied nicht taktgenau ein.",
        "Songs with a tempo (AudioMuse-AI), each at its place. Levels glide, so a song does not come in exactly on the beat.")

    readonly property int pendulums: 8
    readonly property int catalogSize: 300
    // Pendulum i swings (swingsBase + i) times in `waveS` seconds.
    readonly property int swingsBase: 24
    readonly property real waveS: 60
    // The first seconds of each wave count as in step.
    readonly property real inStepS: 1
    // The picture's largest amplitude (rad); narrow windows swing less.
    readonly property real amplitude: 0.55
    // The sound: level when open, how soft the gate ramps (sin p), where it sits (m).
    readonly property real gateGain: 0.4
    readonly property real softGate: 0.12
    readonly property real swingM: 3
    readonly property real frontM: 2
    // The scene is sent this often; the engine glides over `glideS`, and each message
    // holds the state `leadS` ahead so that the glide arrives with the picture.
    readonly property int sendMs: 100
    readonly property real glideS: 0.12
    readonly property real leadS: 0.12
    readonly property real stopFadeS: 0.5
    readonly property int tickMs: 33
    // The act hook starts the wave here (s).
    readonly property real actStartS: 7.3
    // Geometry, in Kante units.
    readonly property real pivotUnits: 52
    readonly property real bobUnits: 18
    readonly property real namesUnits: 64
    readonly property real lightUnits: 7
    readonly property var hues: ["red", "orange", "yellow", "green", "cyan", "blue", "purple", ""]

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: app && load.phase === "ok" ? JSON.parse(app.catalog) : []
    withoutPhones: t("Mit Kopfhörern kommen die Lieder wirklich von links und rechts. Einstellungen, „Hören über“.",
        "With headphones the songs really come from left and right. Settings, “Listen on”.")

    // [{song, muted}], whether the wave swings, when it began (ms), its time (s).
    property var swingers: []
    property bool swinging: false
    property real beganMs: 0
    property real el: 0
    property real tempo: 0

    // The seconds until all pendulums are in step again.
    readonly property int backIn: !swinging || el % waveS < inStepS ? 0 : Math.ceil(waveS - el % waveS)

    function freq(i) { return (swingsBase + i) / waveS }
    function phase(i, at) { return 2 * Math.PI * freq(i) * at }

    // 0 on the left swing, 1 on the right, a short ramp between.
    function gate(i, at) { return Math.max(0, Math.min(1, Math.sin(phase(i, at)) / softGate)) }

    function hueOf(i) {
        var name = hues[i % hues.length]
        if (name !== "") {
            return KanteStyle.stageLabelColor(name)
        }
        var a = KanteStyle.stageLabelColor("red")
        var b = KanteStyle.stageLabelColor("purple")
        return Colors.mix(a, b, 0.5)
    }

    // Eight songs of about one tempo: the carried or playing one's, else the middle of the
    // library's. A carried song is heard on, alone, until the pendulums swing.
    function build() {
        if (swingers.length > 0 || songs.length === 0) {
            return
        }
        var timed = songs.filter(function (s) { return s.bpm > 0 })
        if (timed.length === 0) {
            return
        }
        var playing = song ? timed.find(function (s) { return s.id === song.id }) : null
        var seed = firstVoice(timed) || playing
            || timed.slice().sort(function (a, b) { return a.bpm - b.bpm })[Math.floor(timed.length / 2)]
        pick(seed)
        if (carried && !swinging) {
            app.scene(JSON.stringify([{ id: carried.id, gain: 1 }]), stopFadeS)
        }
    }

    function pick(seed) {
        var skip = [seed.id]
        var list = [seed]
        while (list.length < pendulums) {
            var id = app.byTempo(seed.bpm, JSON.stringify(skip))
            var found = id === "" ? null : songs.find(function (s) { return s.id === id })
            if (!found) {
                break
            }
            skip.push(id)
            list.push(found)
        }
        tempo = seed.bpm
        swingers = list.map(function (s) { return { song: s, muted: false } })
        if (act === "swing") {
            begin(actStartS)
        }
    }

    // A new set: round a random song, not the one before.
    function renew() {
        var before = swingers[0] ? swingers[0].song.id : ""
        var timed = songs.filter(function (s) { return s.bpm > 0 && s.id !== before })
        if (timed.length === 0) {
            return
        }
        var wasSwinging = swinging
        halt()
        pick(timed[Math.floor(Math.random() * timed.length)])
        if (wasSwinging) {
            begin(0)
        }
    }

    function begin(offsetS) {
        if (swingers.length === 0) {
            return
        }
        beganMs = Date.now() - offsetS * 1000
        el = offsetS
        swinging = true
        send()
    }

    function halt() {
        if (!swinging) {
            return
        }
        swinging = false
        el = 0
        app.scene(JSON.stringify(parts(0, true)), stopFadeS)
    }

    function toggle() {
        if (swinging) {
            halt()
        } else {
            begin(0)
        }
    }

    function mute(i) {
        swingers = swingers.map(function (s, n) { return n === i ? { song: s.song, muted: !s.muted } : s })
        send()
    }

    // The scene at time `at`: every song at its pendulum's place, open on the right swing.
    function parts(at, silent) {
        return swingers.map(function (s, i) {
            var open = silent || s.muted ? 0 : gate(i, at)
            return {
                id: s.song.id,
                gain: open * gateGain,
                place: { x: swingM * Math.sin(phase(i, at)), y: frontM, z: 0 }
            }
        })
    }

    function send() {
        if (!swinging || page.paused) {
            return
        }
        // The real time: `el` is up to a tick behind.
        app.scene(JSON.stringify(parts((Date.now() - beganMs) / 1000 + leadS, false)), glideS)
    }

    function keyed(event) {
        if (event.key === Qt.Key_Space) {
            toggle()
            event.accepted = true
            return
        }
        var n = event.key - Qt.Key_1
        if (n >= 0 && n < swingers.length) {
            mute(n)
            event.accepted = true
        }
    }

    onSongsChanged: build()
    Component.onCompleted: {
        load.request = askCatalog(catalogSize)
        build()
        stage.forceActiveFocus()
    }

    Timer {
        interval: page.tickMs
        running: page.swinging
        repeat: true
        onTriggered: page.el = (Date.now() - page.beganMs) / 1000
    }
    Timer {
        interval: page.sendMs
        running: page.swinging
        repeat: true
        onTriggered: page.send()
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0
        visible: page.swingers.length > 0

        // The pendulums. Longer ones (slower) on the left, as physics wants.
        Rectangle {
            id: stage
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: KanteStyle.stageColor
            clip: true
            focus: true
            activeFocusOnTab: true
            Keys.onPressed: function (event) { page.keyed(event) }
            Accessible.role: Accessible.Pane
            Accessible.name: page.t("Acht Pendel; Leertaste startet und hält an, die Tasten 1 bis 8 schalten ein Pendel stumm",
                                    "Eight pendulums; space starts and stops, keys 1 to 8 mute a pendulum")

            // The outer names keep the page's margin (they are padded by `namePad`).
            readonly property real namePad: KanteStyle.unit(4)
            readonly property real side: page.margin - namePad
            readonly property real column: (width - 2 * side) / Math.max(1, page.swingers.length)
            readonly property real pivotY: KanteStyle.unit(page.pivotUnits)
            readonly property real reach: height - pivotY - KanteStyle.unit(page.namesUnits) - KanteStyle.unit(page.bobUnits) * 2
            // The swing stays inside its column: the longest rod sets the angle.
            readonly property real swingMax: Math.min(page.amplitude, Math.asin(Math.min(1, column * 0.34 / Math.max(1, reach))))
            readonly property real bob: Math.min(KanteStyle.unit(page.bobUnits), column * 0.3)
            readonly property color ink: KanteStyle.stageTextColor

            // The beam the pendulums hang from.
            Rectangle {
                x: 0
                y: stage.pivotY - height
                width: stage.width
                height: KanteStyle.unit(2)
                color: stage.ink
                opacity: KanteStyle.dimOpacity
            }

            Repeater {
                model: page.swingers
                delegate: Pendulum {}
            }

            QQC2.Label {
                textFormat: Text.PlainText
                x: page.margin
                y: page.headRoom
                text: page.t("← links · rechts: klingt →", "← left · right: sounds →")
                color: page.stageMutedColor
                font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize)
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: page.margin
            Layout.topMargin: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing

            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: page.swinging
                    ? (page.backIn === 0 ? page.t("Im Gleichschritt", "In step")
                        : page.t("Gleichschritt in " + page.backIn + " s", "Back in step in " + page.backIn + " s"))
                    : page.t("Die Pendel ruhen", "The pendulums rest")
                color: KanteStyle.textColor
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.6)
                Accessible.name: text
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: page.t("Acht Lieder um " + Math.round(page.tempo) + " Schläge je Minute. Ein Tipp auf ein Pendel schaltet es stumm.",
                             "Eight songs around " + Math.round(page.tempo) + " beats a minute. Tap a pendulum to mute it.")
                color: KanteStyle.mutedTextColor
                wrapMode: Text.WordWrap
            }
            EarsHint {
                page: page
                look: EarsHint.Look.Text
                Layout.fillWidth: true
            }
            KanteLegend {
                Layout.fillWidth: true
                model: [
                    { color: KanteStyle.stageLabelColor("yellow"), text: page.t("Hell: das Lied klingt, das Pendel schwingt nach rechts", "Lit: the song sounds, the pendulum swings right") },
                    { color: Qt.alpha(KanteStyle.textColor, 0.45), text: page.t("Dunkel: still (links oder stumm); Länge: je kürzer, desto schneller", "Dark: silent (left or muted); length: the shorter, the faster") }
                ]
            }
            Flow {
                Layout.fillWidth: true
                spacing: Kirigami.Units.largeSpacing

                KanteButton {
                    id: swingButton
                    text: page.swinging ? page.t("Anhalten", "Stop") : page.t("Anstoßen", "Set swinging")
                    onClicked: { page.toggle(); stage.forceActiveFocus() }
                    Accessible.name: text
                }
                KanteButton {
                    text: page.t("Neue Lieder", "New songs")
                    onClicked: { page.renew(); stage.forceActiveFocus() }
                    Accessible.name: page.t("Neue Lieder um ein anderes Tempo", "New songs around another tempo")
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    text: page.t("Leertaste: anstoßen · 1–8: Pendel stumm", "Space: start · 1–8: mute a pendulum")
                    height: swingButton.height
                    verticalAlignment: Text.AlignVCenter
                    color: KanteStyle.mutedTextColor
                    font: Kirigami.Theme.smallFont
                }
            }
        }
    }

    // One pendulum: rod and bob swinging about the beam, the song's name below.
    component Pendulum: Item {
        id: pend
        required property var modelData
        required property int index
        readonly property real gateNow: page.swinging ? page.gate(index, page.el) : 0
        readonly property bool sounding: !modelData.muted && gateNow > 0.05
        readonly property real swing: page.swinging ? stage.swingMax * Math.sin(page.phase(index, page.el)) : 0
        // Physics: the period grows with the root of the length, so L ~ 1 / f^2.
        readonly property real length: stage.reach * Math.pow(page.freq(0) / page.freq(index), 2)
        readonly property color hue: page.hueOf(index)

        x: stage.side + stage.column * index
        width: stage.column
        height: stage.height

        Item {
            id: arm
            x: pend.width / 2
            y: stage.pivotY
            rotation: pend.swing * 180 / Math.PI
            transformOrigin: Item.Top

            Rectangle {
                x: -width / 2
                width: KanteStyle.unit(1.5)
                height: pend.length
                color: stage.ink
                opacity: KanteStyle.dimOpacity
            }
            Rectangle {
                id: bob
                x: -width / 2
                y: pend.length - height / 2
                width: stage.bob * 2
                height: width
                radius: width / 2
                color: pend.modelData.muted ? "transparent" : Qt.alpha(pend.hue, 0.3 + 0.7 * pend.gateNow)
                border.width: pend.modelData.muted || pend.sounding ? KanteStyle.unit(2) : 0
                border.color: pend.modelData.muted ? Qt.alpha(pend.hue, 0.5) : stage.ink
            }
        }

        // A light above the name: on while the song sounds.
        Rectangle {
            x: pend.width / 2 - width / 2
            y: stage.height - KanteStyle.unit(page.namesUnits) - height
            width: KanteStyle.unit(page.lightUnits)
            height: width
            radius: width / 2
            color: pend.hue
            opacity: pend.modelData.muted ? 0.1 : 0.15 + 0.85 * pend.gateNow
        }

        Column {
            x: stage.namePad
            y: stage.height - KanteStyle.unit(page.namesUnits) + KanteStyle.unit(4)
            width: pend.width - 2 * stage.namePad
            Text {
                textFormat: Text.PlainText
                width: parent.width
                text: (pend.index + 1) + " · " + pend.modelData.song.title
                color: pend.modelData.muted ? page.stageMutedColor : stage.ink
                font: KanteStyle.labelFont()
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignHCenter
            }
            Text {
                textFormat: Text.PlainText
                width: parent.width
                text: pend.modelData.song.artist
                color: page.stageMutedColor
                font: KanteStyle.labelFont()
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignHCenter
            }
            Text {
                textFormat: Text.PlainText
                width: parent.width
                text: Math.round(page.freq(pend.index) * page.waveS) + " / " + page.t("min", "min")
                color: page.stageMutedColor
                font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize)
                horizontalAlignment: Text.AlignHCenter
            }
        }

        MouseArea {
            id: touch
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: { page.mute(pend.index); stage.forceActiveFocus() }
            Accessible.role: Accessible.CheckBox
            Accessible.checked: pend.modelData.muted
            Accessible.name: pend.modelData.song.title + ", " + pend.modelData.song.artist
                + (pend.modelData.muted ? page.t(", stumm", ", muted") : "")
        }
        KanteHoverTip {
            target: touch
            text: pend.modelData.song.title + " · " + pend.modelData.song.artist + " · "
                + (pend.modelData.song.guessedBpm ? "?" : Math.round(pend.modelData.song.bpm)) + " bpm"
        }
    }

    LoadState {
        id: load
        app: page.app
        z: 1
        needsMuse: true
        blank: page.swingers.length === 0
        loadingTitle: page.t("Lade die Sammlung", "Loading the library")
        emptyTitle: page.t("Keine Pendel", "No pendulums")
        emptyText: page.t("Die Sammlung ist leer oder hat noch keine Tempi.", "The library is empty or has no tempos yet.")
        museText: page.t("AudioMuse-AI fehlt: ohne Analyse kennt klang das Tempo der Lieder nicht.",
                         "AudioMuse-AI is missing: without analysis klang does not know the songs' tempo.")
    }
}
