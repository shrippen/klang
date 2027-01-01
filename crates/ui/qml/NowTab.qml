import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "magic.js" as Magic
import "comingqueue.js" as Coming
import "time.js" as Time
import "commands.js" as Commands
import "radio.js" as Radio
import "dj.js" as Dj
import "tempo.js" as Tempo

// "Jetzt": on top the cover and the controls, below them what comes next. It scrolls.
//
//   ┌ cover ┐  the button under it turns it: cover -> words of the song -> display -> cover
//   title, artist  ≡ ♥
//   ★★★☆☆
//   ──●────────
//   |◀  ▶  ▶|
//   mute ──●──
//   Next: rows (drag, jump, remove)       or Earlier: rows (jump, play next), newest first
//
// An internet radio stands where the song would: its cover and title, its state for the stars,
// "Live" for the length, and the way back to the queue under the volume.
// A scope: it remembers which of its controls had the keys.
FocusScope {
    id: page

    /** The KlangApp object. */
    property var app
    /** Nothing is on: the person wants an album. */
    signal albumsWanted()
    /** The booklet of this song is asked for. */
    signal bookletWanted(var song)
    /** Klangzauber's popup is asked for, to open at `anchor`. */
    signal magicWanted(Item anchor)
    /** Klangzauber's popup is open. */
    property bool magicOpen: false
    /** The booklet is in sight beside this tab. */
    property bool bookletOpen: false
    /** Klangzauber's button, where its popup opens; null until the head is built. */
    property Item magicButton: null
    /** The headphones' settings are asked for. */
    signal headphonesWanted()
    /** Room beside the card: only then there is a place for the booklet. */
    property bool wide: false
    /** The display over the seek slider, of displays.js NAMES; and another one chosen. */
    property string display: "wave"
    signal displayPicked(string name)
    /** What the turned cover shows, of displays.js COVER; and another one chosen. */
    property string visual: "night"
    signal visualPicked(string name)
    /** MilkdropState. */
    property var milk: null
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
    // On a station: what was heard of it.
    readonly property real position: air ? heard.listened : heard.position
    readonly property real length: air ? 0 : heard.length
    readonly property var coming: Coming.coming(queue)
    // The DJ brought some of the queue's songs.
    readonly property bool guests: (queue.entries || []).some(function (e) { return !!e.guest })
    /** Some of what comes was added as "next": the list shows two groups. */
    readonly property bool hasNext: coming.some(function (e) { return e.next === true })
    readonly property real comingSeconds: coming.reduce(function (sum, e) { return sum + (e.song.duration || 0) }, 0)

    /** Which list is below the controls: what comes, or what stands before the song. */
    enum Side { Coming, Past }
    property int side: NowTab.Side.Coming
    readonly property bool showsPast: side === NowTab.Side.Past
    readonly property var past: Coming.past(queue)
    // How many rows "what comes" holds; the heading's grid has a `rows` of its own.
    readonly property int listed: rows.count

    /** The internet radio that is on, or null. */
    readonly property var air: heard.air
    /** Something is on: a song or an internet radio. */
    // From `heard` itself: `song` and `air` follow it one after the other, and in between,
    // as a station takes a song's place, both are null and what hangs on this is made anew.
    readonly property bool on: !!heard.song || !!heard.air

    /** What stands in the cover's square. */
    enum Face { Cover, Lyrics, Display }
    property int face: NowTab.Face.Cover
    // A station has no words.
    readonly property int shownFace: !air || face === NowTab.Face.Display ? face : NowTab.Face.Cover
    readonly property int nextFace: !air ? (face + 1) % 3
        : shownFace === NowTab.Face.Display ? NowTab.Face.Cover : NowTab.Face.Display

    function turn() {
        face = nextFace
    }

    function t(de, en) { return Lang.t(de, en) }

    function songCount(count) {
        return count === 1 ? t("1 Song", "1 song") : t("%1 Songs", "%1 songs").arg(count)
    }

    function toggle() {
        Commands.playPause(app, running)
    }

    // "12 songs, until 14:47": the clock time only while it runs towards it.
    function comingText() {
        var count = songCount(coming.length)
        if (!running || air) {
            return count
        }
        var end = new Date(Date.now() + (length - position + comingSeconds) / Tempo.ratio(status) * 1000)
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
            Qt.callLater(keepKeys)
        }
    }

    // A row taken out by keys, {key, then}: once it is gone, its neighbour `then` has them.
    property var refocus: null
    function keepKeys() {
        var gone = refocus
        if (!gone || coming.some(function (e) { return e.key === gone.key })) {
            return
        }
        refocus = null
        // The list, or its current row as a whole, has them once theirs is gone. Else the
        // person went elsewhere since: they stay there.
        var holder = list.Window.activeFocusItem
        if (holder !== list && holder !== list.currentItem) {
            return
        }
        list.forceLayout()
        for (var i = 0; i < rows.count; i++) {
            if (rows.get(i).key === gone.then) {
                list.itemAtIndex(i)?.takeKeys()
                return
            }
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

    function inRows(item) {
        for (var p = item; p; p = p.parent) {
            if (p.objectName === "row") {
                return true
            }
        }
        return false
    }

    // The other list comes in where this one was: the view does not jump to the top.
    function show(side) {
        if (side === page.side || (side === NowTab.Side.Past && past.length === 0)) {
            return
        }
        var at = list.contentY - list.originY
        // A view hands the focus to its first row as the other list comes in: whoever had it
        // outside the rows keeps it.
        var holder = page.Window.activeFocusItem
        var held = holder !== null && !inRows(holder)
        earlier.clear()
        if (side === NowTab.Side.Past) {
            Coming.syncPast(earlier, past)
        }
        page.side = side
        list.forceLayout()
        if (held) {
            // Not revealed: the view stays where it is.
            holder.forceActiveFocus(Qt.MouseFocusReason)
        }
        list.contentY = list.originY + Math.max(0, Math.min(at, list.contentHeight - list.height))
    }
    // No row moves under the pointer: songs gone by wait until it has left the rows.
    function refreshPast() {
        if (!showsPast) {
            return
        }
        if (pointer.overRows && Coming.grew(earlier, past)) {
            Coming.markBroken(earlier, past, past.length - earlier.count)
            return
        }
        Coming.syncPast(earlier, past)
    }
    // Nothing before the song any more, or the oldest is another one (a new list).
    onPastChanged: {
        var left = past.length === 0
        var other = !left && earlier.count > 0 && past[past.length - 1].key !== earlier.get(earlier.count - 1).key
        if (showsPast && (left || other)) {
            show(NowTab.Side.Coming)
        } else {
            refreshPast()
        }
    }
    // It opens on what comes.
    onVisibleChanged: {
        if (!visible) {
            show(NowTab.Side.Coming)
        }
    }

    // With the first song the cover comes in above what was the top: show it. Only then, the
    // place in the list is the person's.
    property bool topDue: true
    readonly property bool empty: !on
    onEmptyChanged: topDue = true
    function showTop() {
        if (topDue) {
            list.positionViewAtBeginning()
            topDue = list.contentHeight <= 0
        }
    }

    /** The top of the page: what plays. */
    function home() {
        show(NowTab.Side.Coming)
        topDue = true
        showTop()
    }

    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(20)
        readonly property int coverPixels: 600
        // The smallest the cover gets on a low window.
        readonly property real coverLeast: KanteStyle.unit(120)
        // The volume row's part of the card's width.
        readonly property real volumeShare: 0.6
    }

    ListModel { id: rows }
    ListModel { id: earlier }

    KanteListView {
        id: list
        objectName: "coming"
        anchors.fill: parent
        // A row made anew while scrolling costs a frame.
        reuseItems: true
        model: page.showsPast ? earlier : rows
        HoverHandler {
            id: pointer
            // In the content's coordinates, as the header's `y` is.
            readonly property bool overRows: hovered && list.headerItem !== null
                && point.position.y > list.headerItem.y + list.headerItem.height
            onOverRowsChanged: page.refreshPast()
        }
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
        Wheel {
            id: pager
            target: list
        }
        leftMargin: sizes.margin
        rightMargin: sizes.margin
        readonly property real inner: width - leftMargin - rightMargin

        header: Item {
            width: list.inner
            height: top.implicitHeight + KanteStyle.unit(8)
            // The list keeps its rows in place when this grows (a wider window, the sleep timer's
            // line): at the top that would push the cover out of sight. `originY` has grown already.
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

                // The height left for the cover above name, state, place and transport: summed
                // from their own heights, which do not depend on the cover's.
                readonly property real coverRoom: Math.max(sizes.coverLeast, list.height
                    - nameRow.implicitHeight - airLine.implicitHeight - place.implicitHeight
                    - transport.implicitHeight - 4 * spacing - KanteStyle.unit(8))

                // One square for all faces: a turn that changed the header's height would
                // move the list under it. On a station it gives way, so that the way out and
                // the transport are in sight without scrolling.
                Item {
                    visible: page.on
                    Layout.alignment: Qt.AlignHCenter
                    Layout.preferredWidth: page.air ? Math.min(list.inner, top.coverRoom) : list.inner
                    Layout.preferredHeight: Layout.preferredWidth

                    Cover {
                        id: cover
                        objectName: "cover"
                        anchors.fill: parent
                        visible: page.shownFace === NowTab.Face.Cover
                        app: page.app
                        note: page.air ? Radio.ICON : "media-album-cover"
                        art: page.air ? page.air.cover : page.song ? page.song.cover || null : null
                        pixels: sizes.coverPixels
                        cut: KanteStyle.chamfer * 2
                    }
                    Loader {
                        anchors.fill: parent
                        active: page.song !== null && page.shownFace === NowTab.Face.Lyrics
                        visible: active
                        sourceComponent: LyricsView {
                            objectName: "lyrics"
                            app: page.app
                            songId: page.song ? page.song.id : ""
                            position: page.position
                            playable: page.sounding
                        }
                    }
                    Loader {
                        anchors.fill: parent
                        active: page.on && page.shownFace === NowTab.Face.Display
                        visible: active
                        sourceComponent: CoverDisplay {
                            objectName: "visual"
                            app: page.app
                            art: page.air ? page.air.cover : page.song ? page.song.cover || null : null
                            air: page.air
                            chosen: page.visual
                            tint: page.coverColor
                            live: page.running
                            songId: page.sounding && page.song ? page.song.id : ""
                            position: page.position
                            length: page.length
                            playable: page.sounding
                            loader: page.display === "wave" ? displays.shownItem : null
                            inSight: list.contentY - list.originY < height
                            within: list
                            pager: pager
                            milk: page.milk
                            onPicked: function (name) { page.visualPicked(name) }
                        }
                    }
                }
                RowLayout {
                    id: nameRow
                    visible: page.on
                    Layout.fillWidth: true
                    NowLine {
                        objectName: "nowLine"
                        Layout.fillWidth: true
                        status: ({ song: page.air ? Radio.line(page.air) : page.song })
                        // "Artist - Title" of a station is long: two lines, held, so the next
                        // title moves nothing.
                        titleLines: page.air ? 2 : 1
                        holdTitleLines: page.air !== null
                        inSight: list.contentY - list.originY < nameRow.y + nameRow.height
                    }
                    HeadKeys {
                        id: headKeys
                        Component.onCompleted: page.magicButton = magicButton
                        app: page.app
                        wide: page.wide
                        on: page.on
                        song: page.song
                        air: page.air
                        status: page.status
                        sleep: page.sleep
                        nextFace: page.nextFace
                        onTurn: page.turn()
                        bookletOpen: page.bookletOpen
                        magicOpen: page.magicOpen
                        onSetUpWanted: page.headphonesWanted()
                        onBookletWanted: page.bookletWanted(page.song)
                        magic: Magic.said(page.app ? JSON.parse(page.app.settings).dsp || {} : {})
                        onMagicWanted: function (anchor) { page.magicWanted(anchor) }
                    }
                }
                // The stars, and whether it arrives unchanged. A station has no row for them:
                // its badge stands among `HeadKeys`.
                RowLayout {
                    visible: page.song !== null
                    Layout.fillWidth: true
                    StarPicker {
                        Layout.leftMargin: -inset
                        app: page.app
                        item: page.song
                    }
                    Item { Layout.fillWidth: true }
                    PathBadge {
                        app: page.app
                        status: page.air ? ({}) : page.status
                        song: page.song
                    }
                }
                AirLine {
                    id: airLine
                    visible: page.air !== null
                    Layout.fillWidth: true
                    app: page.app
                    air: page.air
                    buttons: AirLine.Buttons.Below
                }
                // The display (the waveform, or another one chosen), then the slider.
                ColumnLayout {
                    id: place
                    visible: page.on
                    Layout.fillWidth: true
                    spacing: 0
                    Displays {
                        id: displays
                        inSight: list.contentY - list.originY < parent.y + height
                        within: list
                        pager: pager
                        Layout.fillWidth: true
                        app: page.app
                        chosen: page.display
                        asks: page.shownFace !== NowTab.Face.Display || page.visual !== "wave"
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
                        live: page.air !== null
                        air: page.air
                        // The list scrolls, over the slider too.
                        onWheeled: function (wheel) { pager.turn(wheel) }
                    }
                }
                Controls {
                    id: transport
                    visible: page.on
                    Layout.alignment: Qt.AlignHCenter
                    app: page.app
                    extent: Controls.Extent.Full
                    running: page.running
                    repeat: page.repeat
                    live: page.air !== null
                    waiting: page.status.skipWaits === true
                }
                VolumeRow {
                    objectName: "volumeRow"
                    visible: page.on
                    Layout.alignment: Qt.AlignHCenter
                    Layout.preferredWidth: list.inner * sizes.volumeShare
                    app: page.app
                    within: list
                    pager: pager
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "sleepText"
                    visible: page.on && page.sleep.kind !== "off"
                    Layout.alignment: Qt.AlignHCenter
                    text: headKeys.sleepWaits
                    font: KanteStyle.labelFont()
                    color: KanteStyle.mutedTextColor
                }
                KanteEmptyState {
                    visible: !page.on && rows.count === 0
                    Layout.fillWidth: true
                    title: page.t("Nichts aufgelegt", "Nothing on")
                    text: page.t("Leg ein Album auf oder öffne einen Modus.",
                                 "Put on an album, or open a mode.")
                }
                // Songs added while nothing was on wait below.
                KanteButton {
                    id: begin
                    objectName: "begin"
                    visible: !page.on && rows.count > 0
                    Layout.alignment: Qt.AlignHCenter
                    emphasis: KanteButton.Emphasis.Primary
                    text: page.t("Abspielen", "Play")
                    onClicked: page.app.resume()
                }
                KanteButton {
                    id: toAlbums
                    objectName: "toAlbums"
                    visible: !page.on && rows.count === 0
                    Layout.alignment: Qt.AlignHCenter
                    text: page.t("Zu den Alben", "To the albums")
                    onClicked: page.albumsWanted()
                }
                // Only over a queue that takes guests: the service says which does.
                DjSwitch {
                    visible: head.visible && page.status.guests === true
                    repeating: page.repeat !== "off"
                    Layout.fillWidth: true
                    Layout.topMargin: KanteStyle.unit(8)
                    app: page.app
                }
                GridLayout {
                    visible: page.listed > 0 || page.past.length > 0
                    // Too narrow for switch, count and buttons: the switch gets a row of its own.
                    // By what comes, on both sides: the head keeps its height as they change.
                    readonly property bool wraps: hasPast && width < switcher.implicitWidth
                        + comingWidth.advanceWidth + save.implicitWidth + clear.implicitWidth + 3 * columnSpacing
                    TextMetrics {
                        id: comingWidth
                        font: comingLabel.font
                        text: page.comingText()
                    }
                    columns: wraps ? 3 : 4
                    Layout.fillWidth: true
                    Layout.topMargin: KanteStyle.unit(8)
                    id: head
                    readonly property string next: page.hasNext ? page.t("Warteschlange", "Queue")
                                                                : page.t("Als Nächstes", "Next")
                    // For the switch: in there, `page` is the bar's own function.
                    readonly property var sides: [next, page.t("Davor", "Earlier")]
                    readonly property var spoken: [next + ", " + page.songCount(page.coming.length),
                                                   sides[1] + ", " + page.songCount(page.past.length)]
                    readonly property int side: page.side
                    readonly property bool hasPast: page.past.length > 0
                    function pick(index) {
                        page.show(index)
                    }
                    // A switch that goes does not keep the keys: they move to what is there.
                    onHasPastChanged: Qt.callLater(leaveSwitch)
                    function leaveSwitch() {
                        if (hasPast || !switcher.activeFocus) {
                            return
                        }
                        if (transport.visible) {
                            transport.takeKeys()
                            return
                        }
                        var other = begin.visible ? begin : toAlbums
                        other.forceActiveFocus(Qt.TabFocusReason)
                    }
                    KanteSectionLabel {
                        objectName: "queueLabel"
                        visible: page.past.length === 0
                        Layout.fillWidth: true
                        text: head.next
                    }
                    // With something before the song, the heading is the switch to it.
                    KanteTabBar {
                        id: switcher
                        objectName: "sides"
                        visible: head.hasPast
                        Layout.columnSpan: head.wraps ? 3 : 1
                        Layout.fillWidth: true
                        Layout.minimumWidth: implicitWidth
                        look: KanteTabBar.Look.Underline
                        edgeColor: KanteStyle.dialogColor
                        model: head.sides
                        names: head.spoken
                        onActivated: function (index) {
                            head.pick(index)
                            // Nothing to show there: the mark stays where the list is.
                            currentIndex = head.side
                        }
                        // The bar sets its index itself on a tap, which would end a plain binding.
                        Binding on currentIndex {
                            value: head.side
                            restoreMode: Binding.RestoreNone
                        }
                    }
                    QQC2.Label {
                        id: comingLabel
                        textFormat: Text.PlainText
                        objectName: "comingText"
                        Layout.fillWidth: head.wraps
                        Layout.preferredHeight: head.wraps ? save.implicitHeight : implicitHeight
                        verticalAlignment: Text.AlignVCenter
                        horizontalAlignment: Text.AlignRight
                        visible: page.showsPast || page.listed > 0
                        text: page.showsPast ? page.songCount(earlier.count) : page.comingText()
                        font: KanteStyle.labelFont()
                        color: KanteStyle.mutedTextColor
                    }
                    // A button that is off gets no pointer: the item around it says why.
                    Item {
                        id: saveHint
                        objectName: "saveHint"
                        readonly property string why: page.guests && !save.enabled
                            ? page.t("Nur Gäste des DJ: nichts zu sichern", "Only the DJ's guests: nothing to save") : ""
                        readonly property bool shown: overSave.hovered && why !== ""
                        visible: !page.showsPast && page.listed > 0
                        implicitWidth: save.implicitWidth
                        implicitHeight: save.implicitHeight
                        QQC2.ToolTip.text: KanteStyle.tipText(why)
                        QQC2.ToolTip.visible: shown
                        HoverHandler { id: overSave }

                        KanteToolButton {
                            id: save
                            objectName: "saveQueue"
                            anchors.fill: parent
                            display: QQC2.AbstractButton.IconOnly
                            enabled: Coming.savable(page.queue).length > 0
                            Accessible.description: saveHint.why
                            icon.name: saveTold.running ? "checkmark" : "document-save-as"
                            text: saveTold.running ? page.t("Gesichert", "Saved")
                                : page.guests && enabled ? page.t("Als Playlist sichern, ohne die Gäste des DJ",
                                                                  "Save as playlist, without the DJ's guests")
                                : page.t("Als Playlist sichern", "Save as playlist")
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
                    }
                    KanteToolButton {
                        id: clear
                        objectName: "clear"
                        visible: !page.showsPast && page.listed > 0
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

        // [handle][song: a tap jumps to it][take out], before the song only
        // [song][play next]. A guest of the DJ's has "✦" before its title and says why; it is
        // not `selected`, which a screen reader would say. The drag handle needs what it drags as
        // a child of the delegate.
        delegate: FocusScope {
            id: slot
            objectName: "row"
            width: list.inner
            height: row.implicitHeight

            readonly property int key: model.key

            // The next song in this row gets neither the keys nor the tick.
            ListView.onPooled: {
                told.stop()
                var held = activeFocus
                focus = false
                if (held) {
                    list.forceActiveFocus()
                }
            }

            function takeKeys() {
                songRow.forceActiveFocus(Qt.TabFocusReason)
            }

            RowLayout {
                id: row
                width: slot.width
                spacing: 0

                Kirigami.ListItemDragHandle {
                    objectName: "handle"
                    visible: !page.showsPast
                    implicitWidth: Kirigami.Units.iconSizes.medium
                    listItem: row
                    listView: list
                    onMoveRequested: function (from, to) { page.moveRow(from, to) }
                    onDragActiveChanged: page.dragging = dragActive
                    // Kirigami has it from 6.33 on; before, naming it kept the page from loading.
                    Component.onCompleted: {
                        if ("text" in this) {
                            this.text = page.t("Verschieben", "Move")
                        }
                    }
                }
                KanteListRow {
                    id: songRow
                    objectName: "song"
                    Layout.fillWidth: true
                    readonly property bool guest: model.guest !== ""
                    text: model.title
                    subtitle: model.broken ? page.t("Nicht abspielbar", "Cannot be played")
                        : guest ? Dj.said(model.guest, model.starred) + " · " + model.artist : model.artist
                    meta: Time.clock(model.duration)
                    rule: false
                    opacity: model.broken ? KanteStyle.dimOpacity : 1
                    onClicked: page.app.jump(slot.key)

                    // Empty on an own song: the row then leaves no room for it.
                    KanteText {
                        objectName: "djMark"
                        text: songRow.guest ? "✦" : ""
                        color: KanteStyle.accentTextColor
                        Accessible.ignored: true
                    }
                }
                KanteToolButton {
                    objectName: "remove"
                    visible: !page.showsPast
                    display: QQC2.AbstractButton.IconOnly
                    icon.name: "list-remove"
                    text: page.t("Aus der Warteschlange nehmen", "Take out of the queue")
                    QQC2.ToolTip.text: text
                    QQC2.ToolTip.visible: hovered
                    onClicked: {
                        var then = rows.get(model.index + 1 < rows.count ? model.index + 1 : model.index - 1)
                        page.refocus = visualFocus && then ? { key: slot.key, then: then.key } : null
                        page.app.queueRemove(slot.key)
                    }
                }
                // The list before the song does not change by it: a tick says it was done.
                KanteToolButton {
                    objectName: "again"
                    visible: page.showsPast
                    display: QQC2.AbstractButton.IconOnly
                    icon.name: told.running ? "checkmark" : "media-playlist-append-next"
                    text: page.t("Als Nächstes spielen", "Play next")
                    Accessible.name: text
                    QQC2.ToolTip.text: text
                    QQC2.ToolTip.visible: hovered
                    onClicked: {
                        page.app.queueAdd(JSON.stringify([model.songId]), "next")
                        told.restart()
                    }
                    Timer { id: told; interval: 1500 }
                }
            }
        }
    }
}
