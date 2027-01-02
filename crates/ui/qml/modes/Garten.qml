import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import QtQuick.Particles
import Kante
import "../lang.js" as Lang
import "../scroll.js" as Scroll
import ".."
import "../colors.js" as Colors

// Garten: every album is a plant. Height is how often it was heard, a blossom means heard
// in the last two months, a bud in the last 200 days, brown and leaning means long ago.
// The plants are the most played albums and the last heard.
// A tap waters the plant: the album plays and the plant blooms. When an album ends, the
// thirstiest plant that is left gets the next water, so the music never stops.
// Plants are drawn by shaders/garten-plant.frag and sway in the wind; the air is
// shaders/garten-ground.frag. Playing plants breathe with the music and shed pollen.
//
// Screenshot switch (demo build only): --act water   waters the driest plant
ModePage {
    id: page

    title: "Garten"
    thought: t(
        "Eine Sammlung ist kein Lager, sie ist eine Beziehung. Was du hörst, wächst; was du vergisst, verdorrt, ohne zu verschwinden. Der Garten zeigt nicht, was du hast, er zeigt, worum du dich kümmerst.",
        "A collection is not a warehouse, it is a relationship. What you hear grows; what you forget withers without vanishing. The garden does not show what you have, it shows what you care for.")
    needs: t(
        "Wiedergabezähler und letztes Hördatum je Album aus Navidrome.",
        "Play count and last played date per album from Navidrome.")

    // The bars under a plant that plays and one that is next: apart in any theme.
    readonly property color playingColor: KanteStyle.dataColor(0)
    readonly property color queuedColor: KanteStyle.dataColor(1)
    readonly property int bloomDays: 60
    readonly property int budDays: 200
    readonly property int dryDays: 600
    // The most played, and the last heard: the most played alone may all be old.
    readonly property int shelfSize: 40
    readonly property var orders: ["frequent", "recent"]
    readonly property int waterFade: 3
    readonly property int minCell: KanteStyle.unit(150)
    readonly property var petals: ["red", "orange", "purple", "blue", "cyan"]

    property var often: []
    property var lately: []
    readonly property var albums: often.concat(lately)
    property real bedTop: 0
    property real bedHeight: 0
    // Albums watered here: id -> true. They count as heard today.
    property var watered: ({})
    // The album watered last and the one lined up behind it; null when neither.
    property var current: null
    property var upNext: null

    // Seconds of wind. Runs while music plays; an idle or paused garden stands still and costs nothing.
    property real clock: 0
    // 1 on a beat, falling to 0.
    property real beat: 0
    readonly property bool alive: song !== null && !paused
    readonly property string songId: song ? song.id : ""
    readonly property int airScale: 4
    readonly property int beatMs: 380
    readonly property real baseSway: 1.6
    readonly property real musicSway: 5

    function daysOf(a) {
        if (watered[a.id]) {
            return 0
        }
        return a.lastDays === null || a.lastDays === undefined ? dryDays : a.lastDays
    }

    readonly property int maxPlays: {
        var best = 1
        for (var i = 0; i < albums.length; i++) {
            best = Math.max(best, albums[i].plays)
        }
        return best
    }
    // Eased: one album played a thousand times would make stubs of all others.
    function vigorOf(plays, most) {
        return Math.sqrt(Math.min(1, plays / most))
    }
    readonly property int bloomCount: count(function (d) { return d < bloomDays })
    readonly property int dryCount: count(function (d) { return d >= budDays })

    function count(test) {
        var n = 0
        for (var i = 0; i < albums.length; i++) {
            n += test(daysOf(albums[i])) ? 1 : 0
        }
        return n
    }

    function water(a) {
        current = a
        upNext = null
        app.playList(JSON.stringify(idsOf(a)), waterFade, "next")
        markWatered(a)
    }

    function idsOf(a) {
        return a.songs.map(function (s) { return s.id })
    }

    function markWatered(a) {
        var next = Object.assign({}, watered)
        next[a.id] = true
        watered = next
    }

    // The driest plant that is not watered yet and has songs.
    function thirstiest() {
        var best = null
        for (var i = 0; i < albums.length; i++) {
            var a = albums[i]
            if (watered[a.id] || a.songs.length === 0) {
                continue
            }
            if (best === null || daysOf(a) > daysOf(best)) {
                best = a
            }
        }
        return best
    }

    // Keeps the music going: when the last song of a watered album starts, the next
    // thirsty plant is queued; when its first song starts, it counts as watered.
    function followOn() {
        if (current === null || song === null) {
            return
        }
        if (upNext !== null && song.albumId === upNext.id) {
            current = upNext
            upNext = null
            markWatered(current)
        }
        if (song.albumId !== current.id) {
            current = null
            upNext = null
            return
        }
        var last = current.songs[current.songs.length - 1]
        if (song.id !== last.id || upNext !== null) {
            return
        }
        upNext = thirstiest()
        if (upNext !== null) {
            app.queueList(JSON.stringify(idsOf(upNext)))
        }
    }

    onSongIdChanged: followOn()

    FrameAnimation {
        running: page.alive && page.visible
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

    // The act: water the plant that has waited longest.
    function actWater() {
        var driest = null
        for (var i = 0; i < albums.length; i++) {
            if (driest === null || daysOf(albums[i]) > daysOf(driest)) {
                driest = albums[i]
            }
        }
        if (driest !== null) {
            water(driest)
        }
    }

    Component.onCompleted: load.request = app.loadShelf(orders[0], shelfSize)

    // The shelf is ours once the load that began here has finished. A failed load leaves the
    // `shelf` as an earlier load left it: the garden must not read it, and shows the failure.
    LoadState {
        id: load
        app: page.app
        z: 1
        emptyTitle: page.t("Noch nichts gepflanzt", "Nothing planted yet")
        emptyText: page.t("Sobald deine Bibliothek Alben mit Wiedergaben hat, wachsen sie hier.", "Once your library has albums with plays, they grow here.")
        onFinished: function (kind, outcome) {
            if (outcome === "failed") {
                return
            }
            page.often = JSON.parse(page.app.shelf)
            late.request = page.app.loadShelf(page.orders[1], page.shelfSize)
            if (page.window.arg("--act", "") === "water") {
                page.actWater()
            }
        }
    }

    // The second load only adds; without it the garden stays as it is.
    LoadState {
        id: late
        app: page.app
        display: false
        onFinished: function (kind, outcome) {
            if (outcome !== "ok") {
                return
            }
            var here = page.albums.map(function (a) { return a.id })
            page.lately = JSON.parse(page.app.shelf).filter(function (a) { return here.indexOf(a.id) < 0 })
        }
    }

    // One plant with its label: a shader drawing and three lines of text.
    component Plant: Item {
        id: plant

        required property var host
        required property var modelData
        required property int index
        readonly property var album: modelData
        readonly property int days: host.daysOf(album)
        readonly property real vigor: host.vigorOf(album.plays, host.maxPlays)
        readonly property real dry: Math.min(1, days / host.dryDays)
        readonly property bool playing: host.song !== null && host.song.albumId === album.id
        readonly property bool queued: host.upNext !== null && host.upNext.id === album.id
        readonly property color blossom: KanteStyle.labelColor(host.petals[index % host.petals.length])
        readonly property string note: {
            if (queued) {
                return host.t("kommt als Nächstes", "watered next")
            }
            if (album.lastDays === null && !host.watered[album.id]) {
                return host.t("nie gehört", "never heard")
            }
            if (days === 0) {
                return host.t("eben gegossen", "just watered")
            }
            if (days < host.bloomDays) {
                return host.t("blüht · vor " + Lang.count(days, "Tag", "Tagen"), "in bloom · " + Lang.count(days, "day", "days") + " ago")
            }
            if (days < host.budDays) {
                return host.t("Knospe · vor " + Lang.count(days, "Tag", "Tagen"), "bud · " + Lang.count(days, "day", "days") + " ago")
            }
            return host.t("trocken · seit " + Lang.count(days, "Tag", "Tagen"), "dry · for " + Lang.count(days, "day", "days"))
        }

        readonly property int viewW: 120
        readonly property int viewH: 150
        readonly property int groundY: 146
        readonly property int fullHeight: 96
        readonly property int minHeight: 34
        readonly property int maxLean: 34
        readonly property int growMs: 1600
        readonly property int rainMs: 2600
        readonly property real hoverGlow: 0.25
        // How much of the card shows over the garden's air.
        readonly property real cardShare: 0.55
        readonly property real playGlow: 0.5

        // A KanteCard (a Shape) is not clipped by the scroll area once it lies wholly outside
        // it, so a plant out of view hides its card.
        readonly property bool inView: y + height > host.bedTop && y < host.bedTop + host.bedHeight

        // What the shader shows glides to what the data says (a watered plant opens).
        property real dryShown: dry
        property real bloomShown: days < host.bloomDays ? 1 : 0
        property real budShown: days >= host.bloomDays && days < host.budDays ? 1 : 0
        property real drip: 0
        Behavior on dryShown { NumberAnimation { duration: plant.growMs; easing.type: Easing.InOutQuad } }
        Behavior on bloomShown { NumberAnimation { duration: plant.growMs; easing.type: Easing.OutBack } }
        Behavior on budShown { NumberAnimation { duration: plant.growMs } }

        readonly property bool live: playing || drip > 0 || hover.hovered
        readonly property bool wet: host.watered[album.id] === true
        onWetChanged: {
            if (wet) {
                rain.restart()
            }
        }
        NumberAnimation on drip {
            id: rain
            running: false
            from: 0
            to: 1
            duration: plant.rainMs
        }

        // Where the blossom sits on screen, for the pollen.
        readonly property real fit: Math.min(art.width / viewW, art.height / viewH)
        readonly property real topX: art.x + (art.width - viewW * fit) / 2 + (viewW / 2 + dry * maxLean) * fit
        readonly property real topY: art.y + art.height - viewH * fit + (groundY - minHeight - vigor * fullHeight) * fit

        activeFocusOnTab: true
        Keys.onReturnPressed: host.water(album)
        Keys.onSpacePressed: host.water(album)
        Accessible.role: Accessible.Button
        Accessible.name: album.name + ", " + album.artist + ", " + note

        KanteCard {
            anchors.fill: parent
            visible: plant.inView
            color: Qt.rgba(KanteStyle.cardColor.r, KanteStyle.cardColor.g, KanteStyle.cardColor.b, KanteStyle.cardColor.a * plant.cardShare)
            barColor: plant.playing ? page.playingColor : plant.queued ? page.queuedColor : "transparent"
            chamfer: KanteStyle.chamferSmall
            interactive: true
        }

        // A stem that leans with dryness, leaves that come with listening, a blossom or bud on top.
        ShaderEffect {
            id: art
            objectName: "art"
            anchors { left: parent.left; right: parent.right; top: parent.top; topMargin: KanteStyle.unit(8) }
            height: KanteStyle.unit(150)
            visible: plant.inView

            // Only the plant that moves (heard, watered, under the pointer) is redrawn each frame.
            property real time: plant.live ? plant.host.clock : 0
            property real vigor: plant.vigor
            property real dry: plant.dryShown
            property real bloom: plant.bloomShown
            property real bud: plant.budShown
            property real sway: plant.host.baseSway + (plant.playing ? plant.host.app.level * plant.host.musicSway : 0)
            property real pulse: plant.playing ? Math.max(plant.host.beat, plant.host.app.low) : 0
            property real glow: plant.playing ? plant.playGlow + plant.host.app.level * 0.5 : hover.hovered ? plant.hoverGlow : 0
            property real drip: plant.drip
            property real seed: ((plant.index * 0.137) % 1)
            property size size: Qt.size(width, height)
            property color green: Colors.mix(KanteStyle.labelColor("green"), KanteStyle.revisionColor("goldenrod"), plant.dryShown)
            property color petal: plant.blossom
            property color heart: KanteStyle.labelColor("yellow")
            property color soil: KanteStyle.mutedTextColor
            property color water: KanteStyle.labelColor("cyan")
            layer.enabled: true
            fragmentShader: "qrc:/klang/shaders/garten-plant.frag.qsb"
        }

        // Pollen lifts off the blossom of the plant that is heard, a puff on each beat.
        Loader {
            anchors.fill: parent
            active: plant.playing && plant.inView && !plant.host.paused
            sourceComponent: ParticleSystem {
                Emitter {
                    id: pollen
                    x: plant.topX
                    y: plant.topY
                    emitRate: 5
                    lifeSpan: 2600
                    lifeSpanVariation: 800
                    size: 3
                    sizeVariation: 2
                    velocity: AngleDirection { angle: -90; angleVariation: 70; magnitude: 22; magnitudeVariation: 10 }
                }
                Wander { xVariance: 25; pace: 80 }
                ItemParticle {
                    fade: true
                    delegate: Rectangle {
                        width: 3
                        height: 3
                        radius: 2
                        color: KanteStyle.labelColor("yellow")
                    }
                }
                Connections {
                    target: plant.host.app
                    function onBeatsChanged() {
                        pollen.burst(3)
                    }
                }
            }
        }

        Column {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: KanteStyle.unit(8) }
            QQC2.Label {
                textFormat: Text.PlainText
                width: parent.width
                text: plant.album.name
                color: KanteStyle.strongTextColor
                font.bold: true
                elide: Text.ElideRight
            }
            QQC2.Label {
                textFormat: Text.PlainText
                width: parent.width
                text: plant.album.artist
                color: KanteStyle.mutedTextColor
                font: KanteStyle.smallFont
                elide: Text.ElideRight
            }
            QQC2.Label {
                textFormat: Text.PlainText
                objectName: "note"
                width: parent.width
                text: plant.note
                color: plant.days >= host.budDays ? KanteStyle.warningColor : KanteStyle.mutedTextColor
                font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
                wrapMode: Text.WordWrap
            }
        }

        KanteHoverTip {
            delay: 500
            text: plant.album.name + " · " + plant.album.artist + "\n"
                + host.t(Lang.count(plant.album.plays, "Wiedergabe", "Wiedergaben"), Lang.count(plant.album.plays, "play", "plays")) + " · " + plant.note
        }
        HoverHandler { id: hover }
        TapHandler { onTapped: host.water(plant.album) }
        KanteBrackets { anchors.fill: parent; active: plant.activeFocus }
    }

    // The air of the garden: drifting light and pollen (shaders/garten-ground.frag).
    ShaderEffect {
        anchors.fill: parent
        property real time: page.clock
        property real aspect: width / Math.max(1, height)
        property real energy: page.alive ? page.app.level : 0
        property color base: KanteStyle.backgroundColor
        property color leaf: KanteStyle.labelColor("green")
        property color sun: KanteStyle.labelColor("yellow")
        // Soft light: drawn at a quarter of the size and scaled up, which is cheap.
        layer.enabled: true
        layer.smooth: true
        layer.textureSize: Qt.size(Math.max(1, width / page.airScale), Math.max(1, height / page.airScale))
        fragmentShader: "qrc:/klang/shaders/garten-ground.frag.qsb"
    }

    ColumnLayout {
        objectName: "content"
        anchors { fill: parent; margins: page.margin; topMargin: page.headRoom }
        spacing: KanteStyle.unit(12)

        ColumnLayout {
            Layout.fillWidth: true
            spacing: KanteStyle.unit(4)
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: page.t(Qt.locale().toString(new Date(), "MMMM") + " im Garten", "The garden in " + Qt.locale().toString(new Date(), "MMMM"))
                color: KanteStyle.strongTextColor
                font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 2.2)
                elide: Text.ElideRight
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: page.t(
                    Lang.count(page.bloomCount, "Album blüht", "Alben blühen") + ", " + page.dryCount + (page.dryCount === 1 ? " braucht" : " brauchen") + " Wasser. Nichts hier geht verloren, aber nicht alles wird gepflegt.",
                    Lang.count(page.bloomCount, "album", "albums") + " in bloom, " + page.dryCount + (page.dryCount === 1 ? " needs" : " need") + " water. Nothing here is lost, but not everything is tended.")
                color: KanteStyle.mutedTextColor
                wrapMode: Text.WordWrap
            }
        }

        KanteScrollArea {
            id: bed
            wheelLines: Qt.styleHints.wheelScrollLines
            lineHeight: Scroll.LINE
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: page.albums.length > 0

            onContentYChanged: page.bedTop = contentY
            onHeightChanged: page.bedHeight = height
            readonly property int gap: KanteStyle.unit(10)
            readonly property int columns: Math.max(2, Math.floor((width + gap) / (page.minCell + gap)))
            readonly property real cellW: (width - barWidth - gap * (columns - 1)) / columns

            GridLayout {
                width: parent.width
                columns: bed.columns
                columnSpacing: bed.gap
                rowSpacing: bed.gap
                component Patch: Repeater {
                    delegate: Plant {
                        host: page
                        Layout.preferredWidth: bed.cellW
                        Layout.preferredHeight: KanteStyle.unit(150 + 94)
                    }
                }
                // Apart, so that the later ones leave the first standing.
                Patch { model: page.often }
                Patch { model: page.lately }
            }
        }

        KanteLegend {
            Layout.fillWidth: true
            model: [
                { color: KanteStyle.labelColor("green"), text: page.t("Höhe: wie oft gehört", "Height: how often heard") },
                { color: KanteStyle.labelColor("orange"), text: page.t("Blüte: in den letzten 60 Tagen gehört", "Blossom: heard in the last 60 days") },
                { color: Colors.mix(KanteStyle.labelColor("green"), KanteStyle.labelColor("orange"), 0.6), text: page.t("Knospe: in den letzten 200 Tagen", "Bud: in the last 200 days") },
                { color: KanteStyle.revisionColor("goldenrod"), text: page.t("Braun und geneigt: lange nicht gegossen", "Brown and leaning: not watered for long") },
                { color: KanteStyle.sunkenColor, text: page.t("Tippen gießt und spielt; danach folgt die durstigste Pflanze", "A tap waters and plays; the thirstiest plant follows") }
            ]
        }

        QQC2.Label {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            visible: page.upNext !== null
            text: page.upNext ? page.t("Als Nächstes bekommt Wasser: ", "Watered next: ") + page.upNext.name + " · " + page.upNext.artist : ""
            color: KanteStyle.mutedTextColor
            font: KanteStyle.smallFont
            elide: Text.ElideRight
        }
        NowLine {
            Layout.fillWidth: true
            visible: page.song !== null
            status: page.status
        }
    }
}
