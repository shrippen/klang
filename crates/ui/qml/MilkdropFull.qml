import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import QtQuick.Templates as T
import Kante
import "comingqueue.js" as Coming
import "commands.js" as Commands
import "radio.js" as Radio
import "volume.js" as Volume

// Milkdrop alone on a whole screen. Over the picture, on a move or a key, what plays and the
// buttons, for a moment; what plays also as a new song or title comes.
//
//   ┌ Title ──────────────────────────┐
//   │ Artist                          │
//   │             picture             │
//   │   ◀◀ ▮▮ ▶▶     ◀ ▶ ⚲ ★ ⛶ name  │
//   └─────────────────────────────────┘
FocusScope {
    id: full

    /** The KlangApp object. */
    property var app
    /** MilkdropState. */
    property var milk

    /** How long the buttons stay after a move or a key, and the title of a new song. */
    property int restMs: 3000
    property int titleMs: 6000

    readonly property var status: app ? JSON.parse(app.status) : ({})
    readonly property var heard: Coming.heard(status, app ? JSON.parse(app.queue) : ({}))
    readonly property var air: heard.air
    readonly property var song: heard.song
    readonly property var named: air ? Radio.line(air) : song
    /** Changes with every new song or title. */
    readonly property string naming: named ? named.title + "\n" + (named.artist || "") : ""

    readonly property bool awake: resting.running
    readonly property bool titled: awake || naming !== "" && telling.running

    function wake() {
        resting.restart()
    }
    function leave() {
        milk.askFull()
    }

    onNamingChanged: telling.restart()
    Component.onCompleted: telling.restart()

    Timer {
        id: resting
        interval: full.restMs
        // not with `awake`, which a restart turns off for a moment
        onTriggered: idle.forceActiveFocus()
    }
    Timer {
        id: telling
        interval: full.titleMs
    }

    KanteScope { target: full }

    Rectangle {
        anchors.fill: parent
        color: "black"
    }
    MilkdropDisplay {
        objectName: "milkdropDisplay"
        anchors.fill: parent
        app: full.app
        milk: full.milk
        role: MilkdropDisplay.Role.Full
        live: full.heard.running
        songId: full.heard.sounding && full.song ? full.song.id : ""
        position: full.heard.position
        art: full.air ? full.air.cover : full.song ? full.song.cover || null : null
        air: full.air
    }

    HoverHandler {
        id: pointer
        objectName: "fullPointer"
        cursorShape: full.awake ? Qt.ArrowCursor : Qt.BlankCursor
        // a window that opens under the pointer hears of it without a move
        property point last
        onPointChanged: {
            var at = point.position
            if (hovered && (at.x !== last.x || at.y !== last.y)) {
                full.wake()
                last = at
            }
        }
    }

    focus: true
    // Holds the keys while the buttons are gone: a clicked one would keep them.
    Item {
        id: idle
        focus: true
    }
    // What no button and no shortcut took.
    Keys.onPressed: function (event) {
        full.wake()
        event.accepted = false
    }
    // A focused button keeps its keys from the handler above: hear them at the button.
    readonly property var focused: Window.activeFocusItem
    onFocusedChanged: {
        if (focused instanceof T.AbstractButton) {
            wake()
        }
    }
    Connections {
        target: full.focused instanceof T.AbstractButton ? full.focused : null
        function onPressed() { full.wake() }
        function onClicked() { full.wake() }
    }

    component Key: Shortcut {
        autoRepeat: false
        onActivated: full.wake()
    }
    Shortcut { sequences: ["Escape", "F11"]; autoRepeat: false; onActivated: full.leave() }
    Key {
        sequence: Commands.keys("toggle", "en")
        enabled: !(full.Window.activeFocusItem instanceof T.AbstractButton)
        onActivated: Commands.playPause(full.app, full.heard.running)
    }
    Key { sequence: Commands.keys("skip", "en"); enabled: !full.air; onActivated: full.app.skip() }
    Key { sequence: Commands.keys("back", "en"); enabled: !full.air; onActivated: full.app.back() }
    Key { sequence: Commands.keys("louder", "en"); autoRepeat: true; onActivated: Volume.nudge(full.app, Volume.STEP) }
    Key { sequence: Commands.keys("quieter", "en"); autoRepeat: true; onActivated: Volume.nudge(full.app, -Volume.STEP) }

    // Readable on any picture.
    component Ground: Rectangle {
        color: KanteStyle.dialogColor
        opacity: 0.85
        border.width: KanteStyle.borderWidth
        border.color: KanteStyle.frameColor
    }
    // Gone once faded, so nothing unseen takes the pointer.
    component Veil: Item {
        property bool shown: false
        opacity: shown ? 1 : 0
        visible: opacity > 0
        Behavior on opacity {
            NumberAnimation { duration: KanteStyle.motion ? 200 : 0 }
        }
    }

    Veil {
        objectName: "fullTitle"
        shown: full.titled
        x: KanteStyle.unit(24)
        y: KanteStyle.unit(24)
        width: Math.min(words.implicitWidth + 2 * KanteStyle.unit(12), full.width - 2 * x)
        height: words.implicitHeight + 2 * KanteStyle.unit(10)

        Ground { anchors.fill: parent }
        ColumnLayout {
            id: words
            anchors.fill: parent
            anchors.margins: KanteStyle.unit(10)
            anchors.leftMargin: KanteStyle.unit(12)
            anchors.rightMargin: KanteStyle.unit(12)
            spacing: 0

            QQC2.Label {
                objectName: "fullName"
                Layout.fillWidth: true
                elide: Text.ElideRight
                textFormat: Text.PlainText
                font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 1.4)
                color: KanteStyle.strongTextColor
                text: full.named ? full.named.title : ""
            }
            QQC2.Label {
                Layout.fillWidth: true
                visible: text !== ""
                elide: Text.ElideRight
                textFormat: Text.PlainText
                color: KanteStyle.textColor
                text: full.named ? full.named.artist || "" : ""
            }
        }
    }

    Veil {
        objectName: "fullKeys"
        shown: full.awake
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: KanteStyle.unit(24)
        width: keys.implicitWidth
        height: keys.implicitHeight

        // A miss between the buttons does not reach the picture, where two of them leave.
        MouseArea { anchors.fill: parent }
        // A click without a move: the buttons must not leave from under it.
        PointHandler {
            onActiveChanged: {
                if (active) {
                    full.wake()
                }
            }
        }

        RowLayout {
            id: keys
            spacing: KanteStyle.unit(16)

            Item {
                implicitWidth: transport.implicitWidth + 2 * KanteStyle.unit(8)
                implicitHeight: transport.implicitHeight
                Ground { anchors.fill: parent }
                Controls {
                    id: transport
                    anchors.centerIn: parent
                    app: full.app
                    running: full.heard.running
                    live: full.air !== null
                }
            }
            MilkdropBar {
                milk: full.milk
                offers: MilkdropBar.Screen.Leave
                pointed: true
                name: full.milk.leader && full.milk.leader.stage ? full.milk.leader.stage.presetName : ""
                Layout.maximumWidth: full.width / 2
            }
        }
    }
}
