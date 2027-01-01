import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "diary.js" as Days
import "lookback.js" as Back
import "songs.js" as Songs

// "Listening history": what Navidrome counted as heard in the last 90 days, day by day. An
// album heard in one go and a stretch of radio are one row each that opens. A tap on a song
// plays the day from there on. It loads anew when the page is back and for another server;
// songs that are missing from the list, or a reload that failed, are told above it.
//
//   ← Hörverlauf
//   HEUTE                                      or, where the server cannot tell:
//   [cover] Album name        4 Songs  17:05  ▸ ▾     NAVIDROME IS TOO OLD / HTTP ONLY /
//   [cover] Song                       12:10          CANNOT BE REACHED, what helps
//   GESTERN
ColumnLayout {
    id: view

    /** The KlangApp object. */
    property var app
    /** The player is the page on top: only then the keys are its. */
    property bool onTop: true
    signal back()
    signal played()

    property var diary: view.none()
    /** The `Days.key` of each open album or radio. */
    property var open: ({})
    /** Why the server cannot tell; only of the load on screen. */
    readonly property var missing: request.shown === "empty" ? diary.missing : null
    /** Loading anew failed: the list from before is all there is. */
    readonly property bool stale: request.shown === "failed" && rows.count > 0
    /** The list from before stays while it is loaded anew, and if that fails. */
    readonly property bool kept: stale || request.running && rows.count > 0
    readonly property bool listed: request.shown === "ok" || kept
    /** The server is being asked who it is: another one may answer. */
    property bool moving: false
    readonly property var locale: Qt.locale(Lang.t("de_DE", "en_GB"))

    spacing: KanteStyle.unit(12)

    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(20)
        readonly property real thumb: KanteStyle.unit(36)
        /** How far the songs of an album or radio stand in. */
        readonly property real indent: KanteStyle.unit(24)
        readonly property real arrow: KanteStyle.unit(16)
    }

    function none() { return { days: [], missing: null, unread: 0, gone: 0 } }

    function load() {
        request.request = app.loadDiary(JSON.stringify(Days.spans(new Date())))
    }

    function show(fresh) {
        var held = view.place()
        view.diary = fresh
        rows.clear()
        Days.rows(fresh.days, view.open).forEach(function (row) { rows.append(row) })
        view.scrollTo(held)
    }

    // The song of row `at`; a head stands for its first.
    function songAt(at) {
        var row = rows.get(at)
        return runOf(row.day, row.run).songs[row.type === "run" ? 0 : row.song]
    }

    // The first row in sight, by what it shows, and how far down it stands: the rows are made
    // anew, and new plays come in on top. None at the top: there one stays.
    function place() {
        if (list.atYBeginning) {
            return null
        }
        for (var down = 0; down < list.height; down += KanteStyle.unit(4)) {
            var at = list.indexAt(list.width / 2, list.contentY + down)
            if (at >= 0) {
                var song = view.songAt(at)
                return { type: rows.get(at).type, id: song.id, at: song.at,
                         y: list.itemAtIndex(at).y - list.contentY }
            }
        }
        return null
    }

    // The row of `held`; where it is gone, the first one heard no later.
    function rowOf(held) {
        var older = -1
        for (var i = 0; i < rows.count; i++) {
            var song = view.songAt(i)
            if (song.at === held.at && song.id === held.id && rows.get(i).type === held.type) {
                return i
            }
            if (older < 0 && song.at <= held.at) {
                older = i
            }
        }
        return older
    }

    function scrollTo(held) {
        list.forceLayout()
        var at = held ? view.rowOf(held) : -1
        if (at < 0) {
            list.positionViewAtBeginning()
            return
        }
        list.positionViewAtIndex(at, ListView.Beginning)
        list.forceLayout()
        list.contentY = list.itemAtIndex(at).y - held.y
        list.returnToBounds()
    }

    // The list of another server says nothing about this one.
    function forget() {
        rows.clear()
        view.diary = view.none()
        request.request = 0
        // No request yet, but the page waits.
        request.phase = "loading"
    }

    function follow() {
        var state = (JSON.parse(view.app.connection).navidrome || {}).state
        if (state === "checking") {
            view.moving = true
            view.forget()
            return
        }
        if (view.moving) {
            view.moving = false
            view.load()
        }
    }

    function runOf(day, run) { return view.diary.days[day].runs[run] }

    // Opens or closes the album or radio whose head is row `at`; the rows around it stay.
    function toggle(at) {
        var head = rows.get(at)
        var run = runOf(head.day, head.run)
        var key = Days.key(run)
        var now = Object.assign({}, view.open)
        now[key] = !now[key]
        view.open = now
        if (!now[key]) {
            rows.remove(at + 1, run.songs.length)
            return
        }
        Days.songRows(run, head.day, head.run).forEach(function (row, i) { rows.insert(at + 1 + i, row) })
    }

    // A tap on a song: the day from there on, in the order heard, or only that song
    // (`tap-plays-one`).
    function tap(day, run, song) {
        var shown = view.diary.days[day]
        Songs.tap(app, Days.heard(shown), Days.place(shown, run, song))
        played()
    }

    // The button of an album or radio: the day from its first song on.
    function playFrom(day, run) {
        var shown = view.diary.days[day]
        var ids = Days.heard(shown).map(function (song) { return song.id })
        app.playFrom(JSON.stringify(ids), Days.place(shown, run, 0), "next", "welcome")
        played()
    }

    // The yes counts for the server named; it covers the rules of playlists too.
    function signInAnyway() {
        app.setSetting("navidrome.plain-login-plays", JSON.stringify(view.missing.detail))
        load()
    }

    function songCount(n) {
        return n + " " + (n === 1 ? "Song" : Lang.t("Songs", "songs"))
    }

    function clockOf(at) { return new Date(at * 1000).toLocaleTimeString(view.locale, "HH:mm") }

    // How many songs, in the words of the line above the list.
    function unreadText(n) {
        return n === 1 ? Lang.t("1 Song ließ sich nicht laden.", "1 song could not be loaded.")
            : Lang.t("%1 Songs ließen sich nicht laden.", "%1 songs could not be loaded.").arg(n)
    }
    function goneText(n) {
        return n === 1 ? Lang.t("1 Song ist auf dem Server nicht mehr zu finden oder nicht freigegeben.",
                                "1 song can no longer be found on the server or is not shared with you.")
            : Lang.t("%1 Songs sind auf dem Server nicht mehr zu finden oder nicht freigegeben.",
                     "%1 songs can no longer be found on the server or are not shared with you.").arg(n)
    }

    Component.onCompleted: load()
    // Back on the page: what was heard since then shows.
    onVisibleChanged: {
        if (visible && request.phase !== "idle" && !request.running) {
            load()
        }
    }

    Connections {
        target: view.app
        function onConnectionChanged() { view.follow() }
    }

    Shortcut {
        sequence: "Escape"
        enabled: view.onTop && view.visible
        onActivated: view.back()
    }

    ListModel { id: rows }

    RowLayout {
        Layout.leftMargin: sizes.margin
        Layout.rightMargin: sizes.margin
        spacing: KanteStyle.unit(8)
        BackButton { onClicked: view.back() }
        KanteHeading {
            Layout.fillWidth: true
            level: 2
            elide: Text.ElideRight
            text: Lang.t("Hörverlauf", "Listening history")
        }
    }

    ColumnLayout {
        Layout.fillWidth: true
        Layout.leftMargin: sizes.margin
        Layout.rightMargin: sizes.margin
        visible: view.stale
            || (view.listed || request.shown === "empty") && (view.diary.unread > 0 || view.diary.gone > 0)
        spacing: KanteStyle.unit(6)

        QQC2.Label {
            objectName: "stale"
            textFormat: Text.PlainText
            Layout.fillWidth: true
            visible: view.stale
            wrapMode: Text.WordWrap
            text: Lang.t("Neu laden fehlgeschlagen: %1", "Loading anew failed: %1").arg(request.reason)
        }
        KanteButton {
            objectName: "retryStale"
            visible: view.stale
            text: Lang.t("Erneut versuchen", "Try again")
            onClicked: view.load()
        }

        QQC2.Label {
            objectName: "unread"
            textFormat: Text.PlainText
            Layout.fillWidth: true
            visible: view.diary.unread > 0
            wrapMode: Text.WordWrap
            text: view.unreadText(view.diary.unread)
        }
        KanteButton {
            objectName: "retryUnread"
            visible: view.diary.unread > 0
            enabled: !request.running
            text: Lang.t("Erneut versuchen", "Try again")
            onClicked: view.load()
        }
        QQC2.Label {
            objectName: "gone"
            textFormat: Text.PlainText
            Layout.fillWidth: true
            visible: view.diary.gone > 0
            wrapMode: Text.WordWrap
            color: KanteStyle.mutedTextColor
            text: view.goneText(view.diary.gone)
        }
    }

    Item {
        Layout.fillWidth: true
        Layout.fillHeight: true

        KanteListView {
            id: list
            objectName: "diaryList"
            anchors.fill: parent
            visible: view.listed
            reuseItems: true
            leftMargin: sizes.margin
            rightMargin: sizes.margin
            // Not `bottomMargin`: the bar would end that much before the list does.
            footer: Item { height: sizes.margin }
            readonly property real inner: width - leftMargin - rightMargin
            Wheel { target: list }

            model: rows
            keyNavigationEnabled: false
            section.property: "day"
            section.delegate: KanteSectionLabel {
                required property string section
                readonly property var day: view.diary.days[Number(section)]
                objectName: "day " + section
                width: list.inner
                topPadding: KanteStyle.unit(16)
                bottomPadding: KanteStyle.unit(6)
                text: day ? Days.dayName(day.from, new Date(), view.locale, Lang.de) : ""
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }

            delegate: KanteListRow {
                id: row
                required property int index
                required property string type
                required property int day
                required property int run
                required property int song

                readonly property var heardRun: view.diary.days[day] ? view.runOf(day, run) : null
                readonly property bool head: type === "run"
                readonly property bool opened: head && !!heardRun && !!view.open[Days.key(heardRun)]
                // A head shows the first song's album, or the radio that began with it.
                readonly property var shown: heardRun ? heardRun.songs[head ? 0 : song] : null
                readonly property bool radio: !!heardRun && heardRun.kind === "radio"
                readonly property bool inside: !head && !!heardRun && Days.folds(heardRun)

                property PressGuard press: PressGuard { target: row }

                // The next song in this row does not get the keys.
                ListView.onPooled: {
                    var held = activeFocus
                    focus = false
                    if (held) {
                        list.forceActiveFocus()
                    }
                    press.pooled()
                }

                objectName: type + " " + day + "." + run + (head ? "" : "." + song)
                width: list.inner
                text: !shown ? "" : !head ? shown.title : radio ? Lang.t("Radio", "Radio") : shown.album
                subtitle: !shown ? "" : !head ? shown.artist
                    : (radio ? "" : shown.artist + " · ") + view.songCount(heardRun.songs.length)
                meta: shown ? view.clockOf(shown.at) : ""
                Accessible.description: [subtitle, meta, !head ? "" : opened ? Lang.t("aufgeklappt", "expanded") : Lang.t("zugeklappt", "collapsed")]
                    .filter(function (s) { return s !== "" }).join(", ")
                onClicked: {
                    if (press.stale) {
                        return
                    }
                    if (head) {
                        view.toggle(index)
                        return
                    }
                    view.tap(day, run, song)
                }
                onActiveFocusChanged: {
                    if (activeFocus) {
                        list.currentIndex = index
                        list.positionViewAtIndex(index, ListView.Contain)
                    }
                }
                Keys.onUpPressed: list.step(-1)
                Keys.onDownPressed: list.step(1)

                // The songs of an open album or radio stand in behind their head.
                marker: Item {
                    implicitWidth: cover.x + cover.width
                    implicitHeight: sizes.thumb
                    Cover {
                        id: cover
                        x: row.inside ? sizes.indent : 0
                        width: sizes.thumb
                        height: sizes.thumb
                        app: view.app
                        art: row.shown ? row.shown.cover || null : null
                        // Never another song's picture in a reused row.
                        change: Cover.Change.AtOnce
                        cut: KanteStyle.chamferSmall
                    }
                }
                trailing: Row {
                    visible: row.head
                    spacing: KanteStyle.unit(4)
                    KanteToolButton {
                        objectName: "playRun"
                        display: QQC2.AbstractButton.IconOnly
                        icon.name: "media-playback-start"
                        text: Lang.t("Ab hier abspielen", "Play from here")
                        QQC2.ToolTip.text: text
                        QQC2.ToolTip.visible: hovered
                        onClicked: view.playFrom(row.day, row.run)
                    }
                    KanteIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        width: sizes.arrow
                        height: sizes.arrow
                        iconSource: row.opened ? "arrow-down" : "arrow-right"
                        color: KanteStyle.mutedTextColor
                    }
                }
            }

            /** The keys go a row up or down. */
            function step(by) {
                var to = currentIndex + by
                if (to < 0 || to >= count) {
                    return
                }
                currentIndex = to
                positionViewAtIndex(to, ListView.Contain)
                currentItem.forceActiveFocus(Qt.TabFocusReason)
            }
        }

        LoadState {
            id: request
            objectName: "load"
            app: view.app
            display: !view.missing && !view.kept
            // Songs that are gone were heard: then it is not "nothing".
            emptyTitle: view.diary.gone > 0 ? Lang.t("Nichts anzuzeigen", "Nothing to show")
                : Lang.t("Noch nichts gehört", "Nothing heard yet")
            emptyText: view.diary.gone > 0 ? "" : Lang.t("Navidrome führt für die letzten 90 Tage nichts. Der Verlauf lässt sich dort auch abschalten.",
                              "Navidrome lists nothing for the last 90 days. Its history can also be switched off there.")
            onFinished: function (kind, outcome) {
                if (outcome === "ok" || outcome === "empty") {
                    view.show(JSON.parse(view.app.diary))
                }
            }

            KanteButton {
                objectName: "retry"
                Layout.alignment: Qt.AlignHCenter
                visible: request.shown === "failed" && !request.noServer
                text: Lang.t("Erneut versuchen", "Try again")
                onClicked: view.load()
            }
        }

        KanteEmptyState {
            objectName: "missing"
            anchors.centerIn: parent
            width: request.width
            visible: !!view.missing
            title: !view.missing ? ""
                : view.missing.why === "plain" ? Lang.t("Nur über http", "Over http only")
                : Lang.t("Navidrome ist zu alt", "Navidrome is too old")
            text: !view.missing ? ""
                : view.missing.why === "plain" ? Back.plainAsk(view.missing.detail, Lang.t(true, false))
                : Lang.t("Den Hörverlauf gibt Navidrome erst ab Version 0.64 heraus.",
                         "Navidrome tells the listening history from version 0.64 on.")

            KanteButton {
                objectName: "signInAnyway"
                // Hidden, it must not keep the keys.
                enabled: visible
                visible: !!view.missing && view.missing.why === "plain"
                // Hidden, it takes no room under the text.
                height: visible ? implicitHeight : 0
                text: Lang.t("Trotzdem anmelden", "Sign in anyway")
                Accessible.description: Lang.t("klang merkt sich das für diesen Server.", "klang remembers this for this server.")
                onClicked: view.signInAnyway()
            }
        }
    }
}
