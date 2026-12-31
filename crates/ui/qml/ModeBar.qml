import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "commands.js" as Commands
import "radio.js" as Radio
import "volume.js" as Volume

// The bar over a mode: the way back to the player, to every other mode and to the settings,
// and what every mode can do (pause, volume, its idea). It lies over the whole page and is
// there only when asked for:
//
//   [< Player] [Mode]  Song …      [play] [mute ──o──] [The idea] [gear]
//
//   opens a page ──▶ shown 3 s ──▶ gone ◀── 2.5 s ── pointer near the edge, Esc, F10
//   stays: pointer or focus on it, one of its popups open. Gone while a button is held.
//   A mode played by the pointer (`page.byPointer`): only at the very edge.
Item {
    id: bar

    enum Policy {
        Auto,
        Hidden,
        Pinned
    }
    /** The edge it comes from: Qt.TopEdge or Qt.BottomEdge. */
    readonly property int edge: Qt.TopEdge

    /** The ModePage. */
    required property var page
    readonly property var window: page.window
    // A window that cannot switch pages (a mode's test) gets no bar.
    readonly property bool able: !!window && !!window.openMode
    readonly property int policy: able && window.bars !== undefined ? window.bars : ModeBar.Policy.Auto

    property int openMs: 3000
    property int lingerMs: 2500
    // A press that ends sooner and near where it began is a tap, else a drag or a hold.
    readonly property int tapMs: 400
    // So near the edge the pointer asks for the bar.
    readonly property real edgeReach: KanteStyle.unit(page.byPointer ? 6 : 48)

    /** A mouse button is held on the mode. */
    property bool held: false
    readonly property bool stays: pointed.hovered || strip.activeFocus || list.visible || headphones.open
        || page.telling || volume.held
    readonly property bool shown: policy === ModeBar.Policy.Pinned || (!held && (timer.running || stays))
    /** The height it takes from the page's top; 0 while gone. */
    readonly property real covered: shown && visible && edge === Qt.TopEdge ? strip.height : 0
    /** The height it takes when it is there. */
    readonly property real room: edge === Qt.TopEdge ? strip.height : 0

    readonly property string self: "jetzt"
    // Under the mode's ambience, with music waiting, "play" means that music.
    readonly property bool ambient: !!page.status.ambience
    readonly property bool waiting: ambient && (!!page.status.airWaits
        || typeof JSON.parse(page.app.queue).waits === "number")
    readonly property real backFadeS: 1.5
    // Paused, or an internet radio that gave up: "play" tries it again.
    readonly property bool stopped: page.paused || (!!page.onAir && page.onAir.state === "failed")
    function playOrPause() {
        if (waiting) {
            page.app.toQueue(backFadeS)
            page.app.resume()
            return
        }
        stopped ? page.app.resume() : page.app.pause()
    }
    readonly property var others: able ? window.modes.filter(function (mode) { return mode.id !== bar.self }) : []

    anchors.fill: parent
    z: 100
    visible: able && policy !== ModeBar.Policy.Hidden

    function t(de, en) { return Lang.t(de, en) }
    function wake(ms) {
        timer.interval = ms
        timer.restart()
    }
    onStaysChanged: {
        if (!stays) {
            wake(lingerMs)
        }
    }
    Timer { id: timer }

    // ---- the keys of the mode ---------------------------------------------------------

    // Where the keys were in the mode: they go back there after the bar was used.
    property Item kept: null
    readonly property Item focused: bar.Window.activeFocusItem
    onFocusedChanged: {
        if (within(focused, page) && !within(focused, bar)) {
            kept = focused
        }
    }
    function within(item, outer) {
        for (var i = item; i; i = i.parent) {
            if (i === outer) {
                return true
            }
        }
        return false
    }
    function restore() {
        if (kept && kept.visible && kept.enabled) {
            kept.forceActiveFocus()
            return
        }
        page.forceActiveFocus()
    }
    // After a button was used by keyboard; a click never took the focus.
    function release() {
        if (strip.activeFocus) {
            restore()
        }
    }

    // A page comes up, the first time or again from the settings.
    function greet() {
        if (!within(focused, page)) {
            restore()
        }
        wake(openMs)
    }
    Component.onCompleted: wake(openMs)
    Connections {
        target: bar.page
        function onIsCurrentPageChanged() {
            if (bar.page.isCurrentPage) {
                Qt.callLater(bar.greet)
            }
        }
    }

    function toKeys() {
        wake(lingerMs)
        back.forceActiveFocus(Qt.TabFocusReason)
    }

    // A key the mode did not take. Only Esc counts: it brings the bar with the focus on
    // "back"; there again it goes back (`strip`).
    function keyPressed(event) {
        if (!visible || event.accepted || event.key !== Qt.Key_Escape) {
            return
        }
        event.accepted = true
        if (event.isAutoRepeat) {
            return
        }
        toKeys()
    }

    // The window's keys, as in the player.
    component Key: Shortcut {
        enabled: bar.able && bar.page.isCurrentPage
        autoRepeat: false
    }
    Key { sequence: Commands.keys("skip", "en"); onActivated: bar.page.app.skip() }
    Key { sequence: Commands.keys("back", "en"); onActivated: bar.page.app.back() }
    Key { sequence: Commands.keys("louder", "en"); autoRepeat: true; onActivated: Volume.nudge(bar.page.app, Volume.STEP) }
    Key { sequence: Commands.keys("quieter", "en"); autoRepeat: true; onActivated: Volume.nudge(bar.page.app, -Volume.STEP) }
    // Also where Esc is the mode's own.
    Key { sequence: "F10"; onActivated: bar.toKeys() }
    Key { sequence: Commands.keys("settings", "en"); onActivated: bar.window.openSettings() }

    // Opening a mode removes this page: not from within its own handler.
    function leaveFor(id) { Qt.callLater(window.openMode, id) }

    // ---- the pointer on the mode ------------------------------------------------------

    // Whether the pointer or a finger at `at` asks for the bar.
    function asked(at) {
        var fromEdge = edge === Qt.TopEdge ? at.y : height - at.y
        return fromEdge <= edgeReach
    }

    property point lastAt: Qt.point(-1, -1)
    function moved(at) {
        if (at.x === lastAt.x && at.y === lastAt.y) {
            // A resting pointer is told again while things move under it.
            return
        }
        lastAt = at
        if (asked(at)) {
            wake(lingerMs)
        }
    }

    // A passive grab: the mode gets the press as if this were not here. Presses on the strip
    // end there and do not come this far.
    PointHandler {
        id: press
        acceptedButtons: Qt.AllButtons
        property point from
        property point to
        property real since: 0
        onPointChanged: {
            if (active) {
                to = point.position
            }
        }
        onActiveChanged: {
            if (active) {
                bar.release()
                from = to = point.position
                since = Date.now()
                bar.held = true
                return
            }
            var tap = Date.now() - since < bar.tapMs
                && Math.hypot(to.x - from.x, to.y - from.y) < Qt.styleHints.startDragDistance
            bar.held = false
            if (tap && bar.asked(to)) {
                bar.wake(bar.lingerMs)
            } else {
                timer.stop()
            }
        }
    }

    // ---- the strip ----------------------------------------------------------------------

    // Words or only icons: the song's title goes first, then the names of the buttons.
    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(8)
        readonly property real gap: KanteStyle.unit(4)
        readonly property real button: KanteStyle.heightMedium
        readonly property real slider: KanteStyle.unit(150)
        readonly property real leastSlider: KanteStyle.unit(64)
        readonly property real leastTitle: KanteStyle.unit(80)
        readonly property real wordRoom: KanteStyle.unit(20)
        readonly property real popupWidth: KanteStyle.unit(700)
        // Six buttons and the volume, without any words.
        readonly property real bare: 6 * button + leastSlider + button + 7 * gap + 2 * margin
        readonly property real modeWord: modeWords.width + wordRoom
        readonly property real otherWords: playerWords.width + ideaWords.width + 2 * wordRoom
    }
    TextMetrics { id: modeWords; text: bar.page.title }
    TextMetrics { id: playerWords; text: back.text }
    TextMetrics { id: ideaWords; text: idea.text }
    readonly property bool modeNamed: width >= sizes.bare + sizes.modeWord
    readonly property bool allNamed: width >= sizes.bare + sizes.modeWord + sizes.otherWords
    readonly property bool titled: width >= sizes.bare + sizes.modeWord + sizes.otherWords + sizes.leastTitle

    component Part: KanteToolButton {
        property bool named: false
        display: named ? QQC2.AbstractButton.TextBesideIcon : QQC2.AbstractButton.IconOnly
        // A click leaves the keys with the mode.
        focusPolicy: Qt.TabFocus
        Accessible.name: text
        QQC2.ToolTip.text: text
        QQC2.ToolTip.visible: hovered && !named
    }

    FocusScope {
        id: strip
        objectName: "barStrip"
        readonly property bool atTop: bar.edge === Qt.TopEdge
        readonly property bool slides: KanteStyle.active ? KanteStyle.animate : Kirigami.Units.longDuration > 0

        width: parent.width
        height: parts.implicitHeight + 2 * sizes.margin
        y: atTop ? (bar.shown ? 0 : -height) : bar.height - (bar.shown ? height : 0)
        visible: !bar.held && (bar.shown || slide.running)
        // Before the mode, which may use Esc itself.
        Keys.onEscapePressed: function (event) {
            if (!event.isAutoRepeat) {
                bar.leaveFor(bar.self)
            }
        }
        // Never takes a click while it leaves.
        enabled: bar.shown
        Behavior on y {
            enabled: strip.slides
            NumberAnimation { id: slide; duration: Kirigami.Units.longDuration }
        }

        Rectangle {
            anchors.fill: parent
            color: KanteStyle.dialogColor
            Rectangle {
                width: parent.width
                height: 1
                y: strip.atTop ? parent.height - height : 0
                color: KanteStyle.frameColor
            }
        }
        // Nothing falls through to the mode.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            hoverEnabled: true
            onWheel: function (wheel) { wheel.accepted = true }
        }
        HoverHandler { id: pointed }

        RowLayout {
            id: parts
            anchors { fill: parent; margins: sizes.margin }
            spacing: sizes.gap

            Part {
                id: back
                objectName: "barPlayer"
                named: bar.allNamed
                icon.name: "go-previous"
                text: "Player"
                onClicked: bar.leaveFor(bar.self)
            }
            Part {
                id: modes
                objectName: "barModes"
                named: bar.modeNamed
                icon.name: "view-grid"
                text: bar.page.title
                Accessible.name: bar.t("Modus wechseln, offen: ", "Change mode, open: ") + bar.page.title
                onClicked: list.openBelow()
            }
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true
                QQC2.Label {
                    objectName: "barSong"
                    anchors { fill: parent; leftMargin: sizes.margin; rightMargin: sizes.margin }
                    visible: bar.titled && text !== ""
                    text: bar.page.onAir ? Radio.title(bar.page.onAir) + (bar.page.onAir.title ? " · " + bar.page.onAir.name : "")
                        : bar.page.song ? bar.page.song.title + " · " + bar.page.song.artist : ""
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    verticalAlignment: Text.AlignVCenter
                    color: KanteStyle.mutedTextColor
                }
            }
            HeadphoneButton {
                id: headphones
                app: bar.page.app
                status: bar.page.status
                focusPolicy: Qt.TabFocus
                onSetUp: bar.window.openSettings("headphones")
            }
            Part {
                objectName: "barPlay"
                readonly property bool play: bar.stopped || bar.waiting
                icon.name: play ? "media-playback-start" : "media-playback-pause"
                text: play ? bar.t("Weiter", "Play") : "Pause"
                enabled: bar.page.song !== null || bar.page.onAir !== null || bar.ambient
                onClicked: {
                    bar.playOrPause()
                    bar.release()
                }
            }
            VolumeRow {
                id: volume
                app: bar.page.app
                partsFocus: Qt.TabFocus
                // Gives way in a narrow window: without filling it would keep its width.
                Layout.fillWidth: true
                Layout.preferredWidth: sizes.slider
                Layout.minimumWidth: sizes.leastSlider
                Layout.maximumWidth: sizes.slider
                onMuteUsed: bar.release()
            }
            Part {
                id: idea
                objectName: "barIdea"
                named: bar.allNamed
                icon.name: "help-about"
                text: bar.t("Gedanke", "The idea")
                onClicked: bar.page.tellThought()
            }
            Part {
                objectName: "barSettings"
                icon.name: "settings-configure"
                text: bar.t("Einstellungen", "Settings") + " (" + Commands.keys("settings", Lang.t("de", "en")) + ")"
                onClicked: bar.window.openSettings()
            }
        }
    }

    // Every mode, the open one marked; the player has its own button.
    KantePopover {
        id: list
        objectName: "barList"
        modal: true
        dim: false
        onOpened: tab.enter()

        // Clear of the strip, not only of its button.
        function openBelow() {
            openAt(modes)
            if (strip.atTop) {
                y += sizes.margin
            }
        }
        onClosed: Qt.callLater(bar.restore)

        ModesTab {
            id: tab
            width: Math.min(sizes.popupWidth, bar.width - 4 * sizes.margin - list.leftPadding - list.rightPadding)
            height: Math.min(contentHeight, bar.height - strip.height - 4 * sizes.margin - list.topPadding - list.bottomPadding)
            modes: bar.others
            current: bar.window && bar.window.mode !== undefined ? bar.window.mode : ""
            // The arrows move through the list, and the keys with them.
            onCurrentIndexChanged: {
                if (list.opened && currentItem) {
                    currentItem.forceActiveFocus(Qt.TabFocusReason)
                }
            }
            onPicked: function (id) {
                list.close()
                if (id !== current) {
                    bar.leaveFor(id)
                }
            }

            function enter() {
                var at = tab.modes.map(function (mode) { return mode.id }).indexOf(current)
                currentIndex = Math.max(0, at)
                positionViewAtIndex(currentIndex, GridView.Contain)
                forceLayout()
                if (currentItem) {
                    currentItem.forceActiveFocus()
                }
            }
        }
    }
}
