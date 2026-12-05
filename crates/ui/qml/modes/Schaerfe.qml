import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import QtQuick.Controls as QQC2
import Kante
import ".."

// Schärfe: listening like a lens. Seven related songs stand one behind the other in the
// room; the person picks which depth is sharp and how deep the sharp zone is.
//
//   far (top)     ·  ○ ·            blurred: dull, quiet, a wide soft disc
//   - - - - - - - - ◉ - - - - - -   the focus plane: clear, present, named
//   near (bottom)   ●  ·
//
// A song at depth `d` (0 near .. 1 far) is `blur` = |d - focus| / zone away from sharp.
// Sharp songs keep their full level and bright top; the rest get a low-pass and less gain.
// Each song sits at its depth (2..14 m ahead) and a little left or right; the engine's
// fall-off and, on headphones, the binaural decoder add the distance. The scene goes out
// four times a second; the engine glides between.
//
// Screenshot hook (demo build only): --act far   focuses the far end with a narrow aperture.
ModePage {
    id: page

    title: t("Schärfe", "Focus")
    thought: t(
        "Hören wie ein Objektiv. Sieben verwandte Lieder stehen hintereinander im Raum. Du stellst die Schärfe ein: was im Fokus liegt, klingt klar und nah, der Rest verschwimmt zu dumpfem, leisem Bokeh. Die Blende bestimmt, wie tief der scharfe Bereich reicht.",
        "Listening like a lens. Seven related songs stand one behind the other in the room. You set the focus: what lies in focus sounds clear and present, the rest blurs into dull, quiet bokeh. The aperture sets how deep the sharp zone reaches.")
    needs: t(
        "Energie und Stimmung je Stück aus AudioMuse, um verwandte Lieder zu finden; Navidrome liefert den Stream. Mit Kopfhörern hörst du die Tiefe wirklich. Hall als Unschärfe fehlt dem Player: hier ist Unschärfe dumpfer und leiser.",
        "Energy and mood per song from AudioMuse to find related songs; Navidrome delivers the stream. On headphones you really hear the depth. The player has no reverb to blur with: here blur is duller and quieter.")

    readonly property int catalogSize: 400
    readonly property int lineupSize: 7
    // Space: depth runs from nearM to farM ahead; songs spread sideways by up to spreadM.
    readonly property real nearM: 2
    readonly property real farM: 14
    readonly property real spreadM: 4
    // Sharpness is a bell of the blur; blur is clamped at 1 (fully blurred).
    readonly property real bellWidth: 1.4
    readonly property real minAperture: 0.05
    readonly property real apertureScale: 0.5
    // Sound: sharp songs are clear and loud, fully blurred ones dull and quiet.
    readonly property real blurGain: 0.1
    readonly property real clearHz: 16000
    readonly property real blurHz: 400
    // The scene goes out this often; the engine glides over `glideS` between.
    readonly property int sendMs: 250
    readonly property real glideS: 0.3
    // A key press moves the focus this far (share of the depth), the aperture this far.
    readonly property real focusStep: 0.04
    readonly property real apertureStep: 0.05
    // Names show on songs at least this sharp.
    readonly property real namedAt: 0.5
    // Stage geometry: depth axis margin, disc sizes in px.
    readonly property int axisW: KanteStyle.unit(48)
    readonly property int stagePad: KanteStyle.unit(40)
    readonly property int nearR: KanteStyle.unit(34)
    readonly property int farR: KanteStyle.unit(18)
    readonly property real growth: 1.2
    readonly property int legendAt: KanteStyle.unit(900)
    readonly property int dashPx: KanteStyle.unit(6)

    readonly property string act: window ? window.arg("--act", "") : ""

    // Depth of the focus plane (0 near .. 1 far) and the aperture (min .. 1, wide = deep).
    property real focusAt: 0.3
    property real aperture: 0.22
    property var lineup: []
    property bool started: false
    readonly property real zone: Math.max(minAperture, aperture * apertureScale)
    readonly property bool headphones: settings.dsp ? settings.dsp.hearing === "headphones" : false
    readonly property var sharpNames: lineup.filter(function (s) { return sharpOf(s) > namedAt })
        .map(function (s) { return s.title })

    function clamp(v, lo, hi) { return Math.max(lo, Math.min(hi, v)) }

    function blurOf(s) { return clamp(Math.abs(s.depth - focusAt) / zone, 0, 1) }

    // A bell from 1 (in focus) to exactly 0 (fully blurred): the unscaled one stops at
    // exp(-bellWidth), and the most blurred song would never reach `blurHz` and `blurGain`.
    function sharpOf(s) {
        var b = blurOf(s)
        var floor = Math.exp(-bellWidth)
        return (Math.exp(-b * b * bellWidth) - floor) / (1 - floor)
    }

    function metres(depth) { return nearM + depth * (farM - nearM) }

    // A hue from the song's id, so a song keeps its colour.
    function hueOf(id) {
        var h = 0
        for (var i = 0; i < id.length; i++) {
            h = (h * 31 + id.charCodeAt(i)) % 360
        }
        return h / 360
    }

    // The playing song (else the first catalog song) and its six nearest neighbours by
    // mood and energy, nearest first: the nearest stands in front.
    function pick(list) {
        if (list.length === 0) {
            return []
        }
        var anchor = list[0]
        var playing = page.song ? page.song.id : ""
        for (var i = 0; i < list.length; i++) {
            if (list[i].id === playing) {
                anchor = list[i]
            }
        }
        var byId = {}
        list.forEach(function (s) { byId[s.id] = s })
        var ids = JSON.parse(app.nearestMany(anchor.valence, anchor.energy, lineupSize, "[]"))
        // Only songs this page knows: the player's catalog may hold more than `list`.
        var chosen = ids.filter(function (id) { return byId[id] }).map(function (id) { return byId[id] })
        return chosen.map(function (c, k) {
            // Sideways: a fixed scatter in -1..1, so the same song keeps its side.
            return {
                id: c.id, title: c.title, artist: c.artist,
                side: ((k * 47) % 76) / 38 - 1,
                depth: chosen.length > 1 ? k / (chosen.length - 1) : 0,
                hue: hueOf(c.id)
            }
        })
    }

    function begin() {
        if (started) {
            return
        }
        var list = (app && app.catalog ? JSON.parse(app.catalog) : []).filter(function (s) {
            return typeof s.energy === "number" && typeof s.valence === "number"
        })
        if (list.length === 0) {
            return
        }
        lineup = pick(list)
        if (act === "far") {
            focusAt = 0.85
            aperture = 0.15
        }
        started = true
        send()
    }

    // Every song at its place, its level and low-pass by its sharpness.
    function send() {
        if (!started) {
            return
        }
        var parts = lineup.map(function (s) {
            var sharp = sharpOf(s)
            return {
                id: s.id,
                gain: blurGain + (1 - blurGain) * sharp,
                place: { x: s.side * spreadM, y: metres(s.depth), z: 0 },
                strip: { lowpass: Math.round(blurHz + sharp * (clearHz - blurHz)) }
            }
        })
        app.scene(JSON.stringify(parts), glideS)
    }

    Connections {
        target: page.app
        function onCatalogChanged() { page.begin() }
    }

    Component.onCompleted: {
        app.loadCatalog(catalogSize)
        begin()
    }

    Timer {
        interval: page.sendMs
        running: page.started && !page.paused
        repeat: true
        onTriggered: page.send()
    }

    // One song as a disc: small and ringed when sharp, large and soft when blurred.
    component Bokeh: Item {
        id: disc

        required property var host
        required property var info
        required property Item field
        readonly property real blur: host.blurOf(info)
        readonly property real sharp: host.sharpOf(info)
        readonly property real reach: (host.farR + (host.nearR - host.farR) * (1 - info.depth)) * (1 + blur * host.growth)
        readonly property color tint: Qt.hsla(info.hue, 0.55, 0.6, 1)
        readonly property bool named: sharp > host.namedAt

        x: field.xPx(info.side) - reach
        y: field.yPx(info.depth) - reach
        width: reach * 2
        height: width

        Shape {
            anchors.fill: parent
            ShapePath {
                strokeColor: "transparent"
                fillGradient: RadialGradient {
                    centerX: disc.reach
                    centerY: disc.reach
                    centerRadius: disc.reach
                    focalX: centerX
                    focalY: centerY
                    GradientStop { position: 0; color: Qt.alpha(disc.tint, 0.25 + disc.sharp * 0.7) }
                    GradientStop { position: 0.75; color: Qt.alpha(disc.tint, 0.15 + disc.sharp * 0.5) }
                    GradientStop { position: 1; color: Qt.alpha(disc.tint, 0) }
                }
                PathAngleArc {
                    centerX: disc.reach
                    centerY: disc.reach
                    radiusX: disc.reach
                    radiusY: disc.reach
                    startAngle: 0
                    sweepAngle: 360
                }
            }
        }
        // The crisp edge of a sharp song.
        Rectangle {
            anchors.centerIn: parent
            width: parent.width * 0.92
            height: width
            radius: width / 2
            color: "transparent"
            border.width: KanteStyle.lineWidth * 1.5
            border.color: KanteStyle.strongTextColor
            opacity: disc.named ? (disc.sharp - disc.host.namedAt) * 2 : 0
        }
        QQC2.Label {
            anchors { top: parent.bottom; horizontalCenter: parent.horizontalCenter }
            width: Math.min(disc.field.width / 4, KanteStyle.unit(180))
            horizontalAlignment: Text.AlignHCenter
            text: disc.info.title
            color: KanteStyle.strongTextColor
            elide: Text.ElideRight
            opacity: disc.named ? 1 : 0
        }
        KanteHoverTip {
            text: disc.info.title + " · " + disc.info.artist + " (" + Math.round(disc.host.metres(disc.info.depth)) + " m, "
                + (disc.named ? disc.host.t("scharf", "sharp") : disc.host.t("unscharf", "blurred")) + ")"
        }
    }

    Item {
        id: stage
        anchors { fill: parent; bottomMargin: controls.height + KanteStyle.unit(24) }
        visible: page.lineup.length > 0
        focus: true
        activeFocusOnTab: true
        Accessible.role: Accessible.Pane
        Accessible.name: page.t("Bühne: Tiefe nach oben, der Fokus ist die gestrichelte Linie. Pfeil hoch und runter verschiebt den Fokus, plus und minus die Blende.",
                                "Stage: depth upwards, the focus is the dashed line. Arrow up and down move the focus, plus and minus the aperture.")
        Keys.onUpPressed: page.focusAt = page.clamp(page.focusAt + page.focusStep, 0, 1)
        Keys.onRightPressed: page.focusAt = page.clamp(page.focusAt + page.focusStep, 0, 1)
        Keys.onDownPressed: page.focusAt = page.clamp(page.focusAt - page.focusStep, 0, 1)
        Keys.onLeftPressed: page.focusAt = page.clamp(page.focusAt - page.focusStep, 0, 1)
        Keys.onPressed: function (e) {
            var lowest = page.minAperture / page.apertureScale
            if (e.key === Qt.Key_Plus || e.key === Qt.Key_Equal) {
                page.aperture = page.clamp(page.aperture + page.apertureStep, lowest, 1)
            } else if (e.key === Qt.Key_Minus) {
                page.aperture = page.clamp(page.aperture - page.apertureStep, lowest, 1)
            } else if (e.key === Qt.Key_Home) {
                page.focusAt = 0
            } else if (e.key === Qt.Key_End) {
                page.focusAt = 1
            }
        }

        readonly property real usableH: height - page.stagePad * 2
        function yPx(depth) { return page.stagePad + (1 - depth) * usableH }
        function xPx(side) { return page.axisW + (width - page.axisW) * (0.5 + side * 0.42) }
        function setFrom(y) { page.focusAt = page.clamp(1 - (y - page.stagePad) / usableH, 0, 1) }

        Rectangle {
            anchors { fill: parent; leftMargin: page.axisW }
            color: KanteStyle.sunkenColor
        }

        // The depth axis: metres ahead of the listener.
        Repeater {
            model: [0, 0.25, 0.5, 0.75, 1]
            delegate: QQC2.Label {
                required property real modelData
                width: page.axisW - KanteStyle.unit(6)
                y: stage.yPx(modelData) - height / 2
                horizontalAlignment: Text.AlignRight
                text: Math.round(page.metres(modelData)) + " m"
                color: KanteStyle.mutedTextColor
                font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
            }
        }
        KanteSectionLabel {
            x: page.axisW + KanteStyle.unit(8)
            y: KanteStyle.unit(8)
            text: page.t("Fern", "Far")
        }
        KanteSectionLabel {
            x: page.axisW + KanteStyle.unit(8)
            y: stage.height - height - KanteStyle.unit(8)
            text: page.t("Nah", "Near")
        }

        // The sharp zone: a band around the focus plane.
        Rectangle {
            x: page.axisW
            width: stage.width - page.axisW
            y: stage.yPx(Math.min(1, page.focusAt + page.zone))
            height: stage.yPx(Math.max(0, page.focusAt - page.zone)) - y
            color: Qt.alpha(KanteStyle.focusColor, 0.12)
        }
        // The focus plane, dashed.
        Repeater {
            model: Math.ceil((stage.width - page.axisW) / (page.dashPx * 2))
            delegate: Rectangle {
                required property int index
                x: page.axisW + index * page.dashPx * 2
                y: stage.yPx(page.focusAt)
                width: page.dashPx
                height: KanteStyle.lineWidth
                color: KanteStyle.focusColor
            }
        }

        // Far to near, so near discs lie on top.
        Repeater {
            model: page.lineup.slice().reverse()
            delegate: Bokeh {
                required property var modelData
                host: page
                field: stage
                info: modelData
            }
        }

        // Tap or drag on the stage: the focus goes to that depth.
        MouseArea {
            anchors { fill: parent; leftMargin: page.axisW }
            cursorShape: Qt.SizeVerCursor
            onPressed: function (m) {
                stage.forceActiveFocus()
                stage.setFrom(m.y)
            }
            onPositionChanged: function (m) {
                if (pressed) {
                    stage.setFrom(m.y)
                }
            }
        }

        // The key sits on a surface of the theme, so its own colours stay readable.
        Rectangle {
            anchors { right: parent.right; top: parent.top; margins: KanteStyle.unit(12) }
            width: Math.min(legend.implicitWidth, stage.width / 3) + KanteStyle.unit(12)
            height: legend.implicitHeight + KanteStyle.unit(12)
            color: KanteStyle.backgroundColor
            visible: stage.width > page.legendAt

            KanteLegend {
                id: legend
                anchors { fill: parent; margins: KanteStyle.unit(6) }
                model: [
                    { color: KanteStyle.focusColor, text: page.t("gestrichelt: Fokusebene, Band: scharfe Zone", "dashed: focus plane, band: sharp zone") },
                    { color: KanteStyle.strongTextColor, marker: "ring", text: page.t("Ring und Name: scharf, klar und nah", "ring and name: sharp, clear and present") },
                    { color: KanteStyle.mutedTextColor, text: page.t("große weiche Scheibe: unscharf, dumpf und leise", "large soft disc: blurred, dull and quiet") }
                ]
            }
        }

        KanteBrackets { anchors.fill: parent; active: stage.activeFocus }
    }

    ColumnLayout {
        id: controls
        visible: page.lineup.length > 0
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: KanteStyle.unit(16) }
        spacing: KanteStyle.unit(4)

        QQC2.Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: page.sharpNames.length > 0
                ? page.t("Im Fokus: ", "In focus: ") + page.sharpNames.join(", ")
                : page.t("Im Fokus: nichts, alles ist Bokeh.", "In focus: nothing, all is bokeh.")
            color: KanteStyle.strongTextColor
            font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 1.2)
            elide: Text.ElideRight
        }
        GridLayout {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignHCenter
            Layout.maximumWidth: KanteStyle.unit(560)
            columns: 3
            columnSpacing: KanteStyle.unit(8)

            KanteSectionLabel { text: page.t("Fokus", "Focus") }
            QQC2.Slider {
                Layout.fillWidth: true
                from: 0
                to: 1
                value: page.focusAt
                onMoved: page.focusAt = value
                Accessible.name: page.t("Fokus: Tiefe der scharfen Ebene", "Focus: depth of the sharp plane")
            }
            QQC2.Label {
                text: Math.round(page.metres(page.focusAt)) + " m"
                color: KanteStyle.mutedTextColor
                font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
            }
            KanteSectionLabel { text: page.t("Blende", "Aperture") }
            QQC2.Slider {
                Layout.fillWidth: true
                from: page.minAperture / page.apertureScale
                to: 1
                value: page.aperture
                onMoved: page.aperture = value
                Accessible.name: page.t("Blende: Tiefe der scharfen Zone", "Aperture: depth of the sharp zone")
            }
            QQC2.Label {
                text: "±" + Math.round(page.zone * (page.farM - page.nearM)) + " m"
                color: KanteStyle.mutedTextColor
                font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
            }
        }
        QQC2.Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            visible: !page.headphones || page.status.binaural === false
            text: !page.headphones
                ? page.t("Mit Kopfhörern hörst du die Tiefe wirklich: Einstellungen, „Hören über“.",
                         "With headphones you really hear the depth: settings, “Listen on”.")
                : page.t("Dieses Ausgabegerät kann nicht binaural: die Tiefe klingt nur leiser und dumpfer.",
                         "This output cannot do binaural: depth sounds only quieter and duller.")
            color: KanteStyle.mutedTextColor
            font: KanteStyle.smallFont
            wrapMode: Text.WordWrap
        }
    }

    ColumnLayout {
        anchors.centerIn: parent
        width: Math.min(parent.width - KanteStyle.unit(32), KanteStyle.unit(420))
        visible: page.lineup.length === 0
        spacing: KanteStyle.unit(12)

        KanteBusyIndicator {
            Layout.alignment: Qt.AlignHCenter
            running: page.app.busy !== ""
            visible: running
        }
        KanteEmptyState {
            Layout.fillWidth: true
            visible: page.app.busy === ""
            title: page.t("Keine Schärfe", "Nothing to focus")
            text: !page.app.muse
                ? page.t("AudioMuse-AI fehlt: ohne Analyse findet klang keine verwandten Lieder.",
                         "AudioMuse-AI is missing: without analysis klang finds no related songs.")
                : page.t("Die Sammlung ist noch leer oder nicht analysiert.", "The library is empty or not analysed yet.")
        }
    }
}
