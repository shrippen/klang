import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "diary.js" as Days
import "songs.js" as Songs

// "Listening history": what Navidrome counted as heard in the last 90 days, day by day. An
// album heard in one go and a stretch of radio are one row each that opens. A tap on a song
// plays the day from there on.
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

    property var diary: ({ days: [], missing: null })
    /** The `Days.key` of each open album or radio. */
    property var open: ({})
    /** Why the server cannot tell; only of the load on screen. */
    readonly property var missing: request.shown === "empty" ? diary.missing : null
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

    function load() {
        request.request = app.loadDiary(JSON.stringify(Days.spans(new Date())))
    }

    function show(fresh) {
        var at = list.contentY
        var again = rows.count > 0
        view.diary = fresh
        rows.clear()
        Days.rows(fresh.days, view.open).forEach(function (row) { rows.append(row) })
        if (again) {
            list.forceLayout()
            list.contentY = at
            list.returnToBounds()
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

    // The yes counts for the server named, as for the rules of playlists.
    function signInAnyway() {
        app.setSetting("navidrome.plain-login", JSON.stringify(view.missing.detail))
        load()
    }

    function songCount(n) {
        return n + " " + (n === 1 ? "Song" : Lang.t("Songs", "songs"))
    }

    function clockOf(at) { return new Date(at * 1000).toLocaleTimeString(view.locale, "HH:mm") }

    Component.onCompleted: load()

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

    Item {
        Layout.fillWidth: true
        Layout.fillHeight: true

        ListView {
            id: list
            objectName: "diaryList"
            anchors.fill: parent
            visible: request.shown === "ok"
            clip: true
            leftMargin: sizes.margin
            rightMargin: sizes.margin
            bottomMargin: sizes.margin
            readonly property real inner: width - leftMargin - rightMargin
            QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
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

                objectName: type + " " + day + "." + run + (head ? "" : "." + song)
                width: list.inner
                text: !shown ? "" : !head ? shown.title : radio ? Lang.t("Radio", "Radio") : shown.album
                subtitle: !shown ? "" : !head ? shown.artist
                    : (radio ? "" : shown.artist + " · ") + view.songCount(heardRun.songs.length)
                meta: shown ? view.clockOf(shown.at) : ""
                Accessible.description: [subtitle, meta, !head ? "" : opened ? Lang.t("aufgeklappt", "expanded") : Lang.t("zugeklappt", "collapsed")]
                    .filter(function (s) { return s !== "" }).join(", ")
                onClicked: head ? view.toggle(index) : view.tap(day, run, song)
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
            display: !view.missing
            failedTitle: Lang.t("Navidrome ist nicht erreichbar", "Navidrome cannot be reached")
            emptyTitle: Lang.t("Noch nichts gehört", "Nothing heard yet")
            emptyText: Lang.t("Navidrome führt für die letzten 90 Tage nichts. Der Verlauf lässt sich dort auch abschalten.",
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
                : view.missing.why === "plain" ? Lang.t("Dein Navidrome (%1) ist nur über http erreichbar. Für den Verlauf muss klang sich dort eigens anmelden und schickt dabei dein Passwort unverschlüsselt. Wer in deinem Netz mitliest, kann es sehen.",
                                                        "Your Navidrome (%1) is reached over http only. The history needs a sign-in of its own, which sends your password unencrypted. Anyone listening in your network can read it.").arg(view.missing.detail)
                : Lang.t("Den Hörverlauf gibt Navidrome erst ab Version 0.64 heraus.",
                         "Navidrome tells the listening history from version 0.64 on.")

            KanteButton {
                objectName: "signInAnyway"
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
