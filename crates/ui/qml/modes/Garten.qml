import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import ".."

// Garten: every album is a plant. Height is how often it was heard, a blossom means heard
// in the last two months, a bud in the last 200 days, brown and leaning means long ago.
// A tap waters the plant: the album plays and the plant blooms.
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

    readonly property int bloomDays: 60
    readonly property int budDays: 200
    readonly property int dryDays: 600
    readonly property int shelfSize: 60
    readonly property int waterFade: 3
    readonly property int minCell: KanteStyle.unit(150)
    readonly property var petals: ["red", "orange", "purple", "blue", "cyan"]

    property var albums: []
    property real bedTop: 0
    property real bedHeight: 0
    // Albums watered here: id -> true. They count as heard today.
    property var watered: ({})
    property bool waiting: false
    property bool seen: false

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
    readonly property int bloomCount: count(function (d) { return d < bloomDays })
    readonly property int dryCount: count(function (d) { return d >= budDays })

    function count(test) {
        var n = 0
        for (var i = 0; i < albums.length; i++) {
            n += test(daysOf(albums[i])) ? 1 : 0
        }
        return n
    }

    function mix(a, b, f) {
        return Qt.rgba(a.r + (b.r - a.r) * f, a.g + (b.g - a.g) * f, a.b + (b.b - a.b) * f, 1)
    }

    function water(a) {
        var ids = a.songs.map(function (s) { return s.id })
        app.playList(JSON.stringify(ids), waterFade)
        var next = Object.assign({}, watered)
        next[a.id] = true
        watered = next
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

    Component.onCompleted: {
        waiting = true
        app.loadShelf("frequent", shelfSize)
    }

    // The shelf is ours once the load that began here has finished.
    Connections {
        target: page.app
        function onBusyChanged() {
            if (!page.waiting) {
                return
            }
            if (page.app.busy === "shelf") {
                page.seen = true
                return
            }
            if (page.app.busy !== "" || !page.seen) {
                return
            }
            page.waiting = false
            page.albums = JSON.parse(page.app.shelf)
            if (page.window.arg("--act", "") === "water") {
                page.actWater()
            }
        }
    }

    // One plant with its label: a Canvas drawing and three lines of text.
    component Plant: Item {
        id: plant

        required property var host
        required property var modelData
        required property int index
        readonly property var album: modelData
        readonly property int days: host.daysOf(album)
        readonly property real vigor: Math.min(1, album.plays / host.maxPlays)
        readonly property real dry: Math.min(1, days / host.dryDays)
        readonly property bool playing: host.song !== null && host.song.albumId === album.id
        readonly property color blossom: KanteStyle.labelColor(host.petals[index % host.petals.length])
        readonly property string note: {
            if (album.lastDays === null && !host.watered[album.id]) {
                return host.t("nie gehört", "never heard")
            }
            if (days === 0) {
                return host.t("eben gegossen", "just watered")
            }
            if (days < host.bloomDays) {
                return host.t("blüht · vor " + days + " Tagen", "in bloom · " + days + " days ago")
            }
            if (days < host.budDays) {
                return host.t("Knospe · vor " + days + " Tagen", "bud · " + days + " days ago")
            }
            return host.t("trocken · seit " + days + " Tagen", "dry · for " + days + " days")
        }

        readonly property int viewW: 120
        readonly property int viewH: 150
        readonly property int groundY: 146
        readonly property int fullHeight: 96
        readonly property int minHeight: 34
        readonly property int maxLean: 34

        // A KanteCard (a Shape) is not clipped by the scroll area once it lies wholly outside
        // it, so a plant out of view hides its card.
        readonly property bool inView: y + height > host.bedTop && y < host.bedTop + host.bedHeight

        activeFocusOnTab: true
        Keys.onReturnPressed: host.water(album)
        Keys.onSpacePressed: host.water(album)
        Accessible.role: Accessible.Button
        Accessible.name: album.name + ", " + album.artist + ", " + note

        KanteCard {
            anchors.fill: parent
            visible: plant.inView
            color: KanteStyle.cardColor
            barColor: plant.playing ? KanteStyle.focusColor : "transparent"
            chamfer: KanteStyle.chamferSmall
            interactive: true
        }

        KanteCanvas {
            id: plantCanvas
            repaintOn: [plant.days, plant.blossom]
            anchors { left: parent.left; right: parent.right; top: parent.top; topMargin: KanteStyle.unit(8) }
            height: KanteStyle.unit(150)
            onWidthChanged: requestPaint()
            onHeightChanged: requestPaint()

            // A stem that leans with dryness, leaves that come with listening, a blossom or bud on top.
            onPaint: {
                var ctx = getContext("2d")
                ctx.reset()
                var s = Math.min(width / plant.viewW, height / plant.viewH)
                ctx.translate((width - plant.viewW * s) / 2, height - plant.viewH * s)
                ctx.scale(s, s)

                var green = host.mix(KanteStyle.labelColor("green"), KanteStyle.revisionColor("goldenrod"), plant.dry)
                var stemH = plant.minHeight + plant.vigor * plant.fullHeight
                var lean = plant.dry * plant.maxLean
                var cx = plant.viewW / 2
                var top = { x: cx + lean, y: plant.groundY - stemH }

                ctx.strokeStyle = KanteStyle.frameColor
                ctx.lineWidth = 1
                ctx.beginPath()
                ctx.moveTo(8, plant.groundY)
                ctx.lineTo(plant.viewW - 8, plant.groundY)
                ctx.stroke()

                ctx.strokeStyle = green
                ctx.lineWidth = 3
                ctx.lineCap = "round"
                ctx.beginPath()
                ctx.moveTo(cx, plant.groundY)
                ctx.quadraticCurveTo(cx, plant.groundY - stemH * 0.6, top.x, top.y)
                ctx.stroke()

                var leaves = 2 + Math.round(plant.vigor * 5)
                for (var i = 0; i < leaves; i++) {
                    var f = (i + 1) / (leaves + 1.5)
                    var side = i % 2 ? 1 : -1
                    var at = { x: cx + lean * f * f, y: plant.groundY - stemH * f }
                    plant.ellipse(ctx, at.x + side * 13, at.y, 13, 5, side * (20 + plant.dry * 40), at, green)
                }
                plant.crown(ctx, top)
            }
        }

        Column {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: KanteStyle.unit(8) }
            QQC2.Label {
                width: parent.width
                text: plant.album.name
                color: KanteStyle.strongTextColor
                font.bold: true
                elide: Text.ElideRight
            }
            QQC2.Label {
                width: parent.width
                text: plant.album.artist
                color: KanteStyle.mutedTextColor
                font: KanteStyle.smallFont
                elide: Text.ElideRight
            }
            QQC2.Label {
                width: parent.width
                text: plant.note
                color: plant.days >= host.budDays ? KanteStyle.warningColor : KanteStyle.mutedTextColor
                font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
                elide: Text.ElideRight
            }
        }

        // An ellipse of radii rx, ry at (x, y), turned by `deg` around `pivot`.
        function ellipse(ctx, x, y, rx, ry, deg, pivot, color) {
            ctx.save()
            ctx.translate(pivot.x, pivot.y)
            ctx.rotate(deg * Math.PI / 180)
            ctx.translate(x - pivot.x, y - pivot.y)
            ctx.scale(rx, ry)
            ctx.beginPath()
            ctx.arc(0, 0, 1, 0, 2 * Math.PI)
            ctx.restore()
            ctx.fillStyle = color
            ctx.fill()
        }

        // Blossom heard lately, bud a while ago, nothing when dry.
        function crown(ctx, top) {
            if (days < host.bloomDays) {
                for (var i = 0; i < 6; i++) {
                    ellipse(ctx, top.x, top.y - 10, 5, 10, i * 60, top, blossom)
                }
                ctx.fillStyle = KanteStyle.labelColor("yellow")
                ctx.beginPath()
                ctx.arc(top.x, top.y, 5, 0, 2 * Math.PI)
                ctx.fill()
            } else if (days < host.budDays) {
                ellipse(ctx, top.x, top.y - 5, 4, 7, 0, top, host.mix(KanteStyle.labelColor("green"), blossom, 0.6))
            }
        }

        KanteHoverTip {
            delay: 500
            text: plant.album.name + " · " + plant.album.artist + "\n"
                + host.t(plant.album.plays + " Wiedergaben", plant.album.plays + " plays") + " · " + plant.note
        }
        TapHandler { onTapped: host.water(plant.album) }
        KanteBrackets { anchors.fill: parent; active: plant.activeFocus }
    }

    ColumnLayout {
        anchors { fill: parent; margins: KanteStyle.unit(16) }
        spacing: KanteStyle.unit(12)

        ColumnLayout {
            Layout.fillWidth: true
            spacing: KanteStyle.unit(4)
            QQC2.Label {
                Layout.fillWidth: true
                text: page.t(Qt.locale().toString(new Date(), "MMMM") + " im Garten", "The garden in " + Qt.locale().toString(new Date(), "MMMM"))
                color: KanteStyle.strongTextColor
                font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 2.2)
                elide: Text.ElideRight
            }
            QQC2.Label {
                Layout.fillWidth: true
                text: page.t(
                    page.bloomCount + " Alben blühen, " + page.dryCount + " brauchen Wasser. Nichts hier geht verloren, aber nicht alles wird gepflegt.",
                    page.bloomCount + " albums in bloom, " + page.dryCount + " need water. Nothing here is lost, but not everything is tended.")
                color: KanteStyle.mutedTextColor
                wrapMode: Text.WordWrap
            }
        }

        KanteEmptyState {
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: page.albums.length === 0 && !page.waiting
            title: page.t("Noch nichts gepflanzt", "Nothing planted yet")
            text: page.t("Sobald deine Bibliothek Alben mit Wiedergaben hat, wachsen sie hier.", "Once your library has albums with plays, they grow here.")
        }

        KanteScrollArea {
            id: bed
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
                Repeater {
                    model: page.albums
                    delegate: Plant {
                        host: page
                        Layout.preferredWidth: bed.cellW
                        Layout.preferredHeight: KanteStyle.unit(150 + 78)
                    }
                }
            }
        }

        KanteLegend {
            Layout.fillWidth: true
            model: [
                { color: KanteStyle.labelColor("green"), text: page.t("Höhe: wie oft gehört", "Height: how often heard") },
                { color: KanteStyle.labelColor("orange"), text: page.t("Blüte: in den letzten 60 Tagen gehört", "Blossom: heard in the last 60 days") },
                { color: page.mix(KanteStyle.labelColor("green"), KanteStyle.labelColor("orange"), 0.6), text: page.t("Knospe: in den letzten 200 Tagen", "Bud: in the last 200 days") },
                { color: KanteStyle.revisionColor("goldenrod"), text: page.t("Braun und geneigt: lange nicht gegossen", "Brown and leaning: not watered for long") },
                { color: KanteStyle.sunkenColor, text: page.t("Tippen gießt und spielt", "A tap waters and plays") }
            ]
        }

        NowLine {
            Layout.fillWidth: true
            visible: page.song !== null
            status: page.status
        }
    }
}
