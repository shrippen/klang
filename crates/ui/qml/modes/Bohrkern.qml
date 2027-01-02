import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import QtQuick.Particles
import Kante
import "../lang.js" as Lang
import "../scroll.js" as Scroll
import "../lookback.js" as Back
import ".."

// Bohrkern: the listening history as a core sample. One layer per year, newest on top;
// a layer is as thick as the hours heard that year, its bands are albums by share.
// A tap on a band plays that album; the find log beside the core says what lies there.
// A drill shaft runs down to the band that is heard. When its album ends, the drill goes on
// to the top band of the next layer down, so the music never stops.
// Bands are rock drawn by shaders/bohrkern-rock.frag.
//
// Screenshot switch (demo build only): --act dig   opens a band three layers down
ModePage {
    id: page

    title: "Bohrkern"
    thought: t(
        "Ein Lied ist nie nur ein Lied, es ist auch der, der man war, als man es hörte. Die Sammlung als Erdschichten: man blättert nicht, man bohrt. Was tief liegt, ist nicht alt, sondern lange her.",
        "A song is never only a song, it is also who you were when you heard it. The collection as layers of earth: you do not browse, you drill. What lies deep is not old, only long ago.")
    needs: t(
        "Dein Hörverlauf je Jahr und Album: Navidromes Wiedergaben und klangs Protokoll.",
        "Your listening history per year and album: Navidrome's plays and klang's log.")

    // Albums below this share of a year melt into one grey band that cannot be played.
    readonly property real minShare: 0.04
    /** So many of a year's most heard albums are bands of their own, however small: heard
     *  broadly, no album may reach `minShare`. */
    readonly property int ownBands: 6
    /** An album's band is at least this wide to be hit, in a narrow core a twelfth of it, and
     *  with more bands than that an equal share of it. */
    readonly property int hitWidth: KanteStyle.unit(24)
    readonly property int leastParts: 12
    /** The last `history`, for what it lacks ({by, unread}). */
    property var told: ({})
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
    // The band shown in the find log: {layer, band, found}.
    property var pick: null
    // The band heard now, {layer, band, lastId}, and the one the drill reaches next,
    // {layer, band, ids, lastId}; null when there is none.
    property var current: null
    property var coming: null
    property real clock: 0
    property real beat: 0
    readonly property bool alive: song !== null && !paused
    readonly property string songId: song ? song.id : ""
    readonly property int beatMs: 380
    readonly property int shaftMs: 900
    readonly property real seedRange: 1000
    readonly property real maxTilt: 0.06
    readonly property real edgeShade: 0.32
    readonly property color restRock: Qt.tint(KanteStyle.backgroundColor, KanteStyle.sunkenColor)

    function seedOf(text) {
        var h = 0
        for (var i = 0; i < text.length; i++) {
            h = (Math.imul(h, 31) + text.charCodeAt(i)) | 0
        }
        return (h >>> 0) % seedRange / seedRange
    }

    function hoursText(h) {
        return h < 10 ? h.toFixed(1) : String(Math.round(h))
    }

    // Rows {year, albumId, album, artist, hours, state, trackIds} become layers {year, total, bands[]}, bands by hours.
    function build(rows) {
        var byYear = {}
        var order = {}
        rows.forEach(function (row) {
            var y = byYear[row.year] || (byYear[row.year] = { year: row.year, total: 0, all: [] })
            y.total += row.hours
            y.all.push(row)
            if (row.albumId !== "") {
                order[row.albumId] = (order[row.albumId] || 0) + row.hours
            }
        })
        var ranked = Object.keys(order).sort(function (a, b) { return order[b] - order[a] })
        var out = Object.keys(byYear).map(function (key) { return bandsOf(byYear[key], ranked) })
        return out.sort(function (a, b) { return b.year - a.year })
    }

    function bandsOf(year, ranked) {
        var bands = []
        var restHours = 0
        var albums = 0
        year.all.sort(function (a, b) { return b.hours - a.hours }).forEach(function (row) {
            var share = row.hours / year.total
            // Without an album: a year's albums too small to be named.
            if (row.albumId === "" || (share < minShare && albums >= ownBands)) {
                restHours += row.hours
                return
            }
            albums++
            var color = KanteStyle.labelColor(KanteStyle.labels[ranked.indexOf(row.albumId) % KanteStyle.labels.length])
            bands.push({ albumId: row.albumId, name: row.album, artist: row.artist, hours: row.hours, share: share, color: color, rest: false, state: row.state, trackIds: row.trackIds })
        })
        if (restHours > 0) {
            bands.push({ albumId: "", name: "", artist: "", hours: restHours, share: restHours / year.total, color: KanteStyle.sunkenColor, rest: true, state: "ok", trackIds: [] })
        }
        return { year: year.year, total: year.total, bands: bands }
    }

    // The bands' widths by share, but each album's wide enough to hit; what that takes comes
    // from the grey, without enough of it from the widest.
    function bandWidths(layer, room) {
        var least = Math.min(hitWidth, Math.floor(room / Math.max(leastParts, layer.bands.length)))
        var bands = layer.bands
        var widths = bands.map(function (b) { return Math.floor(room * b.hours / layer.total) })
        var lacking = 0
        widths.forEach(function (width, i) {
            if (!bands[i].rest && width < least) {
                lacking += least - width
                widths[i] = least
            }
        })
        var donors = widths.map(function (width, i) { return i })
        donors.sort(function (a, b) { return bands[b].rest - bands[a].rest || widths[b] - widths[a] })
        donors.forEach(function (i) {
            var given = Math.max(0, Math.min(lacking, widths[i] - least))
            widths[i] -= given
            lacking -= given
        })
        return widths
    }

    // Plays the album of the band: its tracks came with the history. A tap on the rest, an
    // album the server no longer has (found false) or one that failed to load (found null)
    // plays nothing.
    function dig(layer, band) {
        var ids = band.trackIds
        var found = band.rest ? false : band.state === "failed" ? null : band.state === "ok" && ids.length > 0
        pick = { layer: layer, band: band, found: found }
        if (found !== true) {
            return
        }
        app.playList(JSON.stringify(ids), playFade, "next")
        current = { layer: layer, band: band, lastId: ids[ids.length - 1] }
        coming = null
        prepare()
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

    function loadHistory() {
        told = {}
        historyLoad.request = app.loadHistory(JSON.stringify(Back.years(new Date())))
    }

    Component.onCompleted: loadHistory()

    // The history brings every album with its tracks. A failed load says why at the top of
    // the page; the mode then claims nothing.
    LoadState {
        id: historyLoad
        app: page.app
        history: true
        // Loading anew leaves the core in sight.
        display: page.layers.length === 0 || shown !== "loading"
        emptyTitle: page.t("Noch kein Kern", "No core yet")
        emptyText: emptyNote.words || page.t(
            "Noch ist kein Hören gezählt. Hör ein paar Wochen, dann wächst hier die erste Schicht.",
            "No listening is counted yet. Listen for a few weeks and the first layer grows here.")
        onFinished: function (kind, outcome) { page.onHistory(outcome) }

        HistoryNote {
            id: emptyNote
            Layout.fillWidth: true
            visible: historyLoad.shown === "empty"
            app: page.app
            told: page.told
            worded: false
            stage: page
            onAgreed: page.loadHistory()
        }
    }

    HistoryNote {
        id: filledNote
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: page.margin; topMargin: page.headRoom }
        z: 1
        visible: historyLoad.shown === "ok" && words !== ""
        app: page.app
        told: page.told
        stage: coreScroll
        onAgreed: page.loadHistory()
    }

    function onHistory(outcome) {
        if (outcome === "failed") {
            return
        }
        told = app.history ? JSON.parse(app.history) : {}
        layers = build(told.rows || [])
        maxTotal = Math.max.apply(null, [1].concat(layers.map(function (l) { return l.total })))
        readAnew()
        if (layers.length > 0 && window.arg("--act", "") === "dig") {
            actDig()
        }
    }

    // `held` (a layer and a band of it) as the layers now have it, by year and album; null
    // where the album is gone.
    function inLayers(held) {
        var layer = layers.find(function (l) { return l.year === held.layer.year })
        var band = layer && layer.bands.find(function (b) { return !b.rest && b.albumId === held.band.albumId })
        return band ? Object.assign({}, held, { layer: layer, band: band }) : null
    }

    // After loading anew: the find log, the drill and what is lined up show the new numbers.
    function readAnew() {
        if (pick !== null) {
            pick = inLayers(pick)
        }
        if (current === null) {
            return
        }
        // An album gone from the layers still plays out.
        current = inLayers(current) || current
        // Queued with the last song's start: that one stays.
        if (coming !== null && songId === current.lastId) {
            coming = inLayers(coming) || coming
            return
        }
        coming = null
        prepare()
    }

    // The top band of the next layer down that is another album, or null at the bottom.
    function nextBand(from) {
        var at = 0
        while (at < layers.length && layers[at].year !== from.layer.year) {
            at++
        }
        for (var i = at + 1; i < layers.length; i++) {
            var band = layers[i].bands[0]
            if (!band.rest && band.albumId !== from.band.albumId) {
                return { layer: layers[i], band: band }
            }
        }
        return null
    }

    // Lines up the album under the drill, so it can be queued without a gap.
    function prepare() {
        var next = nextBand(current)
        if (next === null || next.band.state !== "ok" || next.band.trackIds.length === 0) {
            return
        }
        var ids = next.band.trackIds
        coming = { layer: next.layer, band: next.band, ids: ids, lastId: ids[ids.length - 1] }
        queueNext()
    }

    // The next album follows once the last song of this one has started.
    function queueNext() {
        if (coming !== null && current !== null && songId === current.lastId) {
            app.queueList(JSON.stringify(coming.ids))
        }
    }

    function layerTop(year) {
        var y = 0
        for (var i = 0; i < layers.length && layers[i].year !== year; i++) {
            y += minLayer + layers[i].total / maxTotal * extraLayer
        }
        return y
    }

    // When the next band's first song starts the drill is there: the find log follows it.
    function followOn() {
        if (current === null || song === null) {
            return
        }
        if (coming !== null && song.albumId === coming.band.albumId) {
            current = { layer: coming.layer, band: coming.band, lastId: coming.lastId }
            pick = { layer: coming.layer, band: coming.band, found: true }
            coming = null
            coreScroll.scrollTo(layerTop(pick.layer.year) - KanteStyle.unit(40), false)
            prepare()
        }
        if (song.albumId !== current.band.albumId) {
            current = null
            coming = null
            return
        }
        queueNext()
    }

    onSongIdChanged: followOn()

    FrameAnimation {
        running: page.alive && page.visible && page.current !== null
        onTriggered: page.clock += frameTime
    }
    Connections {
        target: page.app
        function onBeatsChanged() {
            beatFall.restart()
        }
    }
    NumberAnimation {
        id: beatFall
        target: page
        property: "beat"
        from: 1
        to: 0
        duration: page.beatMs
        easing.type: Easing.OutCubic
    }

    // One layer: its year on the left, its bands side by side.
    component Layer: Item {
        id: row

        required property var host
        required property var stratum
        readonly property int bandsWidth: width - host.yearColumn
        readonly property var widths: host.bandWidths(stratum, bandsWidth)

        implicitHeight: host.minLayer + stratum.total / host.maxTotal * host.extraLayer

        Rectangle {
            width: parent.width
            height: KanteStyle.lineWidth
            color: KanteStyle.mutedTextColor
        }
        QQC2.Label {
            textFormat: Text.PlainText
            x: 0
            y: KanteStyle.unit(4)
            text: row.stratum.year
            color: KanteStyle.mutedTextColor
            font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
        }
        Row {
            id: strata
            x: row.host.yearColumn
            y: KanteStyle.lineWidth
            height: row.height - KanteStyle.lineWidth
            Repeater {
                model: row.stratum.bands
                delegate: Band {
                    required property var modelData
                    required property int index
                    objectName: "band " + modelData.albumId
                    host: row.host
                    layerY: row.y + KanteStyle.lineWidth
                    stratum: row.stratum
                    band: modelData
                    width: row.widths[index]
                    height: parent.height
                }
            }
        }

        // The core is round: dark at both edges, light in the middle.
        Rectangle {
            x: row.host.yearColumn
            y: KanteStyle.lineWidth
            width: row.bandsWidth
            height: row.height - KanteStyle.lineWidth
            enabled: false
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: Qt.rgba(0, 0, 0, row.host.edgeShade) }
                GradientStop { position: 0.16; color: "transparent" }
                GradientStop { position: 0.84; color: "transparent" }
                GradientStop { position: 1; color: Qt.rgba(0, 0, 0, row.host.edgeShade) }
            }
        }
    }

    // Rock in an album's colour (shaders/bohrkern-rock.frag).
    component Rock: ShaderEffect {
        property color tone: KanteStyle.sunkenColor
        property real time: 0
        property real tilt: 0
        property real seed: 0
        property real grit: 1
        property real glow: 0
        property real hover: 0
        property size size: Qt.size(width, height)
        property color rock: tone
        property color dark: Qt.darker(tone, 2.2)
        property color light: Qt.lighter(tone, 1.9)
        // A band is drawn once and kept as a texture; only the heard one is redrawn.
        layer.enabled: true
        fragmentShader: "qrc:/klang/shaders/bohrkern-rock.frag.qsb"
    }

    // One band: an album's share of a year. Tap plays it, hover tells what it is. The band
    // that is heard glows with the music; a drill shaft runs down to it and dust falls.
    component Band: Item {
        id: bandItem

        required property var host
        required property var stratum
        required property var band
        required property real layerY
        readonly property bool picked: host.pick !== null && host.pick.layer.year === stratum.year && host.pick.band.albumId === band.albumId
        readonly property real seed: host.seedOf(band.albumId + stratum.year)
        readonly property real heard: picked ? (host.alive ? 0.4 + host.app.level * 0.6 + host.beat * 0.2 : 0.3) : 0
        readonly property string words: band.rest
            ? host.t(stratum.year + ": viele kleine Alben, je unter " + Math.round(host.minShare * 100) + " %, zusammen " + host.hoursText(band.hours) + " Stunden",
                     stratum.year + ": many small albums, each under " + Math.round(host.minShare * 100) + " %, together " + host.hoursText(band.hours) + " hours")
            : host.t(stratum.year + ": " + band.name + " (" + band.artist + "), " + host.hoursText(band.hours) + " Stunden, " + Math.round(band.share * 100) + " % des Jahres",
                     stratum.year + ": " + band.name + " (" + band.artist + "), " + host.hoursText(band.hours) + " hours, " + Math.round(band.share * 100) + " % of the year")

        activeFocusOnTab: !band.rest
        Keys.onReturnPressed: host.dig(stratum, band)
        Keys.onSpacePressed: host.dig(stratum, band)
        Accessible.role: Accessible.Button
        Accessible.name: words

        Rock {
            anchors.fill: parent
            tone: bandItem.band.rest ? bandItem.host.restRock : bandItem.band.color
            time: bandItem.picked ? bandItem.host.clock : 0
            tilt: (bandItem.seed - 0.5) * 2 * bandItem.host.maxTilt
            seed: bandItem.seed
            grit: bandItem.band.rest ? 0.4 : 1
            glow: bandItem.heard
            hover: bandHover.hovered && !bandItem.band.rest ? 1 : 0
        }

        // The cut between bands, and a frame around the picked one.
        Rectangle {
            anchors.fill: parent
            color: "transparent"
            border.width: bandItem.picked ? KanteStyle.unit(3) : KanteStyle.lineWidth
            border.color: bandItem.picked ? KanteStyle.strongTextColor : KanteStyle.backgroundColor
        }

        // The drill: a shaft from the top of the core to the band, a bit that pulses.
        Rectangle {
            x: (parent.width - width) / 2
            y: -height
            width: KanteStyle.unit(4)
            height: bandItem.picked ? bandItem.layerY : 0
            visible: height > 0
            Behavior on height { NumberAnimation { duration: bandItem.host.shaftMs; easing.type: Easing.InOutCubic } }
            gradient: Gradient {
                GradientStop { position: 0; color: "transparent" }
                GradientStop { position: 1; color: KanteStyle.strongTextColor }
            }
        }
        Rectangle {
            readonly property real bit: KanteStyle.unit(10) + (bandItem.host.alive ? bandItem.host.app.level * KanteStyle.unit(18) : 0)
            x: (parent.width - width) / 2
            y: -height / 2
            width: bit
            height: bit
            radius: bit / 2
            color: KanteStyle.strongTextColor
            opacity: 0.45
            visible: bandItem.picked
        }

        Loader {
            anchors.fill: parent
            active: bandItem.picked && bandItem.host.alive
            sourceComponent: ParticleSystem {
                Emitter {
                    id: dust
                    x: parent.width / 2
                    y: 0
                    emitRate: 18
                    lifeSpan: 900
                    lifeSpanVariation: 300
                    size: KanteStyle.unit(3)
                    sizeVariation: KanteStyle.unit(2)
                    velocity: AngleDirection { angle: 90; angleVariation: 80; magnitude: 50; magnitudeVariation: 25 }
                }
                Gravity { angle: 90; magnitude: 140 }
                ItemParticle {
                    fade: true
                    delegate: Rectangle {
                        width: KanteStyle.unit(3)
                        height: KanteStyle.unit(3)
                        color: Qt.lighter(bandItem.band.color, 1.5)
                    }
                }
                Connections {
                    target: bandItem.host.app
                    function onBeatsChanged() {
                        dust.burst(4)
                    }
                }
            }
        }

        QQC2.Label {
            textFormat: Text.PlainText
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
        objectName: "content"
        anchors {
            fill: parent
            margins: page.margin
            topMargin: page.headRoom + (filledNote.visible ? filledNote.height + KanteStyle.unit(8) : 0)
        }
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
                Rock {
                    Layout.fillWidth: true
                    Layout.preferredHeight: KanteStyle.unit(40)
                    visible: page.pick !== null && !page.pick.band.rest
                    tone: page.pick ? page.pick.band.color : KanteStyle.sunkenColor
                    time: page.clock
                    seed: page.pick ? page.seedOf(page.pick.band.albumId + page.pick.layer.year) : 0
                    glow: page.alive ? 0.3 + page.app.level * 0.6 : 0.3
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    Layout.fillWidth: true
                    visible: page.pick !== null
                    text: page.pick
                        ? page.t("Schicht " + page.pick.layer.year + " · " + Lang.count(page.newestYear - page.pick.layer.year, "Jahr", "Jahre") + " tief",
                                 "Layer " + page.pick.layer.year + " · " + Lang.count(page.newestYear - page.pick.layer.year, "year", "years") + " deep")
                        : ""
                    color: KanteStyle.mutedTextColor
                    font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    Layout.fillWidth: true
                    text: page.pick ? (page.pick.band.rest ? page.t("Viele kleine Alben", "Many small albums") : page.pick.band.name)
                        : page.t(Lang.count(page.newestYear - page.oldestYear + 1, "Jahr", "Jahre") + ", von oben nach unten",
                                 Lang.count(page.newestYear - page.oldestYear + 1, "year", "years") + ", top to bottom")
                    color: KanteStyle.strongTextColor
                    font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 1.6)
                    wrapMode: Text.WordWrap
                }
                QQC2.Label {
                    textFormat: Text.PlainText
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
                    textFormat: Text.PlainText
                    Layout.fillWidth: true
                    visible: page.pick !== null && page.pick.found === false && !page.pick.band.rest
                    text: page.t("Dieses Album liegt nicht mehr in der Bibliothek.", "This album is no longer in the library.")
                    color: KanteStyle.warningColor
                    wrapMode: Text.WordWrap
                }
                QQC2.Label {
                    textFormat: Text.PlainText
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
                KanteSectionLabel { text: page.t("↑ heute", "↑ today") }
                KanteSectionLabel {
                    Layout.fillWidth: true
                    text: page.t("Breite = Anteil am Jahr, Schmales aufgeweitet", "Width = share of the year, thin ones widened")
                    horizontalAlignment: Text.AlignRight
                    wrapMode: Text.WordWrap
                }
            }

            KanteScrollArea {
                id: coreScroll
                objectName: "stage"
                wheelLines: Qt.styleHints.wheelScrollLines
                lineHeight: Scroll.LINE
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
}
