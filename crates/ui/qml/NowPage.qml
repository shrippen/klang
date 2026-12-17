import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "comingqueue.js" as Coming

// The everyday player: one narrow card that scrolls. On top the cover and the controls, below
// them what comes next, at the end a few albums to put on.
//
//   ┌ cover ┐
//   title, artist
//   ──●────────
//   |◀  ▶  ▶|
//   Next: rows (drag, jump, remove)
//   Put on an album: 2 × 3 covers
Kirigami.Page {
    id: page

    /** The KlangApp object. */
    property var app
    property var window

    readonly property var status: app ? JSON.parse(app.status) : ({})
    readonly property var queue: app ? JSON.parse(app.queue) : ({})
    readonly property var settings: app ? JSON.parse(app.settings) : ({})

    readonly property var entry: Coming.current(queue)
    /** A mode's voices still sing over the queue: it waits under them. */
    readonly property bool scene: !!status.song && typeof queue.waits === "number"
    /** The song that plays, or the one the silent queue waits at. */
    readonly property var song: sounding ? status.song : (entry ? entry.song : null)
    readonly property bool sounding: !!status.song && !scene
    readonly property bool running: sounding && status.paused !== true
    readonly property real position: sounding ? status.position || 0 : queue.waits || 0
    readonly property real length: sounding && status.length ? status.length : (song ? song.duration || 0 : 0)
    readonly property var coming: Coming.coming(queue)
    readonly property real comingSeconds: coming.reduce(function (sum, e) { return sum + (e.song.duration || 0) }, 0)

    function t(de, en) { return Lang.t(de, en) }

    function toggle() {
        if (running) {
            app.pause()
            return
        }
        app.resume()
    }

    // "12 songs, until 14:47": the clock time only while it runs towards it.
    function comingText() {
        var count = coming.length === 1 ? t("1 Song", "1 song") : t("%1 Songs", "%1 songs").arg(coming.length)
        if (!running) {
            return count
        }
        var end = new Date(Date.now() + (length - position + comingSeconds) * 1000)
        return count + t(", bis ", ", until ") + Qt.formatTime(end, "hh:mm")
    }

    // Opened over a mode's voices: they fade out, then the queue goes on where it waits, unless
    // the person had paused. (The queue is the main window's; a mode may have set it aside.)
    readonly property real fadeBackS: 1.5
    Timer {
        id: fadeBack
        interval: page.fadeBackS * 1000
        onTriggered: page.app.resume()
    }
    Component.onCompleted: {
        if (!scene) {
            return
        }
        var paused = status.paused === true
        app.scene("[]", fadeBackS)
        if (!paused) {
            fadeBack.start()
        }
    }

    // The app tells status and queue only ten times a second: what the hand has just done stays
    // until its answer must be in.
    component Settle: Timer { interval: 300 }

    // Rows move under the hand while one is dragged; the queue's own word comes after.
    property bool dragging: false
    Settle {
        id: rowsSettle
        onTriggered: page.refresh()
    }
    function refresh() {
        if (!dragging && !rowsSettle.running) {
            Coming.sync(rows, coming)
        }
    }
    onComingChanged: refresh()
    onDraggingChanged: rowsSettle.restart()

    // One step of a drag, or of the arrow keys on the handle.
    function moveRow(from, to) {
        rowsSettle.restart()
        rows.move(from, to, 1)
        var after = to + 1 < rows.count ? rows.get(to + 1).key : -1
        app.queueMove(rows.get(to).key, after)
    }

    // With the first song the cover comes in above what was the top: show it. Only then, the
    // place in the list is the person's.
    property bool topDue: true
    readonly property bool empty: song === null
    onEmptyChanged: topDue = true
    function showTop() {
        if (topDue) {
            list.positionViewAtBeginning()
            topDue = list.contentHeight <= 0
        }
    }

    title: t("Jetzt", "Now playing")
    padding: 0
    globalToolBarStyle: Kirigami.ApplicationHeaderStyle.ToolBar
    background: Rectangle { color: KanteStyle.backgroundColor }
    KanteScope { target: page }

    actions: [
        VolumeAction {
            app: page.app
            settings: page.settings
        }
    ]

    QtObject {
        id: sizes
        readonly property real cardWidth: KanteStyle.unit(420)
        readonly property real margin: KanteStyle.unit(20)
        readonly property int coverPixels: 600
        readonly property int albums: 6
        readonly property int albumColumns: 3
        // How much of the cover's colour the card takes on; text stays readable on white ones.
        readonly property real tint: 0.16
        // How far an arrow key goes in the song.
        readonly property real keySeconds: 5
    }

    ListModel { id: rows }

    // The card takes on some of the cover's colour.
    property bool coloured: false
    function takeColour(cover) {
        coloured = cover.shown
        if (cover.shown) {
            colors.source = cover
            colors.update()
        }
    }
    Kirigami.ImageColors { id: colors }

    // The card lies still behind the list.
    KantePolygon {
        id: card
        anchors { top: parent.top; bottom: parent.bottom; horizontalCenter: parent.horizontalCenter }
        anchors.margins: KanteStyle.unit(12)
        width: Math.min(parent.width - KanteStyle.unit(24), sizes.cardWidth)
        cutTopRight: KanteStyle.chamfer * 2
        fillColor: page.coloured ? Qt.tint(KanteStyle.cardColor, Qt.alpha(colors.average, sizes.tint)) : KanteStyle.cardColor
        Behavior on fillColor { ColorAnimation { duration: Kirigami.Units.longDuration } }
    }

    ListView {
        id: list
        objectName: "coming"
        anchors { fill: card; topMargin: KanteStyle.unit(16); bottomMargin: KanteStyle.unit(8) }
        QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
        clip: true
        model: rows
        Kirigami.WheelHandler {
            id: wheelHandler
            target: list
        }
        leftMargin: sizes.margin
        rightMargin: sizes.margin
        readonly property real inner: width - leftMargin - rightMargin

        header: Item {
            width: list.inner
            height: top.implicitHeight + KanteStyle.unit(8)
            onHeightChanged: Qt.callLater(page.showTop)

            ColumnLayout {
                id: top
                width: parent.width
                spacing: KanteStyle.unit(10)

                Cover {
                    id: cover
                    objectName: "cover"
                    visible: page.song !== null
                    Layout.fillWidth: true
                    Layout.preferredHeight: width
                    app: page.app
                    art: page.song ? page.song.cover || null : null
                    pixels: sizes.coverPixels
                    cut: KanteStyle.chamfer * 2
                    onShownChanged: page.takeColour(cover)
                    onUrlChanged: page.takeColour(cover)
                }
                NowLine {
                    visible: page.song !== null
                    Layout.fillWidth: true
                    status: ({ song: page.song })
                }
                Seek {
                    visible: page.song !== null
                    Layout.fillWidth: true
                }
                Controls {
                    visible: page.song !== null
                    Layout.alignment: Qt.AlignHCenter
                }
                KanteEmptyState {
                    visible: page.song === null
                    Layout.fillWidth: true
                    title: page.t("Nichts aufgelegt", "Nothing on")
                    text: page.t("Leg unten ein Album auf oder öffne einen Modus im Menü.",
                                 "Put on an album below, or open a mode from the menu.")
                }
                RowLayout {
                    visible: rows.count > 0
                    Layout.fillWidth: true
                    Layout.topMargin: KanteStyle.unit(8)
                    KanteSectionLabel {
                        Layout.fillWidth: true
                        text: page.t("Als Nächstes", "Next")
                    }
                    QQC2.Label {
                        objectName: "comingText"
                        text: page.comingText()
                        font: KanteStyle.labelFont()
                        color: KanteStyle.mutedTextColor
                    }
                    KanteToolButton {
                        objectName: "clear"
                        display: QQC2.AbstractButton.IconOnly
                        icon.name: "edit-clear-all"
                        text: page.t("Warteschlange leeren", "Clear the queue")
                        QQC2.ToolTip.text: text
                        QQC2.ToolTip.visible: hovered
                        onClicked: page.app.queueClear()
                    }
                }
            }
        }

        // [handle][song: a tap jumps to it][take out]. The buttons stand beside the
        // KanteListRow: inside it a press on them is a tap on the row as well. The drag
        // handle needs what it drags as a child of the delegate.
        delegate: Item {
            id: slot
            width: list.inner
            height: row.implicitHeight

            readonly property int key: model.key

            RowLayout {
                id: row
                width: slot.width
                spacing: 0

                Kirigami.ListItemDragHandle {
                    objectName: "handle"
                    implicitWidth: Kirigami.Units.iconSizes.medium
                    text: page.t("Verschieben", "Move")
                    listItem: row
                    listView: list
                    onMoveRequested: function (from, to) { page.moveRow(from, to) }
                    onDragActiveChanged: page.dragging = dragActive
                }
                KanteListRow {
                    objectName: "song"
                    Layout.fillWidth: true
                    text: model.title
                    subtitle: model.broken ? page.t("Nicht abspielbar", "Cannot be played") : model.artist
                    meta: Coming.clock(model.duration)
                    rule: false
                    opacity: model.broken ? KanteStyle.dimOpacity : 1
                    onClicked: page.app.jump(slot.key)
                }
                KanteToolButton {
                    objectName: "remove"
                    display: QQC2.AbstractButton.IconOnly
                    icon.name: "list-remove"
                    text: page.t("Aus der Warteschlange nehmen", "Take out of the queue")
                    QQC2.ToolTip.text: text
                    QQC2.ToolTip.visible: hovered
                    onClicked: page.app.queueRemove(slot.key)
                }
            }
        }

        footer: Item {
            width: list.inner
            height: shelf.implicitHeight + KanteStyle.unit(24)

            Albums {
                id: shelf
                y: KanteStyle.unit(12)
                width: parent.width
            }
        }
    }

    component Seek: ColumnLayout {
        spacing: 0
        QQC2.Slider {
            id: slider
            objectName: "seek"
            Layout.fillWidth: true
            from: 0
            to: Math.max(1, page.length)
            enabled: page.sounding
            Accessible.name: page.t("Stelle im Song", "Place in the song")
            KanteSliderSkin { control: slider }

            function go(seconds) {
                value = Math.max(from, Math.min(to, seconds))
                settle.restart()
                page.app.seek(value)
            }

            // Follows the song, except while a hand is on it; the song follows on release.
            Settle { id: settle }
            Binding on value {
                when: !slider.pressed && !settle.running
                value: page.position
                restoreMode: Binding.RestoreNone
            }
            onPressedChanged: {
                if (!pressed) {
                    go(value)
                }
            }
            Keys.onLeftPressed: go(value - sizes.keySeconds)
            Keys.onRightPressed: go(value + sizes.keySeconds)

            // The wheel scrolls the page, over the slider too. Plasma's style takes it in the
            // slider's background, whatever `wheelEnabled` says: it is caught above that.
            wheelEnabled: false
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.NoButton
                onWheel: function (wheel) {
                    var notches = wheel.angleDelta.y / 120
                    var pixels = wheel.pixelDelta.y || notches * wheelHandler.verticalStepSize
                    if (pixels > 0) {
                        wheelHandler.scrollUp(pixels)
                    } else if (pixels < 0) {
                        wheelHandler.scrollDown(-pixels)
                    }
                }
            }
        }
        RowLayout {
            Layout.fillWidth: true
            QQC2.Label {
                objectName: "position"
                text: Coming.clock(slider.pressed ? slider.value : page.position)
                font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize, false)
                color: KanteStyle.mutedTextColor
            }
            Item { Layout.fillWidth: true }
            QQC2.Label {
                text: Coming.clock(page.length)
                font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize, false)
                color: KanteStyle.mutedTextColor
            }
        }
    }

    component Control: KanteToolButton {
        display: QQC2.AbstractButton.IconOnly
        icon.width: Kirigami.Units.iconSizes.medium
        icon.height: Kirigami.Units.iconSizes.medium
        implicitWidth: KanteStyle.heightLarge
        implicitHeight: KanteStyle.heightLarge
        QQC2.ToolTip.text: text
        QQC2.ToolTip.visible: hovered
    }

    component Controls: RowLayout {
        spacing: KanteStyle.unit(16)
        // Along time, not along the reading direction.
        LayoutMirroring.enabled: false
        Control {
            objectName: "back"
            icon.name: "media-skip-backward"
            text: page.t("Zurück", "Back")
            onClicked: page.app.back()
        }
        Control {
            objectName: "play"
            icon.name: page.running ? "media-playback-pause" : "media-playback-start"
            text: page.running ? page.t("Pause", "Pause") : page.t("Abspielen", "Play")
            onClicked: page.toggle()
        }
        Control {
            objectName: "skip"
            icon.name: "media-skip-forward"
            text: page.t("Nächster Song", "Next song")
            onClicked: page.app.skip()
        }
    }

    // A few albums at random, until search and library have their own pages.
    component Albums: ColumnLayout {
        id: albums
        property var found: []
        spacing: KanteStyle.unit(10)

        function load() { shelfLoad.request = page.app.loadShelf("random", sizes.albums) }
        Component.onCompleted: load()

        RowLayout {
            Layout.fillWidth: true
            KanteSectionLabel {
                Layout.fillWidth: true
                text: page.t("Album auflegen", "Put on an album")
            }
            KanteToolButton {
                objectName: "others"
                display: QQC2.AbstractButton.IconOnly
                icon.name: "view-refresh"
                enabled: !shelfLoad.running
                text: page.t("Andere Alben", "Other albums")
                QQC2.ToolTip.text: text
                QQC2.ToolTip.visible: hovered
                onClicked: albums.load()
            }
        }
        Item {
            Layout.fillWidth: true
            Layout.preferredHeight: shelfLoad.implicitHeight
            // Not its `visible`: inside a hidden item that stays false.
            visible: shelfLoad.shown !== "ok" && shelfLoad.shown !== "idle"
            LoadState {
                id: shelfLoad
                app: page.app
                emptyTitle: page.t("Keine Alben", "No albums")
                emptyText: page.t("Navidrome kennt noch keine.", "Navidrome knows none yet.")
                onFinished: function (kind, outcome) {
                    albums.found = outcome === "ok" ? JSON.parse(page.app.shelf) : []
                }
            }
        }
        GridLayout {
            Layout.fillWidth: true
            columns: sizes.albumColumns
            columnSpacing: KanteStyle.unit(12)
            rowSpacing: KanteStyle.unit(12)
            uniformCellWidths: true
            Repeater {
                model: albums.found
                delegate: AlbumButton {
                    required property var modelData
                    album: modelData
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignTop
                }
            }
        }
    }

    component AlbumButton: QQC2.AbstractButton {
        id: button
        property var album: ({})
        objectName: "album"
        implicitWidth: KanteStyle.unit(100)
        text: album.name
        Accessible.name: album.name + ", " + album.artist
        QQC2.ToolTip.text: Accessible.name
        QQC2.ToolTip.visible: hovered
        onClicked: {
            var ids = album.songs.map(function (song) { return song.id })
            page.app.playFrom(JSON.stringify(ids), 0, "next")
            page.topDue = true
            page.showTop()
        }
        contentItem: ColumnLayout {
            spacing: KanteStyle.unit(4)
            Cover {
                Layout.fillWidth: true
                Layout.preferredHeight: width
                app: page.app
                art: button.album.cover || null
                opacity: button.hovered || button.down ? KanteStyle.dimOpacity : 1
            }
            QQC2.Label {
                Layout.fillWidth: true
                text: button.album.name
                elide: Text.ElideRight
                color: KanteStyle.textColor
            }
            QQC2.Label {
                Layout.fillWidth: true
                text: button.album.artist
                elide: Text.ElideRight
                font: Kirigami.Theme.smallFont
                color: KanteStyle.mutedTextColor
            }
        }
        background: Rectangle {
            color: "transparent"
            border.width: button.visualFocus ? 2 : 0
            border.color: KanteStyle.focusColor
        }
    }

    TroubleMessage { app: page.app }
}
