import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "comingqueue.js" as Coming
import "commands.js" as Commands

// "Jetzt": on top the cover and the controls, below them what comes next. It scrolls.
//
//   ┌ cover ┐  a tap turns it: cover -> words of the song -> display -> cover
//   title, artist  ≡ ♥
//   ★★★☆☆
//   ──●────────
//   |◀  ▶  ▶|
//   mute ──●──
//   Next: rows (drag, jump, remove)
Item {
    id: page

    /** The KlangApp object. */
    property var app
    /** Nothing is on: the person wants an album. */
    signal albumsWanted()
    /** The booklet of this song is asked for. */
    signal bookletWanted(var song)
    /** Room beside the card: only then there is a place for the booklet. */
    property bool wide: false
    /** The display over the seek slider, of displays.js NAMES; and another one chosen. */
    property string display: "wave"
    signal displayPicked(string name)
    /** What the turned cover shows, of displays.js COVER; and another one chosen. */
    property string visual: "night"
    signal visualPicked(string name)
    /** The cover's colour, "transparent" if not known. */
    property color coverColor: "transparent"

    readonly property var status: app ? JSON.parse(app.status) : ({})
    readonly property var queue: app ? JSON.parse(app.queue) : ({})
    /** The sleep timer: {kind: "off" | "after" | "song", left: seconds or null}. */
    readonly property var sleep: status.sleep || ({ kind: "off", left: null })

    /** What happens at the end: "off", "one" (the song again) or "all" (the queue again). */
    readonly property string repeat: status.repeat || "off"

    /** The load of the queue's save as a playlist; its `ok` shows a tick. */
    property int saveRequest: 0

    readonly property var heard: Coming.heard(status, queue)
    readonly property var entry: heard.entry
    /** The song that plays, or the one the silent queue waits at. */
    readonly property var song: heard.song
    readonly property bool sounding: heard.sounding
    readonly property bool running: heard.running
    readonly property real position: heard.position
    readonly property real length: heard.length
    readonly property var coming: Coming.coming(queue)
    /** Some of what comes was added as "next": the list shows two groups. */
    readonly property bool hasNext: coming.some(function (e) { return e.next === true })
    readonly property real comingSeconds: coming.reduce(function (sum, e) { return sum + (e.song.duration || 0) }, 0)

    /** What stands in the cover's square. */
    enum Face { Cover, Lyrics, Display }
    property int face: NowTab.Face.Cover

    // How the song's waveform ended, whoever asked for it.
    property bool waveFailed: false
    property string waveReason: ""
    readonly property string songId: song ? song.id : ""
    onSongIdChanged: waveFailed = false
    Connections {
        target: page.app
        function onLoaded(id, kind, outcome, why) {
            if (kind === "wave" && outcome !== "replaced") {
                page.waveFailed = outcome !== "ok"
                page.waveReason = why
            }
        }
    }

    function turn() {
        face = (face + 1) % 3
    }

    function t(de, en) { return Lang.t(de, en) }

    function toggle() {
        Commands.playPause(app, running)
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

    /** The top of the page: what plays. */
    function home() {
        topDue = true
        showTop()
    }

    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(20)
        readonly property int coverPixels: 600
        // The volume row's part of the card's width.
        readonly property real volumeShare: 0.6
    }

    ListModel { id: rows }

    ListView {
        id: list
        objectName: "coming"
        anchors.fill: parent
        QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
        clip: true
        model: rows
        // "Als Nächstes" (added as next) above "Danach"; no heading while nothing is marked,
        // nor over songs that come again before the marked ones (after going back).
        section.property: "group"
        section.delegate: Item {
            required property string section
            readonly property bool shown: page.hasNext && section !== "again"
            objectName: "group"
            width: list.inner
            height: shown ? heading.implicitHeight + KanteStyle.unit(8) : 0
            // Not on this item: the list shows its section items whatever they say.
            KanteSectionLabel {
                id: heading
                visible: parent.shown
                width: parent.width
                text: section === "next" ? page.t("Als Nächstes", "Up next") : page.t("Danach", "Later")
            }
        }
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
            // The list keeps its rows in place when this grows (the waveform came): at the top
            // that would push the cover out of sight. `originY` has grown already.
            property real before: 0
            onHeightChanged: {
                if (list.contentY - list.originY <= Math.max(0, height - before) + 1) {
                    page.topDue = true
                }
                before = height
                Qt.callLater(page.showTop)
            }

            ColumnLayout {
                id: top
                width: parent.width
                spacing: KanteStyle.unit(10)

                // One square for all faces: a turn that changed the header's height would
                // move the list under it.
                Item {
                    visible: page.song !== null
                    Layout.fillWidth: true
                    Layout.preferredHeight: width

                    Cover {
                        id: cover
                        objectName: "cover"
                        anchors.fill: parent
                        visible: page.face === NowTab.Face.Cover
                        app: page.app
                        art: page.song ? page.song.cover || null : null
                        pixels: sizes.coverPixels
                        cut: KanteStyle.chamfer * 2
                        TapHandler { onTapped: page.turn() }
                    }
                    Loader {
                        anchors.fill: parent
                        active: page.song !== null && page.face === NowTab.Face.Lyrics
                        visible: active
                        sourceComponent: LyricsView {
                            objectName: "lyrics"
                            app: page.app
                            songId: page.song ? page.song.id : ""
                            position: page.position
                            playable: page.sounding
                            // Timed lines keep their tap: it goes there.
                            onTapped: page.turn()
                        }
                    }
                    Loader {
                        anchors.fill: parent
                        active: page.song !== null && page.face === NowTab.Face.Display
                        visible: active
                        sourceComponent: CoverDisplay {
                            objectName: "visual"
                            app: page.app
                            chosen: page.visual
                            tint: page.coverColor
                            live: page.running
                            songId: page.sounding && page.song ? page.song.id : ""
                            position: page.position
                            length: page.length
                            playable: page.sounding
                            asks: page.display !== "wave"
                            waveFailed: page.waveFailed
                            waveReason: page.waveReason
                            inSight: list.contentY - list.originY < height
                            onTurned: page.turn()
                            onPicked: function (name) { page.visualPicked(name) }
                        }
                    }
                }
                RowLayout {
                    visible: page.song !== null
                    Layout.fillWidth: true
                    NowLine {
                        Layout.fillWidth: true
                        status: ({ song: page.song })
                    }
                    KanteToolButton {
                        objectName: "read"
                        display: QQC2.AbstractButton.IconOnly
                        // What comes next: the words, the display, the cover.
                        icon.name: ["view-media-lyrics", "view-media-visualization", "view-media-album-cover"][page.face]
                        text: [page.t("Songtext zeigen", "Show the lyrics"), page.t("Anzeige zeigen", "Show the display"),
                               page.t("Cover zeigen", "Show the cover")][page.face]
                        QQC2.ToolTip.text: text
                        QQC2.ToolTip.visible: hovered
                        onClicked: page.turn()
                    }
                    KanteToolButton {
                        objectName: "booklet"
                        visible: page.wide && page.song !== null
                        display: QQC2.AbstractButton.IconOnly
                        icon.name: "documentinfo"
                        text: page.t("Beiheft", "Booklet")
                        QQC2.ToolTip.text: text
                        QQC2.ToolTip.visible: hovered
                        onClicked: page.bookletWanted(page.song)
                    }
                    SleepButton {
                        id: sleepButton
                        visible: page.song !== null
                        app: page.app
                        sleep: page.sleep
                    }
                    HeartButton {
                        app: page.app
                        item: page.song
                    }
                }
                StarPicker {
                    visible: page.song !== null
                    Layout.leftMargin: -inset
                    app: page.app
                    item: page.song
                }
                // The display (the waveform, or another one chosen), then the slider.
                ColumnLayout {
                    visible: page.song !== null
                    Layout.fillWidth: true
                    spacing: 0
                    Displays {
                        Layout.fillWidth: true
                        app: page.app
                        chosen: page.display
                        asks: page.face !== NowTab.Face.Display || page.visual !== "wave"
                        onPicked: function (name) { page.displayPicked(name) }
                        live: page.running
                        songId: page.sounding && page.song ? page.song.id : ""
                        position: page.position
                        length: page.length
                        playable: page.sounding
                    }
                    Seek {
                        Layout.fillWidth: true
                        app: page.app
                        position: page.position
                        length: page.length
                        playable: page.sounding
                        // The list scrolls, over the slider too.
                        onWheeled: function (wheel) {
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
                Controls {
                    visible: page.song !== null
                    Layout.alignment: Qt.AlignHCenter
                    app: page.app
                    extent: Controls.Extent.Full
                    running: page.running
                    repeat: page.repeat
                }
                VolumeRow {
                    objectName: "volumeRow"
                    visible: page.song !== null
                    Layout.alignment: Qt.AlignHCenter
                    Layout.preferredWidth: list.inner * sizes.volumeShare
                    app: page.app
                    within: list
                }
                QQC2.Label {
                    objectName: "sleepText"
                    visible: page.song !== null && page.sleep.kind !== "off"
                    Layout.alignment: Qt.AlignHCenter
                    text: sleepButton.waitsFor
                    font: KanteStyle.labelFont()
                    color: KanteStyle.mutedTextColor
                }
                KanteEmptyState {
                    visible: page.song === null && rows.count === 0
                    Layout.fillWidth: true
                    title: page.t("Nichts aufgelegt", "Nothing on")
                    text: page.t("Leg ein Album auf oder öffne einen Modus.",
                                 "Put on an album, or open a mode.")
                }
                // Songs added while nothing was on wait below.
                KanteButton {
                    objectName: "begin"
                    visible: page.song === null && rows.count > 0
                    Layout.alignment: Qt.AlignHCenter
                    emphasis: KanteButton.Emphasis.Primary
                    text: page.t("Abspielen", "Play")
                    onClicked: page.app.resume()
                }
                KanteButton {
                    objectName: "toAlbums"
                    visible: page.song === null && rows.count === 0
                    Layout.alignment: Qt.AlignHCenter
                    text: page.t("Zu den Alben", "To the albums")
                    onClicked: page.albumsWanted()
                }
                RowLayout {
                    visible: rows.count > 0
                    Layout.fillWidth: true
                    Layout.topMargin: KanteStyle.unit(8)
                    KanteSectionLabel {
                        Layout.fillWidth: true
                        text: page.hasNext ? page.t("Warteschlange", "Queue") : page.t("Als Nächstes", "Next")
                    }
                    QQC2.Label {
                        objectName: "comingText"
                        text: page.comingText()
                        font: KanteStyle.labelFont()
                        color: KanteStyle.mutedTextColor
                    }
                    KanteToolButton {
                        id: save
                        objectName: "saveQueue"
                        display: QQC2.AbstractButton.IconOnly
                        enabled: Coming.savable(page.queue).length > 0
                        icon.name: saveTold.running ? "checkmark" : "document-save-as"
                        text: saveTold.running ? page.t("Gesichert", "Saved") : page.t("Als Playlist sichern", "Save as playlist")
                        QQC2.ToolTip.text: text
                        QQC2.ToolTip.visible: hovered
                        onClicked: saveNaming.ask(page.t("Warteschlange ", "Queue ") + Qt.formatDate(new Date(), "yyyy-MM-dd"))
                        Timer { id: saveTold; interval: 1500 }
                        Connections {
                            target: page.app
                            function onLoaded(id, kind, outcome, why) {
                                if (id === page.saveRequest && outcome === "ok") {
                                    saveTold.restart()
                                }
                            }
                        }
                        PlaylistNaming {
                            id: saveNaming
                            onNamed: function (name) { page.saveRequest = page.app.newPlaylist(name, JSON.stringify(Coming.savable(page.queue))) }
                        }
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

        // [handle][song: a tap jumps to it][take out]. The drag handle needs what it drags
        // as a child of the delegate.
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
    }
}
