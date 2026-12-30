import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import ".."
import "../range.js" as Range
import "../radio.js" as Radio
import "../troubles.js" as Troubles
import "../lang.js" as Lang

// Hautmusik: music you feel. A body map with three zones, each pulsing with one band of
// what is heard.
//
//        (  )          neck   . highs  (app.high)
//     ___/  \___
//    /  chest   \      chest  . lows   (app.low)
//   hand  | |  hand    hands  . mids   (app.mid), one on each side
//         / \
//
// Each zone swells with its band (smoothed) and flashes on every beat. This is a picture of
// the music: the player has one drive value for all devices (`haptics.prefs.follow`:
// level, low or beat), not one per zone or band. With no device connected the page is a
// preview. The page never connects by itself.
//
// Screenshot hook (demo build only): --act touch   puts the pointer on the chest zone and plays a song.
ModePage {
    id: page

    title: t("Hautmusik", "Skin music")
    thought: t(
        "Musik, die man nicht hört, sondern spürt. Eine Körperkarte zeigt, wo die Tiefen, Mitten und Höhen anliegen: Tiefen auf der Brust, Mitten in den Händen, Höhen im Nacken. Jede Zone schwillt mit ihrem Band und blitzt auf dem Takt.",
        "Music you do not hear but feel. A body map shows where lows, mids and highs land: lows on the chest, mids in the hands, highs on the neck. Each zone swells with its band and flashes on the beat.")
    needs: t(
        "Pegel der drei Bänder und Takte des Players; für echte Haptik Intiface Central mit einem Gerät (buttplug.io). Alle Geräte folgen demselben Wert. Ohne Gerät ist die Seite eine Vorschau.",
        "Levels of the three bands and beats from the player; for real haptics Intiface Central with a device (buttplug.io). All devices follow the same value. Without a device the page is a preview.")

    // Zones are smoothed this often, closing this share of the gap per tick.
    readonly property int tickMs: 33
    readonly property real smoothing: 0.35
    // Band levels are small (loudness 0..~1); this brings a normal song to full swing.
    readonly property real bandGain: 1.6
    // A beat's flash falls to nothing over this long.
    readonly property int flashMs: 260
    // How much the pointer on a zone swells it.
    readonly property real touchBoost: 0.35
    readonly property int ringCount: 3
    // Body width as a share of its height.
    readonly property real bodyAspect: 0.8
    readonly property int twoColumnsAt: KanteStyle.unit(640)
    readonly property int bodyMin: KanteStyle.unit(260)

    readonly property string act: window ? window.arg("--act", "") : ""

    readonly property var haptik: status.haptik || null
    readonly property var devices: status.devices || []
    readonly property string follow: settings.haptics && settings.haptics.prefs ? settings.haptics.prefs.follow : "level"
    readonly property bool connected: haptik !== null && haptik.state === "connected"
    readonly property bool preview: !connected || devices.length === 0
    readonly property var followIds: ["level", "low", "beat"]

    // The three bands: where they land, what they are called, what colour marks them.
    readonly property var bands: [
        { zone: t("Brust", "Chest"), band: t("Tiefen", "Lows"), color: KanteStyle.dataColor(4) },
        { zone: t("Hände", "Hands"), band: t("Mitten", "Mids"), color: KanteStyle.dataColor(1) },
        { zone: t("Nacken", "Neck"), band: t("Höhen", "Highs"), color: KanteStyle.dataColor(0) }
    ]

    // Smoothed band values 0..1 and the beat flash 0..1.
    property real lowNow: 0
    property real midNow: 0
    property real highNow: 0
    property real flash: 0
    // The zone under the pointer or chosen by key: -1 none, else an index of `bands`.
    property int touched: -1
    // The album found for "start a song" held no song.
    property bool noSong: false

    function valueOf(i) { return [lowNow, midNow, highNow][i] }

    function followText() {
        switch (follow) {
        case "low": return t("Tiefen", "Lows")
        case "beat": return t("Takt", "Beat")
        }
        return t("Pegel", "Level")
    }

    function haptikText() {
        if (!app || !app.ready) {
            return t("Die Bibliothek ist noch nicht verbunden.", "The library is not connected yet.")
        }
        if (!haptik) {
            return t("Aus: keine Adresse für Intiface Central eingetragen oder noch nicht verbunden.",
                     "Off: no address for Intiface Central set, or not connected yet.")
        }
        switch (haptik.state) {
        case "connected":
            return devices.length === 0
                ? t("Intiface erreichbar, aber kein Gerät. In Intiface Central nach Geräten suchen lassen.",
                    "Intiface reachable, but no device. Let Intiface Central scan for devices.")
                : t("Intiface erreichbar.", "Intiface reachable.")
        case "connecting": return t("Verbindung wird aufgebaut …", "Connecting …")
        }
        return t("Intiface nicht erreichbar: ", "Intiface not reachable: ") + haptik.why
    }

    // What became of "start a song": empty while nothing was asked or it plays.
    function startText() {
        if (start.phase === "loading") {
            return t("Lädt …", "Loading …")
        }
        if (start.phase === "failed") {
            return t("Laden fehlgeschlagen: ", "Loading failed: ")
                + Troubles.told(start.reason !== "" ? start.reason : app.trouble, app.connection, Lang.de)
        }
        if (start.phase === "empty" || noSong) {
            return t("Die Bibliothek hat kein Album zum Starten.", "The library has no album to start.")
        }
        return ""
    }

    // Starts something to feel when nothing plays: a random album.
    function startSong() {
        noSong = false
        start.request = app.loadShelf("random", 1)
    }

    // Plays the album of the load that ended; the shelf holds what another mode loaded before.
    function playShelf(outcome) {
        if (outcome !== "ok") {
            return
        }
        var shelf = JSON.parse(app.shelf)
        if (shelf.length === 0 || shelf[0].songs.length === 0) {
            noSong = true
            return
        }
        app.playList(JSON.stringify(shelf[0].songs.map(function (s) { return s.id })), 0, "next")
    }

    Component.onCompleted: {
        if (act === "touch") {
            touched = 0
            startSong()
        }
    }

    Connections {
        target: page.app
        function onBeatsChanged() { flashAnim.restart() }
    }

    LoadState {
        id: start
        app: page.app
        display: false
        onFinished: function (kind, outcome) { page.playShelf(outcome) }
    }

    NumberAnimation {
        id: flashAnim
        target: page
        property: "flash"
        from: 1
        to: 0
        duration: page.flashMs
        easing.type: Easing.OutQuad
    }

    Timer {
        interval: page.tickMs
        running: true
        repeat: true
        onTriggered: {
            // A station only counts while it is heard.
            var station = page.onAir !== null && Radio.kind(page.onAir) === "sounds"
            var live = (page.song !== null || station) && !page.paused
            page.lowNow += ((live ? Range.clamp(page.app.low * page.bandGain) : 0) - page.lowNow) * page.smoothing
            page.midNow += ((live ? Range.clamp(page.app.mid * page.bandGain) : 0) - page.midNow) * page.smoothing
            page.highNow += ((live ? Range.clamp(page.app.high * page.bandGain) : 0) - page.highNow) * page.smoothing
        }
    }

    // One zone: a dot with rings that swell with its band and flash on the beat.
    component Zone: Item {
        id: zone

        required property var host
        required property int slot
        readonly property var info: host.bands[slot]
        readonly property real touch: host.touched === slot ? host.touchBoost : 0
        readonly property real value: Range.clamp(host.valueOf(slot) + touch)
        readonly property real reach: KanteStyle.unit(28)

        width: reach * 2
        height: width

        Repeater {
            model: zone.host.ringCount
            delegate: Rectangle {
                required property int index
                anchors.centerIn: parent
                width: zone.reach * (0.5 + (index + 1) * 0.5 * (1 + zone.value))
                height: width
                radius: width / 2
                color: "transparent"
                border.width: KanteStyle.lineWidth * 2
                border.color: zone.info.color
                opacity: Math.min(1, Math.max(0, zone.value - index * 0.18) + zone.host.flash * 0.3 * (1 - index / zone.host.ringCount))
            }
        }
        Rectangle {
            anchors.centerIn: parent
            width: KanteStyle.unit(12) + zone.value * KanteStyle.unit(14)
            height: width
            radius: width / 2
            color: zone.info.color
            border.width: KanteStyle.lineWidth
            border.color: KanteStyle.strongTextColor
        }
        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            onEntered: zone.host.touched = zone.slot
            onExited: zone.host.touched = -1
        }
        KanteHoverTip {
            text: zone.info.zone + " · " + zone.info.band + " " + Math.round(zone.host.valueOf(zone.slot) * 100) + " %"
        }
    }

    // One band's meter: key, label, bar, percentage.
    component Meter: RowLayout {
        id: meter

        required property var host
        required property int slot
        readonly property var info: host.bands[slot]
        readonly property real value: host.valueOf(slot)

        Layout.fillWidth: true
        spacing: KanteStyle.unit(8)
        Accessible.role: Accessible.ProgressBar
        Accessible.name: info.zone + " " + info.band + " " + Math.round(value * 100) + " %"

        Rectangle {
            implicitWidth: KanteStyle.swatchSize
            implicitHeight: KanteStyle.swatchSize
            color: meter.info.color
        }
        QQC2.Label {
            textFormat: Text.PlainText
            Layout.preferredWidth: KanteStyle.unit(130)
            text: meter.info.zone + " · " + meter.info.band
            color: KanteStyle.strongTextColor
            elide: Text.ElideRight
        }
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: KanteStyle.unit(10)
            color: KanteStyle.sunkenColor
            Rectangle {
                width: parent.width * meter.value
                height: parent.height
                color: meter.info.color
            }
        }
        QQC2.Label {
            textFormat: Text.PlainText
            Layout.preferredWidth: KanteStyle.unit(44)
            horizontalAlignment: Text.AlignRight
            text: Math.round(meter.value * 100) + " %"
            color: KanteStyle.mutedTextColor
            font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
        }
    }

    GridLayout {
        anchors { fill: parent; margins: page.margin; topMargin: page.headRoom }
        columns: width > page.twoColumnsAt ? 2 : 1
        columnSpacing: KanteStyle.unit(24)
        rowSpacing: KanteStyle.unit(12)

        // The body and its zones.
        Item {
            id: body
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredWidth: 1
            Layout.preferredHeight: 1
            Layout.minimumHeight: page.bodyMin
            focus: true
            activeFocusOnTab: true
            Accessible.role: Accessible.Pane
            Accessible.name: page.t("Körperkarte: Pfeil links und rechts wählt eine Zone, Escape löst sie.",
                                    "Body map: arrow left and right choose a zone, Escape releases it.")
            Keys.onLeftPressed: page.touched = Math.max(0, page.touched - 1)
            Keys.onRightPressed: page.touched = Math.min(page.bands.length - 1, page.touched + 1)
            Keys.onEscapePressed: page.touched = -1

            readonly property real bodyW: Math.min(width, height * page.bodyAspect)
            readonly property real x0: (width - bodyW) / 2
            function px(u) { return x0 + u * bodyW }
            function py(v) { return v * height }

            onWidthChanged: outline.requestPaint()
            onHeightChanged: outline.requestPaint()

            // The silhouette as lines: head, neck, shoulders, arms, trunk, legs.
            Canvas {
                id: outline
                anchors.fill: parent
                onPaint: {
                    var c = getContext("2d")
                    c.reset()
                    c.strokeStyle = KanteStyle.mutedTextColor
                    c.lineWidth = KanteStyle.lineWidth * 2
                    c.lineCap = "round"
                    c.beginPath()
                    c.arc(body.px(0.5), body.py(0.08), body.height * 0.06, 0, Math.PI * 2)
                    c.moveTo(body.px(0.5), body.py(0.14)); c.lineTo(body.px(0.5), body.py(0.2))
                    c.moveTo(body.px(0.22), body.py(0.25)); c.lineTo(body.px(0.78), body.py(0.25))
                    c.moveTo(body.px(0.22), body.py(0.25)); c.lineTo(body.px(0.1), body.py(0.56))
                    c.moveTo(body.px(0.78), body.py(0.25)); c.lineTo(body.px(0.9), body.py(0.56))
                    c.moveTo(body.px(0.38), body.py(0.25)); c.lineTo(body.px(0.4), body.py(0.6))
                    c.moveTo(body.px(0.62), body.py(0.25)); c.lineTo(body.px(0.6), body.py(0.6))
                    c.moveTo(body.px(0.4), body.py(0.6)); c.lineTo(body.px(0.38), body.py(0.95))
                    c.moveTo(body.px(0.6), body.py(0.6)); c.lineTo(body.px(0.62), body.py(0.95))
                    c.stroke()
                }
            }

            Zone { host: page; slot: 2; x: body.px(0.5) - width / 2; y: body.py(0.2) - height / 2 }
            Zone { host: page; slot: 0; x: body.px(0.5) - width / 2; y: body.py(0.38) - height / 2 }
            Zone { host: page; slot: 1; x: body.px(0.1) - width / 2; y: body.py(0.56) - height / 2 }
            Zone { host: page; slot: 1; x: body.px(0.9) - width / 2; y: body.py(0.56) - height / 2 }

            // Names: beside the neck and chest, under the hands.
            Repeater {
                model: [
                    { slot: 2, u: 0.5, v: 0.2, beside: true },
                    { slot: 0, u: 0.5, v: 0.38, beside: true },
                    { slot: 1, u: 0.1, v: 0.56, beside: false },
                    { slot: 1, u: 0.9, v: 0.56, beside: false }
                ]
                delegate: QQC2.Label {
                    textFormat: Text.PlainText
                    required property var modelData
                    readonly property var info: page.bands[modelData.slot]
                    x: modelData.beside ? body.px(modelData.u) + KanteStyle.unit(36) : body.px(modelData.u) - width / 2
                    y: modelData.beside ? body.py(modelData.v) - height / 2 : body.py(modelData.v) + KanteStyle.unit(32)
                    text: info.zone + " · " + info.band
                    color: KanteStyle.strongTextColor
                    font: KanteStyle.smallFont
                    // A ground: the body's lines pass behind the name.
                    padding: KanteStyle.unit(3)
                    background: Rectangle { color: KanteStyle.backgroundColor }
                }
            }

            KanteBrackets { anchors.fill: parent; active: body.activeFocus }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredWidth: 1
            Layout.alignment: Qt.AlignVCenter
            spacing: KanteStyle.unit(12)

            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: page.preview
                    ? page.t("Vorschau: kein Gerät verbunden. Du siehst die Musik, spürst sie nicht.",
                             "Preview: no device connected. You see the music, you do not feel it.")
                    : page.t("Gerät verbunden: ", "Device connected: ") + page.devices.map(function (d) { return d.name }).join(", ")
                color: KanteStyle.strongTextColor
                font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 1.1)
                wrapMode: Text.WordWrap
            }

            Meter { host: page; slot: 0 }
            Meter { host: page; slot: 1 }
            Meter { host: page; slot: 2 }

            KanteSectionLabel { text: page.t("Das Gerät folgt", "The device follows") }
            KanteSegmented {
                enabled: false
                model: [page.t("Pegel", "Level"), page.t("Tiefen", "Lows"), page.t("Takt", "Beat")]
                currentIndex: page.followIds.indexOf(page.follow)
                Accessible.name: page.t("Dem folgt das Gerät: ", "What the device follows: ") + page.followText()
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: page.t("Eingestellt: ", "Set: ") + page.followText()
                    + page.t(". Hier nur Anzeige.", ". Shown here only.")
                color: KanteStyle.mutedTextColor
                font: KanteStyle.smallFont
                wrapMode: Text.WordWrap
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: KanteStyle.unit(12)
                KanteButton {
                    text: page.t("Verbinden", "Connect")
                    enabled: page.app && page.app.ready
                    onClicked: page.app.connectHaptik()
                }
                KanteButton {
                    visible: page.song === null && page.onAir === null
                    text: page.t("Lied starten", "Start a song")
                    enabled: page.app && page.app.ready
                    onClicked: page.startSong()
                }
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                visible: text !== ""
                text: page.startText()
                color: KanteStyle.mutedTextColor
                font: KanteStyle.smallFont
                wrapMode: Text.WordWrap
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: page.haptikText()
                color: KanteStyle.mutedTextColor
                font: KanteStyle.smallFont
                wrapMode: Text.WordWrap
            }

            KanteLegend {
                Layout.fillWidth: true
                model: [
                    { color: page.bands[0].color, text: page.t("Tiefen: Brust", "Lows: chest") },
                    { color: page.bands[1].color, text: page.t("Mitten: Hände", "Mids: hands") },
                    { color: page.bands[2].color, text: page.t("Höhen: Nacken", "Highs: neck") },
                    { color: KanteStyle.strongTextColor, marker: "ring", text: page.t("Ringe: Stärke des Bandes, Blitz: Takt", "rings: strength of the band, flash: beat") }
                ]
            }
        }
    }
}
