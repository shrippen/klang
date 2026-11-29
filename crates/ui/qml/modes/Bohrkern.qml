import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import ".."

// Bohrkern: the listening history as a core sample. One layer per year, newest on top;
// a layer is as thick as the hours heard that year, its bands are albums by share.
// A tap on a band plays that album; the find log beside the core says what lies there.
//
// Screenshot switch (demo build only): --act dig   opens a band three layers down
ModePage {
    id: page

    title: "Bohrkern"
    thought: t(
        "Ein Lied ist nie nur ein Lied, es ist auch der, der man war, als man es hörte. Die Sammlung als Erdschichten: man blättert nicht, man bohrt. Was tief liegt, ist nicht alt, sondern lange her.",
        "A song is never only a song, it is also who you were when you heard it. The collection as layers of earth: you do not browse, you drill. What lies deep is not old, only long ago.")
    needs: t(
        "klang führt selbst ein Hörprotokoll (Navidrome kennt nur das letzte Mal), zusammengefasst je Jahr und Album.",
        "klang keeps its own listening log (Navidrome only knows the last play), summed per year and album.")

    // Albums below this share of a year melt into one grey band that cannot be played.
    readonly property real minShare: 0.04
    readonly property int minLayer: KanteStyle.unit(30)
    readonly property int extraLayer: KanteStyle.unit(110)
    readonly property int yearColumn: KanteStyle.unit(52)
    readonly property int labelRoom: KanteStyle.unit(80)
    readonly property int playFade: 2
    readonly property int actDepth: 2
    readonly property int wideAt: KanteStyle.unit(640)

    property var layers: []
    readonly property int newestYear: layers.length > 0 ? layers[0].year : 0
    readonly property int oldestYear: layers.length > 0 ? layers[layers.length - 1].year : 0
    property real maxTotal: 1
    property bool historyDone: false
    property string waitFor: ""
    property bool seen: false
    // The band shown in the find log: {layer, band, found}.
    property var pick: null

    function hoursText(h) {
        return h < 10 ? h.toFixed(1) : String(Math.round(h))
    }

    // Rows {year, albumId, hours} become layers {year, total, bands[]}, bands by hours.
    function build(rows) {
        var byYear = {}
        var order = {}
        rows.forEach(function (row) {
            var y = byYear[row.year] || (byYear[row.year] = { year: row.year, total: 0, all: [] })
            y.total += row.hours
            y.all.push(row)
            order[row.albumId] = (order[row.albumId] || 0) + row.hours
        })
        var ranked = Object.keys(order).sort(function (a, b) { return order[b] - order[a] })
        var out = Object.keys(byYear).map(function (key) { return bandsOf(byYear[key], ranked) })
        return out.sort(function (a, b) { return b.year - a.year })
    }

    function bandsOf(year, ranked) {
        var bands = []
        var restHours = 0
        year.all.sort(function (a, b) { return b.hours - a.hours }).forEach(function (row) {
            var share = row.hours / year.total
            if (share < minShare) {
                restHours += row.hours
                return
            }
            var color = KanteStyle.labelColor(KanteStyle.labels[ranked.indexOf(row.albumId) % KanteStyle.labels.length])
            bands.push({ albumId: row.albumId, name: row.album, artist: row.artist, hours: row.hours, share: share, color: color, rest: false })
        })
        if (restHours > 0) {
            bands.push({ albumId: "", name: "", artist: "", hours: restHours, share: restHours / year.total, color: KanteStyle.sunkenColor, rest: true })
        }
        return { year: year.year, total: year.total, bands: bands }
    }

    // Loads the album by its id; `loaded("album")` plays it. A tap while one loads is ignored.
    function dig(layer, band) {
        if (waitFor !== "") {
            return
        }
        pick = { layer: layer, band: band, found: band.rest ? false : null }
        if (band.rest) {
            return
        }
        waitFor = "album"
        app.loadAlbum(band.albumId)
    }

    function albumOf(id) {
        var shelf = app.shelf ? JSON.parse(app.shelf) : []
        for (var i = 0; i < shelf.length; i++) {
            if (shelf[i].id === id) {
                return shelf[i]
            }
        }
        return null
    }

    function weight(layer, band) {
        if (layer.bands[0] === band) {
            return t("Das war dein Jahr mit diesem Album.", "That was your year with this album.")
        }
        if (band.share > 0.12) {
            return t("Es lief oft, aber nicht allein.", "It played often, but not alone.")
        }
        return t("Eine dünne Ader, aber sie ist da.", "A thin vein, but it is there.")
    }

    function neighbours(layer, band) {
        return layer.bands.filter(function (b) { return b !== band && !b.rest }).slice(0, 3).map(function (b) { return b.name }).join(" · ")
    }

    function actDig() {
        var layer = layers[Math.min(actDepth, layers.length - 1)]
        if (layer && !layer.bands[0].rest) {
            dig(layer, layer.bands[0])
        }
    }

    Component.onCompleted: {
        waitFor = "history"
        app.loadHistory()
    }

    // Loads run one after the other: the history first; an album when a band is tapped.
    Connections {
        target: page.app
        function onBusyChanged() {
            if (page.waitFor === "") {
                return
            }
            if (page.app.busy === page.waitFor) {
                page.seen = true
                return
            }
            if (page.app.busy !== "" || !page.seen) {
                return
            }
            page.seen = false
            page.loaded(page.waitFor)
        }
    }

    function loaded(what) {
        // A failed load says why at the top of the page; the mode then claims nothing.
        if (app.failed === what) {
            historyDone = what === "history" ? false : historyDone
            if (what !== "history") {
                pick = { layer: pick.layer, band: pick.band, found: null }
            }
            waitFor = ""
            return
        }
        if (what === "history") {
            var rows = app.history ? JSON.parse(app.history) : []
            layers = build(rows)
            maxTotal = Math.max.apply(null, [1].concat(layers.map(function (l) { return l.total })))
            historyDone = true
            waitFor = ""
            if (layers.length > 0 && window.arg("--act", "") === "dig") {
                actDig()
            }
            return
        }
        waitFor = ""
        var album = albumOf(pick.band.albumId)
        pick = { layer: pick.layer, band: pick.band, found: album !== null }
        if (album === null) {
            return
        }
        var ids = album.songs.map(function (s) { return s.id })
        app.playList(JSON.stringify(ids), playFade)
    }

    // One layer: its year on the left, its bands side by side.
    component Layer: Item {
        id: row

        required property var host
        required property var stratum
        readonly property int bandsWidth: width - host.yearColumn

        implicitHeight: host.minLayer + stratum.total / host.maxTotal * host.extraLayer

        Rectangle {
            width: parent.width
            height: KanteStyle.lineWidth
            color: KanteStyle.mutedTextColor
        }
        QQC2.Label {
            x: 0
            y: KanteStyle.unit(4)
            text: row.stratum.year
            color: KanteStyle.mutedTextColor
            font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
        }
        Row {
            x: row.host.yearColumn
            y: KanteStyle.lineWidth
            height: row.height - KanteStyle.lineWidth
            Repeater {
                model: row.stratum.bands
                delegate: Band {
                    required property var modelData
                    host: row.host
                    stratum: row.stratum
                    band: modelData
                    width: Math.floor(row.bandsWidth * band.hours / row.stratum.total)
                    height: parent.height
                }
            }
        }
    }

    // One band: an album's share of a year. Tap plays it, hover tells what it is.
    component Band: Rectangle {
        id: bandItem

        required property var host
        required property var stratum
        required property var band
        readonly property bool picked: host.pick !== null && host.pick.layer.year === stratum.year && host.pick.band.albumId === band.albumId
        readonly property string words: band.rest
            ? host.t(stratum.year + ": viele kleine Alben, je unter " + Math.round(host.minShare * 100) + " %, zusammen " + host.hoursText(band.hours) + " Stunden",
                     stratum.year + ": many small albums, each under " + Math.round(host.minShare * 100) + " %, together " + host.hoursText(band.hours) + " hours")
            : host.t(stratum.year + ": " + band.name + " (" + band.artist + "), " + host.hoursText(band.hours) + " Stunden, " + Math.round(band.share * 100) + " % des Jahres",
                     stratum.year + ": " + band.name + " (" + band.artist + "), " + host.hoursText(band.hours) + " hours, " + Math.round(band.share * 100) + " % of the year")

        color: band.color
        border.width: picked ? KanteStyle.unit(3) : KanteStyle.lineWidth
        border.color: picked ? KanteStyle.strongTextColor : KanteStyle.backgroundColor
        activeFocusOnTab: !band.rest
        Keys.onReturnPressed: host.dig(stratum, band)
        Keys.onSpacePressed: host.dig(stratum, band)
        Accessible.role: Accessible.Button
        Accessible.name: words

        Rectangle {
            anchors.fill: parent
            color: KanteStyle.tint(KanteStyle.strongTextColor, 0.18)
            visible: bandHover.hovered && !bandItem.band.rest
        }
        QQC2.Label {
            anchors { fill: parent; margins: KanteStyle.unit(6) }
            visible: !bandItem.band.rest && bandItem.width > bandItem.host.labelRoom
            text: bandItem.band.name
            color: KanteStyle.inkOn(bandItem.band.color)
            font: KanteStyle.smallFont
            elide: Text.ElideRight
            verticalAlignment: Text.AlignTop
        }
        KanteHoverTip {
            delay: 400
            text: bandItem.words
        }
        HoverHandler { id: bandHover }
        TapHandler {
            enabled: !bandItem.band.rest
            onTapped: bandItem.host.dig(bandItem.stratum, bandItem.band)
        }
        KanteBrackets { anchors.fill: parent; active: bandItem.activeFocus }
    }

    GridLayout {
        id: grid
        anchors { fill: parent; margins: KanteStyle.unit(16) }
        columns: width >= page.wideAt ? 2 : 1
        columnSpacing: KanteStyle.unit(24)
        rowSpacing: KanteStyle.unit(12)
        visible: page.layers.length > 0

        // The find log: what lies under the tapped band.
        KanteCard {
            Layout.row: 0
            Layout.column: grid.columns - 1
            Layout.preferredWidth: grid.columns === 2 ? KanteStyle.unit(280) : -1
            Layout.fillWidth: grid.columns === 1
            Layout.alignment: Qt.AlignTop
            implicitHeight: log.implicitHeight + KanteStyle.unit(32)
            barColor: page.pick ? page.pick.band.color : KanteStyle.focusColor
            chamfer: KanteStyle.chamferSmall

            ColumnLayout {
                id: log
                anchors { left: parent.left; right: parent.right; top: parent.top; margins: KanteStyle.unit(16) }
                spacing: KanteStyle.unit(6)

                KanteSectionLabel {
                    Layout.fillWidth: true
                    text: page.t("Fundprotokoll", "Find log")
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    visible: page.pick !== null
                    text: page.pick
                        ? page.t("Schicht " + page.pick.layer.year + " · " + (page.newestYear - page.pick.layer.year) + " Jahre tief",
                                 "Layer " + page.pick.layer.year + " · " + (page.newestYear - page.pick.layer.year) + " years deep")
                        : ""
                    color: KanteStyle.mutedTextColor
                    font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    text: page.pick ? (page.pick.band.rest ? page.t("Viele kleine Alben", "Many small albums") : page.pick.band.name)
                        : page.t((page.newestYear - page.oldestYear + 1) + " Jahre, von oben nach unten",
                                 (page.newestYear - page.oldestYear + 1) + " years, top to bottom")
                    color: KanteStyle.strongTextColor
                    font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 1.6)
                    wrapMode: Text.WordWrap
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    text: !page.pick
                        ? page.t("Jede Schicht ist ein Jahr deines Hörens. Tippe auf ein Band im Kern: du hörst, was dort liegt, und siehst, wie viel davon.",
                                 "Every layer is a year of your listening. Tap a band in the core: you hear what lies there and see how much of it.")
                        : page.t(page.pick.band.artist + ". " + page.hoursText(page.pick.band.hours) + " Stunden in diesem Jahr, " + Math.round(page.pick.band.share * 100)
                                 + " Prozent von allem, was du " + page.pick.layer.year + " gehört hast. " + page.weight(page.pick.layer, page.pick.band),
                                 page.pick.band.artist + ". " + page.hoursText(page.pick.band.hours) + " hours this year, " + Math.round(page.pick.band.share * 100)
                                 + " percent of everything you heard in " + page.pick.layer.year + ". " + page.weight(page.pick.layer, page.pick.band))
                    visible: !page.pick || !page.pick.band.rest
                    color: KanteStyle.textColor
                    wrapMode: Text.WordWrap
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    visible: page.pick !== null && page.pick.found === false && !page.pick.band.rest
                    text: page.t("Dieses Album liegt nicht mehr in der Bibliothek.", "This album is no longer in the library.")
                    color: KanteStyle.warningColor
                    wrapMode: Text.WordWrap
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    visible: page.pick !== null && page.neighbours(page.pick.layer, page.pick.band) !== ""
                    text: page.pick ? page.t("Daneben: ", "Beside: ") + page.neighbours(page.pick.layer, page.pick.band) : ""
                    color: KanteStyle.mutedTextColor
                    font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
                    wrapMode: Text.WordWrap
                }
                NowLine {
                    Layout.fillWidth: true
                    Layout.topMargin: KanteStyle.unit(8)
                    visible: page.song !== null
                    status: page.status
                }
            }
        }

        ColumnLayout {
            Layout.row: grid.columns === 2 ? 0 : 1
            Layout.column: 0
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: KanteStyle.unit(6)

            RowLayout {
                Layout.fillWidth: true
                KanteSectionLabel { text: page.t("↑ heute", "↑ today"); Layout.fillWidth: true }
                KanteSectionLabel { text: page.t("Breite = Anteil am Jahr", "Width = share of the year"); horizontalAlignment: Text.AlignRight }
            }

            KanteScrollArea {
                Layout.fillWidth: true
                Layout.fillHeight: true

                Column {
                    width: parent.width
                    Repeater {
                        model: page.layers
                        delegate: Layer {
                            required property var modelData
                            stratum: modelData
                            host: page
                            width: parent.width
                        }
                    }
                    Rectangle {
                        x: page.yearColumn
                        width: parent.width - page.yearColumn
                        height: KanteStyle.lineWidth
                        color: KanteStyle.mutedTextColor
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                KanteSectionLabel { text: page.t("↓ früher", "↓ earlier"); Layout.fillWidth: true }
                KanteSectionLabel { text: page.t("Höhe = gehörte Stunden", "Height = hours heard"); horizontalAlignment: Text.AlignRight }
            }
        }
    }

    KanteEmptyState {
        anchors.centerIn: parent
        width: Math.min(parent.width - KanteStyle.unit(32), KanteStyle.unit(420))
        visible: page.historyDone && page.layers.length === 0
        title: page.t("Noch kein Kern", "No core yet")
        text: page.t(
            "Navidrome kennt nur das letzte Mal, nicht den Verlauf. klang führt deshalb ab jetzt sein eigenes Hörprotokoll. Hör ein paar Wochen, dann wächst hier die erste Schicht.",
            "Navidrome only knows the last play, not the course. So klang keeps its own listening log from now on. Listen for a few weeks and the first layer grows here.")
    }
}
