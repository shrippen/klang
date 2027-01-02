import QtQuick
import QtCore
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "../lang.js" as Lang
import ".."
import "labels.js" as Labels
import "../range.js" as Range

// Bonsai: a song is the root. From every leaf three songs that sound like it grow as
// branches; a branch is as long as the songs differ. Two tools:
//
//   Gießen   a tap on a leaf plays it and lets its three nearest songs grow
//   Schere   a tap on a branch cuts it and everything above; those songs never grow
//            again in this tree (remembered between visits)
//
//              ●   ●  ●          leaf: colour = mood (hue valence, strength energy)
//               \ / \/           branch: length = distance in valence, energy, tempo
//                ●   ●           thinner upward
//                 \ /
//                  ●             root
//                ▔▔▔▔▔           pot
//
// The player has no "similar songs" call for a mode: the nearest songs come from the
// player's catalog by valence, energy and tempo (`nearestMany`).
// A server-side similar would be better.
//
// Screenshot hook (demo build only): --act grown  grows two levels of the tree.
ModePage {
    id: page
    byPointer: true

    title: t("Bonsai", "Bonsai")
    thought: t(
        "Ein Lied ist die Wurzel. Aus jedem Blatt wachsen drei ähnliche Lieder nach. Mit der Schere schneidest du einen Zweig samt allem darüber weg; was du abschneidest, wächst in diesem Baum nie wieder.",
        "A song is the root. From every leaf three similar songs grow. With the shears you cut a branch and everything above it; what you cut never grows again in this tree.")
    needs: t(
        "Katalog mit Valenz, Energie und Tempo (AudioMuse-AI). Ähnlich heißt hier: nah in Stimmung, Energie und Tempo. Was du abschneidest, merkt sich nur dieser Baum.",
        "A catalog with valence, energy and tempo (AudioMuse-AI). Similar means close in mood, energy and tempo here. Only this tree remembers what you cut.")

    // The catalog asked for, and the fewest songs that make a tree.
    readonly property int catalogCount: 300
    readonly property int minSongs: 6
    // Each leaf grows this many branches, spread over `spreadRad` around the parent's heading.
    readonly property int branchCount: 3
    readonly property real spreadRad: 0.7
    readonly property real maxHeadingRad: 1.3
    // Branch length in layout units: a floor, plus the distance; each level is shorter.
    readonly property real lengthFloor: 0.5
    readonly property real lengthPerDist: 1.6
    readonly property real levelShrink: 0.86
    readonly property real heightStretch: 1.25
    readonly property real fadeS: 2
    readonly property int namedRecent: 3
    readonly property int nameChars: 18
    // A name's one spot, above its disc; its room around the text and its row, in px.
    readonly property var nameSpots: [[0, -1]]
    readonly property int namePad: 4
    readonly property int nameRow: 14

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: app && load.phase === "ok" ? JSON.parse(app.catalog) : []

    // The tree: nodes never leave the array, a cut marks them `dead`.
    //   {song, parent, kids: [index], heading, dist, depth, grown, dead}
    property var nodes: []
    property int rev: 0
    property bool started: false
    property bool shears: false
    property int sel: -1
    property var recent: []
    property string note: ""
    property var cutIds: []

    readonly property string playingId: song ? song.id : ""
    // The song last asked for: the status lags a tap, so `playingId` alone is stale.
    property string wanted: playingId
    onPlayingIdChanged: wanted = playingId
    readonly property var spots: layoutAt(rev, stage.width, stage.height)

    function numeric(s) { return typeof s.energy === "number" && typeof s.valence === "number" }


    // Hue by valence (blue sad, orange happy), strength by energy.
    function moodColor(s) {
        return Qt.hsla(0.62 - Range.clamp(s.valence) * 0.55, 0.4 + Range.clamp(s.energy) * 0.45, 0.6, 1)
    }

    function liveNodes() {
        var out = []
        for (var i = 0; i < nodes.length; i++) {
            if (!nodes[i].dead) {
                out.push(i)
            }
        }
        return out
    }

    function isLeaf(i) { return !nodes[i].dead && nodes[i].kids.length === 0 }

    function addNode(song, parent, dist) {
        var heading = 0
        var depth = 0
        if (parent >= 0) {
            heading = nodes[parent].heading
            depth = nodes[parent].depth + 1
        }
        nodes.push({ song: song, parent: parent, kids: [], heading: heading, dist: dist, depth: depth, grown: false, dead: false })
        var at = nodes.length - 1
        if (parent >= 0) {
            nodes[parent].kids.push(at)
        }
        return at
    }

    // The three nearest songs the tree and the cut list do not hold yet.
    function nearest(from) {
        var taken = {}
        for (var i = 0; i < nodes.length; i++) {
            taken[nodes[i].song.id] = true
        }
        for (var c = 0; c < cutIds.length; c++) {
            taken[cutIds[c]] = true
        }
        var byId = {}
        songs.forEach(function (s) { byId[s.id] = s })
        var found = JSON.parse(app.nearestMany(from.valence, from.energy, from.bpm || 0, songs.length, JSON.stringify(Object.keys(taken))))
        // Asked for all: the catalog may hold songs this page left out.
        return found.filter(function (f) { return byId[f.id] }).slice(0, branchCount).map(function (f) { return { song: byId[f.id], dist: f.dist } })
    }

    function grow(i) {
        if (nodes[i].grown) {
            return
        }
        nodes[i].grown = true
        var found = nearest(nodes[i].song)
        for (var k = 0; k < found.length; k++) {
            var at = addNode(found[k].song, i, found[k].dist)
            var turn = (k - (found.length - 1) / 2) * spreadRad
            nodes[at].heading = Math.max(-maxHeadingRad, Math.min(maxHeadingRad, nodes[i].heading + turn))
        }
        rev++
    }

    function cutAt(i) {
        if (nodes[i].parent < 0) {
            note = t("Die Wurzel bleibt.", "The root stays.")
            return
        }
        var gone = []
        var walk = function (n) {
            gone.push(n)
            nodes[n].dead = true
            nodes[n].kids.forEach(walk)
        }
        walk(i)

        var parent = nodes[nodes[i].parent]
        parent.kids = parent.kids.filter(function (k) { return k !== i })
        // A branch cut bare is a leaf again and may grow anew (without the cut songs).
        if (parent.kids.length === 0) {
            parent.grown = false
        }
        var ids = cutIds.slice()
        gone.forEach(function (n) { ids.push(nodes[n].song.id) })
        cutIds = ids
        store.cut = JSON.stringify(ids)

        note = t(gone.length + " abgeschnitten · " + ids.length + " für immer weg",
                 gone.length + " cut · " + ids.length + " gone for good")
        sel = nodes[i].parent
        rev++
        fixSel()
    }

    function play(i) {
        var id = nodes[i].song.id
        if (id !== wanted) {
            wanted = id
            app.fadeTo(id, fadeS)
        }
        recent = [id].concat(recent.filter(function (r) { return r !== id })).slice(0, namedRecent)
        note = t("Läuft: ", "Playing: ") + nodes[i].song.title + " · " + nodes[i].song.artist
        rev++
    }

    function act1(i) {
        if (i < 0 || nodes[i].dead) {
            return
        }
        if (shears) {
            cutAt(i)
            return
        }
        play(i)
        if (isLeaf(i)) {
            grow(i)
            if (nodes[i].kids.length === 0) {
                note = t("Kein ähnliches Lied mehr im Katalog.", "No more similar songs in the catalog.")
            }
        }
    }

    // What a selection may rest on: leaves with the watering can, any branch with the shears.
    function pickable(i) {
        if (nodes[i].dead) {
            return false
        }
        return shears ? nodes[i].parent >= 0 : isLeaf(i)
    }

    function candidates() {
        return liveNodes().filter(pickable)
    }

    function fixSel() {
        if (sel >= 0 && pickable(sel)) {
            return
        }
        // The nearest candidate to where the selection was, else the first.
        var list = candidates()
        if (list.length === 0) {
            sel = -1
            return
        }
        var best = list[0]
        if (sel >= 0 && spots.pos[sel]) {
            var here = spots.pos[sel]
            list.forEach(function (c) {
                var p = spots.pos[c]
                var q = spots.pos[best]
                if (Math.hypot(p.x - here.x, p.y - here.y) < Math.hypot(q.x - here.x, q.y - here.y)) {
                    best = c
                }
            })
        }
        sel = best
    }

    function stepSel(dx, dy) {
        fixSel()
        if (sel < 0) {
            return
        }
        var here = spots.pos[sel]
        var best = -1
        var bestScore = 0
        candidates().forEach(function (c) {
            var p = spots.pos[c]
            var along = (p.x - here.x) * dx + (p.y - here.y) * dy
            if (c === sel || along <= 1) {
                return
            }
            // Along the arrow counts once, across it twice.
            var across = Math.abs((p.x - here.x) * dy) + Math.abs((p.y - here.y) * dx)
            var score = along + across * 2
            if (best < 0 || score < bestScore) {
                best = c
                bestScore = score
            }
        })
        if (best >= 0) {
            sel = best
        }
    }

    function useShears(on) {
        shears = on
        fixSel()
    }

    // Unit layout (heading from the vertical, y up), then fitted to the stage.
    function layoutAt(stamp, w, h) {
        var pos = []
        var unit = []
        var lo = { x: 0, y: 0 }
        var hi = { x: 0, y: 0 }
        var walk = function (i, x, y) {
            unit[i] = { x: x, y: y }
            lo = { x: Math.min(lo.x, x), y: Math.min(lo.y, y) }
            hi = { x: Math.max(hi.x, x), y: Math.max(hi.y, y) }
            nodes[i].kids.forEach(function (k) {
                var len = (lengthFloor + nodes[k].dist * lengthPerDist) * Math.pow(levelShrink, nodes[i].depth)
                walk(k, x + Math.sin(nodes[k].heading) * len, y - Math.cos(nodes[k].heading) * len * heightStretch)
            })
        }
        if (nodes.length === 0 || w <= 0 || h <= 0) {
            return { pos: pos, scale: 1 }
        }
        walk(0, 0, 0)

        var padX = KanteStyle.unit(64)
        var padTop = KanteStyle.unit(40)
        var padBottom = KanteStyle.unit(70)
        var bw = Math.max(0.001, hi.x - lo.x)
        var bh = Math.max(0.001, hi.y - lo.y)
        var scale = Math.min((w - 2 * padX) / bw, (h - padTop - padBottom) / bh, KanteStyle.unit(300))
        var left = (w - bw * scale) / 2 - lo.x * scale
        for (var i = 0; i < nodes.length; i++) {
            if (unit[i]) {
                pos[i] = { x: left + unit[i].x * scale, y: h - padBottom + unit[i].y * scale }
            }
        }
        return { pos: pos, scale: scale }
    }

    function hit(px, py) {
        var best = -1
        var bestD = KanteStyle.unit(22)
        liveNodes().forEach(function (i) {
            var p = spots.pos[i]
            var d = p ? Math.hypot(p.x - px, p.y - py) : bestD
            if (d < bestD) {
                bestD = d
                best = i
            }
        })
        return best
    }

    function plant() {
        var list = songs.filter(numeric)
        if (list.length < minSongs) {
            return
        }
        // What was cut never grows in this tree again, not even as its root.
        list = list.filter(function (s) { return cutIds.indexOf(s.id) < 0 })
        if (list.length === 0) {
            return
        }
        var root = list[0]
        for (var i = 0; i < list.length; i++) {
            if (list[i].id === playingId) {
                root = list[i]
            }
        }
        nodes = []
        addNode(root, -1, 0)
        grow(0)
        started = true
        if (act === "grown") {
            grow(nodes[0].kids[0])
            grow(nodes[0].kids[1])
            grow(nodes.length - 1)
        }
        sel = -1
        fixSel()
    }

    function fresh() {
        cutIds = []
        store.cut = "[]"
        note = t("Ein neuer Baum.", "A new tree.")
        plant()
    }

    function begin() {
        if (!started) {
            plant()
        }
    }

    Settings {
        id: store
        category: "bonsai"
        location: page.app.memoryFile
        property string cut: "[]"
    }

    Component.onCompleted: {
        try {
            cutIds = JSON.parse(store.cut)
        } catch (e) {
            cutIds = []
        }
        load.request = app.loadCatalog(catalogCount)
        begin()
        stage.forceActiveFocus()
    }
    onSongsChanged: begin()

    Keys.onLeftPressed: stepSel(-1, 0)
    Keys.onRightPressed: stepSel(1, 0)
    Keys.onUpPressed: stepSel(0, -1)
    Keys.onDownPressed: stepSel(0, 1)
    Keys.onReturnPressed: act1(sel)
    Keys.onEnterPressed: act1(sel)
    Keys.onPressed: function (event) {
        if (event.key !== Qt.Key_G && event.key !== Qt.Key_S) {
            return
        }
        useShears(event.key === Qt.Key_S)
        // Taken: it does not reach the bar.
        event.accepted = true
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0
        visible: page.started

        Rectangle {
            id: stage
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: KanteStyle.stageColor
            clip: true
            activeFocusOnTab: true
            Accessible.role: Accessible.Tree
            Accessible.name: page.t("Bonsai; Pfeiltasten wählen ein Blatt, Eingabe gießt oder schneidet, G Gießkanne, S Schere",
                                    "Bonsai; arrow keys pick a leaf, Enter waters or cuts, G watering can, S shears")

            readonly property color ink: KanteStyle.stageTextColor
            readonly property color dim: Qt.alpha(KanteStyle.stageTextColor, 0.55)
            readonly property color accent: KanteStyle.stageLabelColor("red")

            KanteCanvas {
                id: tree
                objectName: "tree"
                anchors.fill: parent
                // The names as last drawn: {node, x, y, w, h, …}.
                property var boxes: []
                repaintOn: [page.rev, page.sel, page.shears, page.playingId, width, height]
                onWidthChanged: requestPaint()

                // Names go to the playing song, the recent ones, the selection, the root, then
                // leaves, and never over a name already drawn.
                function named() {
                    var order = []
                    var seen = {}
                    var live = page.liveNodes()
                    var add = function (i) {
                        if (i >= 0 && !page.nodes[i].dead && !seen[i]) {
                            seen[i] = true
                            order.push(i)
                        }
                    }
                    var addId = function (id) {
                        live.forEach(function (i) {
                            if (page.nodes[i].song.id === id) {
                                add(i)
                            }
                        })
                    }
                    addId(page.playingId)
                    page.recent.forEach(addId)
                    add(page.sel)
                    add(0)
                    live.forEach(function (i) {
                        if (page.isLeaf(i)) {
                            add(i)
                        }
                    })
                    return order
                }

                function drawPot(g, root) {
                    var potW = KanteStyle.unit(70)
                    var potH = KanteStyle.unit(34)
                    g.fillStyle = stage.dim
                    g.globalAlpha = 0.5
                    g.beginPath()
                    g.moveTo(root.x - potW / 2, root.y + KanteStyle.unit(6))
                    g.lineTo(root.x + potW / 2, root.y + KanteStyle.unit(6))
                    g.lineTo(root.x + potW / 2 - KanteStyle.unit(10), root.y + potH)
                    g.lineTo(root.x - potW / 2 + KanteStyle.unit(10), root.y + potH)
                    g.closePath()
                    g.fill()
                    g.globalAlpha = 1
                }

                // Branches, thinner upward.
                function drawBranches(g, pos, live) {
                    g.strokeStyle = stage.ink
                    g.globalAlpha = 0.7
                    live.forEach(function (i) {
                        var n = page.nodes[i]
                        if (n.parent < 0) {
                            return
                        }
                        var a = pos[n.parent]
                        var b = pos[i]
                        g.lineWidth = Math.max(1.5, 9 - n.depth * 1.8)
                        g.beginPath()
                        g.moveTo(a.x, a.y)
                        g.quadraticCurveTo(a.x + (b.x - a.x) * 0.2, a.y + (b.y - a.y) * 0.6, b.x, b.y)
                        g.stroke()
                    })
                    g.globalAlpha = 1
                }

                // Songs: a disc by mood; leaves a little larger.
                function drawSongs(g, pos, live) {
                    live.forEach(function (i) {
                        var r = KanteStyle.unit(page.isLeaf(i) ? 9 : 7)
                        g.fillStyle = page.moodColor(page.nodes[i].song)
                        g.beginPath()
                        g.arc(pos[i].x, pos[i].y, r, 0, Math.PI * 2)
                        g.fill()
                        if (page.nodes[i].song.id === page.playingId) {
                            g.strokeStyle = stage.ink
                            g.lineWidth = 2
                            g.beginPath()
                            g.arc(pos[i].x, pos[i].y, r + 4, 0, Math.PI * 2)
                            g.stroke()
                        }
                    })
                }

                // The selection: a dashed ring in the tool's colour.
                function drawSelection(g, pos) {
                    if (page.sel < 0 || !pos[page.sel]) {
                        return
                    }
                    g.strokeStyle = page.shears ? stage.accent : KanteStyle.stageLabelColor("green")
                    g.lineWidth = 2
                    g.setLineDash([4, 3])
                    g.beginPath()
                    g.arc(pos[page.sel].x, pos[page.sel].y, KanteStyle.unit(16), 0, Math.PI * 2)
                    g.stroke()
                    g.setLineDash([])
                }

                function drawNames(g, pos) {
                    g.font = Math.max(12, Kirigami.Units.gridUnit * 0.75) + "px sans-serif"
                    g.textAlign = "center"
                    g.fillStyle = stage.ink
                    var rule = {
                        spots: page.nameSpots, h: page.nameRow, gapX: 0,
                        gapY: KanteStyle.unit(20) - page.nameRow / 2,
                        left: 0, right: width, top: -Infinity, bottom: Infinity, full: Labels.Full.Drop
                    }
                    // The root's name goes under its pot: above, the stems cross it.
                    var below = Object.assign({}, rule, { spots: [[0, 1]], gapY: KanteStyle.unit(36) })
                    var taken = []
                    var drawn = []
                    named().forEach(function (i) {
                        var s = page.nodes[i].song.title
                        s = s.length > page.nameChars ? s.slice(0, page.nameChars - 1) + "…" : s
                        var box = Labels.place(pos[i], g.measureText(s).width + page.namePad, i === 0 ? below : rule, taken)
                        if (box) {
                            g.fillText(s, box.cx, box.cy)
                            box.node = i
                            drawn.push(box)
                        }
                    })
                    boxes = drawn
                }

                onPaint: {
                    var g = getContext("2d")
                    g.reset()
                    if (page.nodes.length === 0) {
                        return
                    }
                    var pos = page.spots.pos
                    var live = page.liveNodes()
                    g.lineCap = "round"

                    drawPot(g, pos[0])
                    drawBranches(g, pos, live)
                    drawSongs(g, pos, live)
                    drawSelection(g, pos)
                    drawNames(g, pos)
                }
            }

            MouseArea {
                id: touch
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: page.hit(mouseX, mouseY) >= 0 ? Qt.PointingHandCursor : Qt.ArrowCursor
                onClicked: function (mouse) {
                    stage.forceActiveFocus()
                    var i = page.hit(mouse.x, mouse.y)
                    if (i < 0) {
                        return
                    }
                    page.sel = i
                    page.act1(i)
                }
                Accessible.role: Accessible.Button
                Accessible.name: page.t("Baum", "Tree")
            }
            KanteHoverTip {
                target: touch
                readonly property int at: page.hit(touch.mouseX, touch.mouseY)
                text: at >= 0 && page.nodes[at]
                    ? page.nodes[at].song.title + " · " + page.nodes[at].song.artist
                        + (page.nodes[at].parent >= 0 ? " · " + page.t("Abstand ", "distance ") + page.nodes[at].dist.toFixed(2) : "")
                    : ""
            }

            // The tool and the last thing that happened.
            Text {
                textFormat: Text.PlainText
                anchors { left: parent.left; top: parent.top; margins: page.margin; topMargin: page.headRoom }
                text: KanteStyle.caps(page.shears ? page.t("Schere", "Shears") : page.t("Gießen", "Watering"), font)
                      + (page.note !== "" ? " · " + page.note : "")
                color: page.shears ? stage.accent : stage.ink
                font: KanteStyle.labelFont()
                width: parent.width - 2 * page.margin
                elide: Text.ElideRight
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: page.margin
            Layout.topMargin: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing

            KanteLegend {
                Layout.fillWidth: true
                model: [
                    { color: page.moodColor({ valence: 0.1, energy: 0.6 }), text: page.t("Farbe: Stimmung, blau traurig, orange froh; kräftiger = energischer", "Colour: mood, blue sad, orange happy; stronger = more energetic") },
                    { color: stage.ink, text: page.t("Länge eines Zweigs: wie verschieden die Lieder klingen; dünner nach oben", "Length of a branch: how different the songs sound; thinner upward") },
                    { color: page.shears ? stage.accent : KanteStyle.stageLabelColor("green"), text: page.t("Ring: Auswahl; Pfeile wählen, Eingabe wirkt, G gießt, S schneidet", "Ring: selection; arrows pick, Enter acts, G waters, S cuts") }
                ]
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: Kirigami.Units.smallSpacing

                KanteSegmented {
                    model: [page.t("Gießen (G)", "Water (G)"), page.t("Schere (S)", "Shears (S)")]
                    currentIndex: page.shears ? 1 : 0
                    onActivated: function (index) {
                        page.useShears(index === 1)
                        stage.forceActiveFocus()
                    }
                }
                KanteButton {
                    text: page.t("Neuer Baum", "New tree")
                    onClicked: { page.fresh(); stage.forceActiveFocus() }
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    Layout.fillWidth: true
                    text: page.t(Lang.count(page.cutIds.length, "Lied", "Lieder") + " abgeschnitten", Lang.count(page.cutIds.length, "song", "songs") + " cut")
                    color: KanteStyle.mutedTextColor
                    horizontalAlignment: Text.AlignRight
                }
            }
        }
    }

    LoadState {
        id: load
        app: page.app
        z: 1
        needsMuse: true
        blank: !page.started
        loadingTitle: page.t("Der Baum wird gepflanzt", "Planting the tree")
        emptyTitle: page.t("Kein Baum", "No tree")
        emptyText: page.t("Zu wenige analysierte Lieder im Katalog.", "Too few analysed songs in the catalog.")
        museText: page.t("AudioMuse-AI fehlt: ohne Analyse kennt klang weder Stimmung noch Tempo und kann keine ähnlichen Lieder wachsen lassen.",
                         "AudioMuse-AI is missing: without analysis klang knows neither mood nor tempo and cannot grow similar songs.")
    }
}
