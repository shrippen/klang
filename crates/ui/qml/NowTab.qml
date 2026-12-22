import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "comingqueue.js" as Coming

// "Jetzt": on top the cover and the controls, below them what comes next. It scrolls.
//
//   ┌ cover ┐  or the words of the song, by a tap on it
//   title, artist  ≡ ♥
//   ★★★☆☆
//   ──●────────
//   |◀  ▶  ▶|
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

    readonly property var status: app ? JSON.parse(app.status) : ({})
    readonly property var queue: app ? JSON.parse(app.queue) : ({})
    /** The sleep timer: {kind: "off" | "after" | "song", left: seconds or null}. */
    readonly property var sleep: status.sleep || ({ kind: "off", left: null })

    /** What happens at the end: "off", "one" (the song again) or "all" (the queue again). */
    readonly property string repeat: status.repeat || "off"
    /** The next mode in the repeat button's round. */
    readonly property string repeatNext: repeat === "off" ? "all" : (repeat === "all" ? "one" : "off")

    /** The load of the queue's save as a playlist; its `ok` shows a tick. */
    property int saveRequest: 0

    readonly property var entry: Coming.current(queue)
    /** A mode's voices still sing over the queue: it waits under them. */
    readonly property bool scene: !!status.song && typeof queue.waits === "number"
    /** The song that plays, or the one the silent queue waits at. */
    readonly property var song: sounding ? status.song : (entry ? entry.song : null)
    readonly property bool sounding: !!status.song && !scene
    readonly property bool running: !!status.song && status.paused !== true
    readonly property real position: sounding ? status.position || 0 : queue.waits || 0
    readonly property real length: sounding && status.length ? status.length : (song ? song.duration || 0 : 0)
    readonly property var coming: Coming.coming(queue)
    /** Some of what comes was added as "next": the list shows two groups. */
    readonly property bool hasNext: coming.some(function (e) { return e.next === true })
    readonly property real comingSeconds: coming.reduce(function (sum, e) { return sum + (e.song.duration || 0) }, 0)

    /** The words of the song stand where its cover was. */
    property bool reading: false

    function t(de, en) { return Lang.t(de, en) }

    // What the timer waits for: "Sleep in 12:30", "until the song ends"; empty when off.
    function sleepText() {
        if (sleep.kind === "song") {
            return t("Schlafzeit: bis Songende", "Sleep timer: until song ends")
        }
        if (sleep.kind === "after") {
            return t("Schlafzeit: noch ", "Sleep timer: ") + Coming.clock(Math.ceil(sleep.left || 0))
        }
        return ""
    }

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
        // How far an arrow key goes in the song.
        readonly property real keySeconds: 5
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
            visible: shown
            KanteSectionLabel {
                id: heading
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
            onHeightChanged: Qt.callLater(page.showTop)

            ColumnLayout {
                id: top
                width: parent.width
                spacing: KanteStyle.unit(10)

                Cover {
                    id: cover
                    objectName: "cover"
                    visible: page.song !== null && !page.reading
                    Layout.fillWidth: true
                    Layout.preferredHeight: width
                    app: page.app
                    art: page.song ? page.song.cover || null : null
                    pixels: sizes.coverPixels
                    cut: KanteStyle.chamfer * 2
                    TapHandler { onTapped: page.reading = true }
                }
                Loader {
                    active: page.song !== null && page.reading
                    visible: active
                    Layout.fillWidth: true
                    Layout.preferredHeight: width
                    sourceComponent: LyricsView {
                        objectName: "lyrics"
                        app: page.app
                        songId: page.song ? page.song.id : ""
                        position: page.position
                        playable: page.sounding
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
                        icon.name: page.reading ? "view-media-album-cover" : "view-media-lyrics"
                        text: page.reading ? page.t("Cover zeigen", "Show the cover") : page.t("Songtext zeigen", "Show the lyrics")
                        QQC2.ToolTip.text: text
                        QQC2.ToolTip.visible: hovered
                        onClicked: page.reading = !page.reading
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
                    KanteToolButton {
                        id: sleepButton
                        objectName: "sleep"
                        visible: page.song !== null
                        display: QQC2.AbstractButton.IconOnly
                        icon.name: "chronometer"
                        text: page.t("Schlafzeit", "Sleep timer")
                        QQC2.ToolTip.text: text
                        QQC2.ToolTip.visible: hovered && !sleepMenu.visible
                        onClicked: sleepMenu.open()

                        QQC2.Menu {
                            id: sleepMenu
                            y: sleepButton.height
                            KantePopupSkin { popup: sleepMenu }
                            SleepItem {
                                objectName: "sleepOff"
                                kind: "off"
                                text: page.t("Aus", "Off")
                            }
                            SleepItem {
                                objectName: "sleep15"
                                kind: "after"
                                minutes: 15
                            }
                            SleepItem {
                                objectName: "sleep30"
                                kind: "after"
                                minutes: 30
                            }
                            SleepItem {
                                objectName: "sleep45"
                                kind: "after"
                                minutes: 45
                            }
                            SleepItem {
                                objectName: "sleep60"
                                kind: "after"
                                minutes: 60
                            }
                            SleepItem {
                                objectName: "sleep90"
                                kind: "after"
                                minutes: 90
                            }
                            SleepItem {
                                objectName: "sleepSong"
                                kind: "song"
                                text: page.t("Bis Songende", "Until the song ends")
                            }
                        }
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
                Seek {
                    visible: page.song !== null
                    Layout.fillWidth: true
                }
                Controls {
                    visible: page.song !== null
                    Layout.alignment: Qt.AlignHCenter
                }
                QQC2.Label {
                    objectName: "sleepText"
                    visible: page.song !== null && page.sleep.kind !== "off"
                    Layout.alignment: Qt.AlignHCenter
                    text: page.sleepText()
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

    component Seek: ColumnLayout {
        spacing: 0
        Waveform {
            Layout.fillWidth: true
            Layout.bottomMargin: KanteStyle.unit(4)
            app: page.app
            songId: page.sounding && page.song ? page.song.id : ""
            position: page.position
            length: page.length
            playable: page.sounding
        }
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

    // One choice of the sleep timer's menu; the one set is ticked.
    component SleepItem: KanteMenuItem {
        /** "off", "after" (with `minutes`) or "song". */
        property string kind: "off"
        property int minutes: 0
        // The minutes chosen are not kept: the label shows what is left.
        readonly property bool current: kind !== "after" && page.sleep.kind === kind
        iconRoom: true
        icon.name: current ? "dialog-ok" : ""
        text: minutes > 0 ? page.t("%1 Minuten", "%1 minutes").arg(minutes) : ""
        onTriggered: page.app.sleep(kind, minutes)
    }

    component Control: KanteToolButton {
        /** The window's key for it, named in the tooltip. */
        property string key
        display: QQC2.AbstractButton.IconOnly
        icon.width: Kirigami.Units.iconSizes.medium
        icon.height: Kirigami.Units.iconSizes.medium
        implicitWidth: KanteStyle.heightLarge
        implicitHeight: KanteStyle.heightLarge
        QQC2.ToolTip.text: key ? text + " (" + key + ")" : text
        QQC2.ToolTip.visible: hovered
    }

    component Controls: RowLayout {
        spacing: KanteStyle.unit(16)
        // Along time, not along the reading direction.
        LayoutMirroring.enabled: false
        Control {
            objectName: "shuffle"
            icon.name: "media-playlist-shuffle"
            text: page.t("Mischen", "Shuffle")
            onClicked: page.app.shuffle()
        }
        Control {
            objectName: "back"
            icon.name: "media-skip-backward"
            text: page.t("Zurück", "Back")
            key: page.t("Strg+Links", "Ctrl+Left")
            onClicked: page.app.back()
        }
        Control {
            objectName: "play"
            icon.name: page.running ? "media-playback-pause" : "media-playback-start"
            text: page.running ? page.t("Pause", "Pause") : page.t("Abspielen", "Play")
            key: page.t("Leertaste", "Space")
            onClicked: page.toggle()
        }
        Control {
            objectName: "skip"
            icon.name: "media-skip-forward"
            text: page.t("Nächster Song", "Next song")
            key: page.t("Strg+Rechts", "Ctrl+Right")
            onClicked: page.app.skip()
        }
        Control {
            objectName: "repeat"
            icon.name: page.repeat === "one" ? "media-repeat-single" : "media-playlist-repeat"
            checked: page.repeat !== "off"
            text: page.repeat === "one" ? page.t("Song wiederholen", "Repeating the song")
                : (page.repeat === "all" ? page.t("Alles wiederholen", "Repeating all")
                : page.t("Nicht wiederholen", "Not repeating"))
            onClicked: page.app.repeat(page.repeatNext)
        }
    }
}
