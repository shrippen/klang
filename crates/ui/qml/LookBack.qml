import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "lookback.js" as Back
import "songs.js" as Songs
import "troubles.js" as Troubles

// "Looking back": what was heard in a span, drawn.
//
//   ← Rückblick   [30 Tage] [Dieses Jahr] [2025] [Alles]
//   31 Stunden     214 Songs     26 Tage
//   calendar (weeks × Monday..Sunday)
//   clock              │ songs          narrow: one below the other
//   artists            │ albums
ColumnLayout {
    id: view

    /** The KlangApp object. */
    property var app
    /** The player is the page on top: only then the keys are its. */
    property bool onTop: true
    signal back()
    signal played()
    signal diaryWanted()
    signal albumPicked(string id)
    signal artistPicked(string id)

    /** "month", "year", "last" or "all". */
    property string spanName: "month"
    property var span: ({ from: 0, to: 0 })
    property var heard: ({ first: null, before: null, songCount: 0, songs: [], artists: [], albums: [], hours: [] })

    readonly property bool german: Lang.t(true, false)
    readonly property var sums: Back.sums(heard.hours)
    readonly property var days: Object.keys(sums.days)
    readonly property string fullestDay: days.reduce(function (best, day) {
        return best === "" || view.sums.days[day] > view.sums.days[best] ? day : best
    }, "")
    readonly property var best: heard.songs.slice(0, sizes.songs)
    readonly property var artists: heard.artists.slice(0, sizes.few)
    readonly property var albums: heard.albums.slice(0, sizes.few)
    readonly property var locale: Qt.locale(Lang.t("de_DE", "en_GB"))

    spacing: KanteStyle.unit(12)

    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(20)
        /** From here on two blocks stand side by side. */
        readonly property real broad: KanteStyle.unit(660)
        readonly property real thumb: KanteStyle.unit(36)
        readonly property int cellSmall: KanteStyle.unit(11)
        /** Beside the calendar's cells, for the weekdays. */
        readonly property real weekdayRoom: KanteStyle.unit(34)
        readonly property int cellLarge: KanteStyle.unit(34)
        /** A calendar of up to this many columns needs only one of the two. */
        readonly property int fewWeeks: 10
        readonly property int songs: 10
        readonly property int few: 5
    }

    function show(name) {
        spanName = name
        span = Back.span(name, new Date())
        load.request = app.loadHeard(span.from, span.to, sizes.songs)
    }
    function play(index) {
        app.playFrom(JSON.stringify(best.map(function (song) { return song.id })), index, "next", "welcome")
        played()
    }
    // A tap on one of the songs; "Play all" is `play`.
    function tap(index) {
        Songs.tap(app, best, index)
        played()
    }
    function times(n) { return n + "×" }
    function dayName(iso) {
        var parts = iso.split("-")
        return new Date(parts[0], parts[1] - 1, parts[2], 12).toLocaleDateString(locale, Lang.t("d. MMMM yyyy", "d MMMM yyyy"))
    }
    function compared() {
        if (heard.before === null || heard.before === undefined) {
            return ""
        }
        var more = sums.total - heard.before
        if (Math.abs(more) < 60) {
            return Lang.t("so viel wie davor", "as much as before")
        }
        var by = Back.amount(Math.abs(more), german)
        return more > 0 ? Lang.t(by + " mehr als davor", by + " more than before")
                        : Lang.t(by + " weniger als davor", by + " less than before")
    }

    /** Whose plays the numbers are (`by` of an answer), and what of them is missing. */
    function reckoned(heard) {
        var parts = [counter(heard.by)]
        if (heard.unread === 1) {
            parts.push(Lang.t("1 Wiedergabe fehlt: ihr Song ließ sich nicht laden.", "1 play is missing: its song could not be loaded."))
        } else if (heard.unread > 1) {
            parts.push(Lang.t("%1 Wiedergaben fehlen: ihre Songs ließen sich nicht laden.", "%1 plays are missing: their songs could not be loaded.").arg(heard.unread))
        }
        return parts.join(" ")
    }
    function counter(by) {
        if (by === "navidrome") {
            return Lang.t("Von Navidrome gezählt, aus allen Programmen.", "Counted by Navidrome, from every app.")
        }
        var told = function (said) { return Troubles.told(said, view.app.connection, view.german) }
        var why = {
            tooOld: Lang.t("Navidrome ist älter als 0.64.", "Navidrome is older than 0.64."),
            plain: Lang.t("Über http ist die Anmeldung für Navidromes Liste nicht erlaubt.", "signing in for Navidrome's list over http is not allowed."),
            empty: Lang.t("Navidrome listet keine Wiedergaben.", "Navidrome lists no plays."),
            away: told(Troubles.NO_ANSWER),
            refused: told(Troubles.REFUSED),
            closed: Lang.t("Der Weg /api ist gesperrt, vielleicht durch einen Proxy vor dem Server.", "The way /api is closed, perhaps by a proxy in front of the server."),
            unread: Lang.t("Navidromes Liste war nicht zu lesen.", "Navidrome's list could not be read.")
        }[by]
        return why === undefined ? "" : Lang.t("Nur was klang gespielt hat: ", "Only what klang played: ") + why
    }

    // As in the listening history: the yes to a readable sign-in, for the server set.
    function signInAnyway() {
        var server = JSON.parse(app.settings).navidrome.url
        app.setSetting("navidrome.plain-login-plays", JSON.stringify(server))
        show(spanName)
    }

    Component.onCompleted: show(spanName)
    // The yes may have been given in the listening history meanwhile.
    onVisibleChanged: {
        if (visible && heard.by === "plain") {
            show(spanName)
        }
    }

    Shortcut {
        sequence: "Escape"
        enabled: view.onTop && view.visible
        onActivated: view.back()
    }

    RowLayout {
        Layout.leftMargin: sizes.margin
        Layout.rightMargin: sizes.margin
        spacing: KanteStyle.unit(8)
        BackButton { onClicked: view.back() }
        KanteHeading {
            Layout.fillWidth: true
            level: 2
            elide: Text.ElideRight
            text: Lang.t("Rückblick", "Looking back")
        }
        KanteButton {
            objectName: "diary"
            text: Lang.t("Hörverlauf", "Listening history")
            onClicked: view.diaryWanted()
        }
    }
    Flow {
        Layout.fillWidth: true
        Layout.leftMargin: sizes.margin
        Layout.rightMargin: sizes.margin
        spacing: KanteStyle.unit(6)
        Repeater {
            model: [
                { name: "month", text: Lang.t("30 Tage", "30 days") },
                { name: "year", text: Lang.t("Dieses Jahr", "This year") },
                { name: "last", text: String(new Date().getFullYear() - 1) },
                { name: "all", text: Lang.t("Alles", "All") }
            ]
            KanteChip {
                required property var modelData
                objectName: "span " + modelData.name
                text: modelData.text
                checkable: true
                choice: true
                checked: view.spanName === modelData.name
                onClicked: view.show(modelData.name)
            }
        }
    }

    QQC2.Label {
        objectName: "reckoned"
        Layout.fillWidth: true
        Layout.leftMargin: sizes.margin
        Layout.rightMargin: sizes.margin
        visible: text !== "" && (load.shown === "ok" || load.shown === "empty")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font: KanteStyle.smallFont
        text: view.reckoned(view.heard)
    }
    ColumnLayout {
        Layout.fillWidth: true
        Layout.leftMargin: sizes.margin
        Layout.rightMargin: sizes.margin
        // Once said, not asked again while it loads.
        visible: view.heard.by === "plain" && (load.shown === "ok" || load.shown === "empty")
        spacing: KanteStyle.unit(6)

        QQC2.Label {
            objectName: "plainAsk"
            Layout.fillWidth: true
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            text: parent.visible
                ? Back.plainAsk((JSON.parse(view.app.settings).navidrome || {}).url || "", view.german) : ""
        }
        KanteButton {
            objectName: "signInAnyway"
            text: Lang.t("Trotzdem anmelden", "Sign in anyway")
            Accessible.description: Lang.t("klang merkt sich das für diesen Server.", "klang remembers this for this server.")
            onClicked: view.signInAnyway()
        }
    }
    KanteButton {
        objectName: "retryUnread"
        Layout.leftMargin: sizes.margin
        visible: view.heard.unread > 0
        enabled: !load.running
        text: Lang.t("Erneut versuchen", "Try again")
        onClicked: view.show(view.spanName)
    }

    Item {
        Layout.fillWidth: true
        Layout.fillHeight: true

        Flickable {
            id: scroll
            objectName: "lookBackScroll"
            anchors.fill: parent
            visible: load.shown === "ok"
            clip: true
            leftMargin: sizes.margin
            rightMargin: sizes.margin
            bottomMargin: sizes.margin
            contentWidth: width - leftMargin - rightMargin
            contentHeight: blocks.implicitHeight
            flickableDirection: Flickable.VerticalFlick
            QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
            Wheel { target: scroll }

            GridLayout {
                id: blocks
                width: scroll.contentWidth
                columns: width >= sizes.broad ? 2 : 1
                columnSpacing: KanteStyle.unit(28)
                rowSpacing: KanteStyle.unit(20)

                Numbers {}
                Calendar {}
                Block {
                    title: Lang.t("Tageszeit", "Time of day")
                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: "favouriteHour"
                        Layout.fillWidth: true
                        visible: clock.favourite >= 0
                        wrapMode: Text.Wrap
                        text: Lang.t("Am liebsten um " + clock.favourite + " Uhr", "Most often at " + clock.favourite + ":00")
                    }
                    ClockRing {
                        id: clock
                        objectName: "clock"
                        Layout.alignment: Qt.AlignHCenter
                        hours: view.sums.hoursOfDay
                    }
                }
                Block {
                    objectName: "songs"
                    title: Lang.t("Meistgehörte Songs", "Most played songs")
                    Repeater {
                        model: view.best
                        Ranked {
                            required property int index
                            required property var modelData
                            rowName: "song " + index
                            title: modelData.title
                            about: modelData.artist
                            figure: view.times(modelData.plays)
                            share: modelData.plays / view.best[0].plays
                            art: modelData.cover
                            tip: Lang.t(modelData.plays + " Mal, ", modelData.plays + " times, ") + Back.amount(modelData.seconds, view.german)
                            onPicked: view.tap(index)
                        }
                    }
                    Lost {
                        objectName: "lostSongs"
                        visible: view.best.length === 0
                        text: Lang.t("Der Server kennt diese Songs nicht mehr.", "The server no longer has these songs.")
                    }
                    KanteButton {
                        objectName: "playAll"
                        visible: view.best.length > 0
                        text: Lang.t("Alle " + view.best.length + " abspielen", "Play all " + view.best.length)
                        onClicked: view.play(0)
                    }
                }
                Block {
                    title: Lang.t("Künstler", "Artists")
                    Repeater {
                        model: view.artists
                        Ranked {
                            required property int index
                            required property var modelData
                            rowName: "artist " + index
                            title: modelData.name
                            figure: Back.amount(modelData.seconds, view.german)
                            share: modelData.seconds / view.artists[0].seconds
                            pictured: false
                            tip: Lang.t(modelData.plays + " Songs gehört, ", modelData.plays + " songs heard, ") + figure
                            onPicked: {
                                if (modelData.id !== "") {
                                    view.artistPicked(modelData.id)
                                }
                            }
                        }
                    }
                }
                Block {
                    title: Lang.t("Alben", "Albums")
                    Lost {
                        objectName: "lostAlbums"
                        visible: view.albums.length === 0
                        text: Lang.t("Der Server kennt diese Alben nicht mehr.", "The server no longer has these albums.")
                    }
                    Repeater {
                        model: view.albums
                        Ranked {
                            required property int index
                            required property var modelData
                            rowName: "album " + index
                            title: modelData.name
                            about: modelData.artist
                            figure: Back.amount(modelData.seconds, view.german)
                            share: modelData.seconds / view.albums[0].seconds
                            art: modelData.cover
                            tip: Lang.t(modelData.plays + " Songs gehört, ", modelData.plays + " songs heard, ") + figure
                            onPicked: view.albumPicked(modelData.id)
                        }
                    }
                }
            }
        }
        LoadState {
            id: load
            objectName: "load"
            app: view.app
            readonly property bool never: view.heard.first === null || view.heard.first === undefined
            emptyTitle: never ? Lang.t("Noch nichts zum Zurückblicken", "Nothing to look back on yet")
                              : Lang.t("In dieser Zeit lief nichts", "Nothing played in this time")
            emptyText: never ? Lang.t("klang merkt sich ab jetzt, wann du was hörst. Nach dem ersten Song steht er hier.",
                                      "From now on klang notes when you hear what. The first song will show here.")
                             : ""
            onFinished: function (kind, outcome) {
                if (outcome === "ok" || outcome === "empty") {
                    view.heard = JSON.parse(view.app.heard)
                }
            }
        }
    }

    // A headed block, one column wide.
    component Block: ColumnLayout {
        property string title
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        Layout.alignment: Qt.AlignTop
        spacing: KanteStyle.unit(8)
        KanteSectionLabel {
            Layout.fillWidth: true
            text: parent.title
        }
    }

    // Why a block is empty though music was heard.
    component Lost: QQC2.Label {
        textFormat: Text.PlainText
        Layout.fillWidth: true
        wrapMode: Text.Wrap
    }

    component Numbers: Flow {
        Layout.columnSpan: blocks.columns
        Layout.fillWidth: true
        spacing: KanteStyle.unit(32)
        KanteKpi {
            objectName: "hours"
            readonly property var measured: Back.measure(view.sums.total, view.german)
            value: measured.number
            label: measured.unit.charAt(0).toUpperCase() + measured.unit.slice(1)
            delta: view.compared()
            trend: delta === "" ? 0 : Math.sign(view.sums.total - view.heard.before)
            good: 0
        }
        KanteKpi {
            objectName: "songCount"
            value: String(view.heard.songCount)
            label: Lang.t("Songs", "Songs")
        }
        KanteKpi {
            objectName: "days"
            value: String(view.days.length)
            label: Lang.t("Tage mit Musik", "Days with music")
        }
    }

    component Calendar: ColumnLayout {
        id: block
        Layout.columnSpan: columnsNeeded > sizes.fewWeeks ? blocks.columns : 1
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        Layout.alignment: Qt.AlignTop
        spacing: KanteStyle.unit(8)

        readonly property date last: new Date(Math.min(Date.now(), (view.span.to - 1) * 1000))
        readonly property date first: new Date((view.span.from || view.heard.first || view.span.to) * 1000)
        readonly property int columnsNeeded: Back.weeks(first, last)
        readonly property real fullest: view.fullestDay === "" ? 1 : view.sums.days[view.fullestDay]

        KanteSectionLabel {
            Layout.fillWidth: true
            text: Lang.t("Kalender", "Calendar")
        }
        // In rows as wide as the page, each with its weekdays and months: nothing to scroll.
        Column {
            id: heats
            objectName: "calendar"
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            spacing: KanteStyle.unit(10)

            readonly property var levels: Back.levels(view.sums.days, block.fullest)
            readonly property var tips: {
                var out = {}
                view.days.forEach(function (day) { out[day] = Back.amount(view.sums.days[day], view.german) })
                return out
            }
            readonly property real room: width - sizes.weekdayRoom
            readonly property real gap: 2
            readonly property int perRow: Math.max(1, Math.floor(room / (sizes.cellSmall + gap)))
            readonly property int cell: Math.max(sizes.cellSmall, Math.min(sizes.cellLarge,
                Math.floor(room / Math.min(block.columnsNeeded, perRow)) - gap))

            Accessible.role: Accessible.Grouping
            Accessible.name: Lang.t("Kalender: gehört je Tag", "Calendar: heard by day")
            Accessible.description: view.fullestDay === "" ? "" : Lang.t(
                "An " + view.days.length + " Tagen Musik, am meisten am " + view.dayName(view.fullestDay) + ": ",
                "Music on " + view.days.length + " days, most on " + view.dayName(view.fullestDay) + ": ") + Back.amount(block.fullest, view.german)

            Repeater {
                model: Back.rows(block.first, block.last, heats.perRow)
                KanteCalendarHeatmap {
                    required property var modelData
                    endDate: modelData.end
                    weeks: modelData.weeks
                    firstDayOfWeek: Locale.Monday
                    locale: view.locale
                    cellSize: heats.cell
                    spacing: heats.gap
                    levels: heats.levels
                    tips: heats.tips
                }
            }
        }
        KanteLegend {
            Layout.fillWidth: true
            model: [{ color: KanteStyle.levelColor(0, Back.LEVELS), text: Lang.t("nichts", "nothing") }].concat([1, 2, 3, 4].map(function (level) {
                var up = Back.amount(block.fullest * level / Back.LEVELS, view.german)
                return { color: KanteStyle.levelColor(level, Back.LEVELS), text: Lang.t("bis " + up, "up to " + up) }
            }))
        }
    }

    // One of the most heard: its figure in words and as a bar.
    component Ranked: ColumnLayout {
        id: ranked
        property string rowName
        property string title
        property string about
        property string figure
        property string tip
        /** 0..1 of the first one's. */
        property real share
        property var art: null
        property bool pictured: true
        signal picked()

        Layout.fillWidth: true
        spacing: 0
        KanteListRow {
            objectName: ranked.rowName
            Layout.fillWidth: true
            rule: false
            text: ranked.title
            subtitle: ranked.about
            meta: ranked.figure
            Accessible.description: [ranked.about, ranked.tip].filter(function (s) { return s !== "" }).join(", ")
            onClicked: ranked.picked()
            marker: Cover {
                visible: ranked.pictured
                implicitWidth: ranked.pictured ? sizes.thumb : 0
                implicitHeight: sizes.thumb
                app: view.app
                art: ranked.art || null
                cut: KanteStyle.chamferSmall
            }
            KanteHoverTip { text: ranked.tip }
        }
        KantePolygon {
            readonly property real inset: KanteStyle.unit(12)
            Layout.leftMargin: inset
            Layout.preferredWidth: Math.max(KanteStyle.unit(6), (ranked.width - 2 * inset) * ranked.share)
            Layout.preferredHeight: KanteStyle.unit(4)
            cutTopRight: KanteStyle.chamferSmall > 0 ? KanteStyle.unit(3) : 0
            fillColor: KanteStyle.accentColor
        }
    }
}
