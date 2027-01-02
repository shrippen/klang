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
import "../songs.js" as Songs

// Sternbild: the night sky is the catalog. Each song is a star: x by mood, y by energy, size
// and brightness by energy, colour by mood. Tap stars one after another to join them into a
// constellation; tap the last one again to take it back. The length of a line is the
// crossfade into that star. A constellation can be christened and kept.
//
//     energy ↑
//     │   ·   ★──╮        ★ chosen, titled
//     │ ·    ·    ╲ 7 s   a line: its crossfade in seconds
//     │    ★───────★
//     └──────────────→ mood
//
// Playing: the first star plays; when a song has `fade` seconds left, `fadeTo` brings in the
// next one over `fade` seconds, `fade` being the next line's length. The player's own list
// has one crossfade for all songs, so the chain is stepped here, timed by `status`.
//
// Screenshot hook (demo build only): --act chain joins five stars and keeps the constellation.
ModePage {
    id: page
    byPointer: true

    title: t("Sternbild", "Constellation")
    thought: t(
        "Der Nachthimmel ist die Sammlung. Du verbindest Sterne zu einem Bild, und die Länge jeder Linie ist die Überblendung in den nächsten Stern: kurze Linien sind nahe Nachbarn und gehen ineinander über, lange sind Sprünge und brauchen Zeit. Ein gelungenes Bild bekommt einen Namen und bleibt am Himmel.",
        "The night sky is the collection. You join stars into a picture, and the length of each line is the crossfade into the next star: short lines are close neighbours and melt into each other, long ones are leaps and take time. A picture that works gets a name and stays in the sky.")
    needs: t(
        "Energie und Stimmung je Stück aus AudioMuse, sonst gibt es keinen Himmel; Navidrome liefert den Stream. Die Überblendung je Linie steuert dieser Modus selbst, Stück für Stück.",
        "Energy and mood per song from AudioMuse, else there is no sky; Navidrome delivers the stream. This mode steers the crossfade per line itself, song by song.")

    readonly property int catalogSize: 400
    // Pointer reach in px for picking a star.
    readonly property real pickReach: Kirigami.Units.gridUnit * 1.2
    // The sky's inner square, so stars keep off the edge, and the seeded scatter around the
    // exact mood/energy point (a share of the sky), so they do not sit on a grid.
    readonly property real skyInset: 0.04
    readonly property real scatter: 0.05
    // A star's size in px: base plus energy share; chosen stars are larger.
    readonly property real starBase: 1.5
    readonly property real starGrow: 3
    readonly property real chosenGrow: 2
    // Crossfade seconds by line length (the sky is a unit square; its diagonal is 1.41).
    readonly property int minFadeS: 1
    readonly property int maxFadeS: 12
    readonly property real longLine: 0.7
    // The first star fades in over this; the next star is called this far before the cue.
    readonly property real openFadeS: 1
    readonly property real leadS: 0.4
    // A status this close to 0 s is the new run's start; later is the old song's tail.
    readonly property real startNearS: 3
    // A song of unknown length is left after this many seconds.
    readonly property real unknownLenS: 60
    // Mood hue: sad is blue, bright is amber.
    readonly property real hueSad: 0.62
    readonly property real hueSpan: 0.55
    readonly property int tickMs: 50
    readonly property int minStars: 2
    // Where a title is tried: above, below, right, left.
    readonly property var titleSpots: [[0, -1], [0, 1], [1, 0], [-1, 0]]
    // A title's room around its text, and its distance to the star, in px.
    readonly property int titlePad: 4
    readonly property int titleGapX: 10
    readonly property int titleGapY: 9
    readonly property var names: [
        { de: "Der Schlafende Zug", en: "The Sleeping Train" },
        { de: "Die Laterne", en: "The Lantern" },
        { de: "Der Fuchs im Beton", en: "The Fox in the Concrete" },
        { de: "Das Fischerboot", en: "The Fishing Boat" },
        { de: "Der Zweifel", en: "The Doubt" },
        { de: "Die Treppe zum Mond", en: "The Stairs to the Moon" },
        { de: "Der Schirm", en: "The Umbrella" },
        { de: "Das Echo", en: "The Echo" }
    ]

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property string hearingNote: t(
        "Es klingt, was du anwählst: Lange Linien blenden lange über, kurze kurz.",
        "What you pick is what sounds: long lines fade long, short ones short.")

    // Every song with scores becomes a star at a fixed place (the scatter is seeded by its id).
    readonly property var stars: {
        var list = app && load.phase === "ok" ? JSON.parse(app.catalog) : []
        return list.filter(function (s) { return typeof s.energy === "number" && typeof s.valence === "number" })
            .map(function (s) {
                var h = seed(s.id)
                var jx = ((h % 1000) / 1000 - 0.5) * scatter
                var jy = (((h / 1000) % 1000 | 0) / 1000 - 0.5) * scatter
                return {
                    id: s.id, title: s.title, artist: s.artist, energy: s.energy, valence: s.valence,
                    ux: skyInset + (1 - 2 * skyInset) * Range.clamp(s.valence + jx),
                    uy: skyInset + (1 - 2 * skyInset) * (1 - Range.clamp(s.energy + jy)),
                    twinkle: (h % 628) / 100
                }
            })
    }

    property var chain: []
    property int focused: -1
    property var pointed: null
    property bool playing: false
    property int head: -1
    property bool fired: false
    property bool heard: false
    property real clock: 0
    // The kept constellations: [{name, ids, p: [[ux, uy]]}].
    property var kept: []


    // A stable number out of a song id (djb2).
    function seed(text) {
        var h = 5381
        for (var i = 0; i < text.length; i++) {
            h = ((h * 33) ^ text.charCodeAt(i)) >>> 0
        }
        return h
    }

    function moodColor(star, alpha) {
        return Qt.hsla(hueSad - hueSpan * Range.clamp(star.valence), 0.75, 0.72, alpha)
    }

    function indexOfId(id) {
        for (var i = 0; i < chain.length; i++) {
            if (chain[i].id === id) {
                return i
            }
        }
        return -1
    }

    // The crossfade into chain[i], from its line's length.
    function fadeOf(i) {
        if (i < 1 || i >= chain.length) {
            return 0
        }
        var d = Math.hypot(chain[i].ux - chain[i - 1].ux, chain[i].uy - chain[i - 1].uy)
        return minFadeS + Math.round(Math.min(1, d / longLine) * (maxFadeS - minFadeS))
    }

    function fades() {
        var list = []
        for (var i = 1; i < chain.length; i++) {
            list.push(fadeOf(i))
        }
        return list
    }

    // Tap: join a star, or take the last one back.
    function pick(star) {
        if (chain.length > 0 && chain[chain.length - 1].id === star.id) {
            chain = chain.slice(0, -1)
        } else if (indexOfId(star.id) < 0) {
            chain = chain.concat([star])
        }
        redraw()
    }

    function unpick() {
        chain = chain.slice(0, -1)
        redraw()
    }

    function clear() {
        chain = []
        halt()
        redraw()
    }

    function redraw() { sky.requestPaint() }

    function starAt(x, y) {
        return Songs.closest(stars, pickReach, function (star) {
            return Math.hypot(field.px(star.ux) - x, field.py(star.uy) - y)
        })
    }

    // Keyboard: the nearest star in the arrow's direction (along counts once, across twice).
    function hop(dx, dy) {
        if (stars.length === 0) {
            return
        }
        if (focused < 0) {
            var mid = stars.reduce(function (a, s) {
                return Math.hypot(s.ux - 0.5, s.uy - 0.5) < Math.hypot(a.ux - 0.5, a.uy - 0.5) ? s : a
            })
            focused = stars.indexOf(mid)
            redraw()
            return
        }
        var from = stars[focused]
        var best = -1
        var bestScore = 1e9
        for (var i = 0; i < stars.length; i++) {
            var ax = stars[i].ux - from.ux
            var ay = stars[i].uy - from.uy
            var along = ax * dx + ay * dy
            if (along <= 0.001) {
                continue
            }
            var score = along + 2 * Math.abs(ax * dy - ay * dx)
            if (score < bestScore) {
                best = i
                bestScore = score
            }
        }
        if (best >= 0) {
            focused = best
            redraw()
        }
    }

    // ---- Playing: the chain, step by step ----

    function play() {
        if (chain.length === 0) {
            return
        }
        playing = true
        head = 0
        fired = false
        heard = false
        app.playList(JSON.stringify([chain[0].id]), openFadeS, "next")
    }

    function halt() {
        playing = false
        head = -1
    }

    // Follows the player. When the song has as many seconds left as the next line's crossfade,
    // the next star is faded in over exactly that. Leaving the chain (radio after the last
    // star, the person's own choice) ends the run.
    function follow() {
        if (!playing) {
            return
        }
        var at = song ? indexOfId(song.id) : -1
        if (at < 0) {
            if (heard) {
                halt()
            }
            return
        }
        // After play(), the old song may still be named, also the first star near its end:
        // wait for the first star at its start.
        if (!heard && (at !== 0 || status.position > startNearS)) {
            return
        }
        heard = true
        if (at !== head) {
            head = at
            fired = false
        }
        if (fired || head + 1 >= chain.length) {
            return
        }
        var length = status.length || 0
        var fade = fadeOf(head + 1)
        if (length > 0) {
            fade = Math.min(fade, length / 2)
        }
        if (leftToFade(length) > fade + leadS) {
            return
        }
        fired = true
        app.fadeTo(chain[head + 1].id, fade)
    }

    // Seconds of the song left where a fade asked for now begins: where it is rendered
    // to, not where it is heard.
    function leftToFade(length) {
        var begins = status.position + (status.ahead || 0)
        return (length > 0 ? length : unknownLenS) - begins
    }

    onStatusChanged: follow()

    // ---- The collection ----

    function christen() {
        if (chain.length < minStars) {
            return
        }
        // The first name not in use; when all are, the round number is appended.
        var used = kept.map(function (e) { return e.name.de })
        var n = 0
        var base
        var suffix
        do {
            base = names[n % names.length]
            suffix = n >= names.length ? " " + (Math.floor(n / names.length) + 1) : ""
            n++
        } while (used.indexOf(base.de + suffix) >= 0)
        var entry = {
            name: { de: base.de + suffix, en: base.en + suffix },
            ids: chain.map(function (s) { return s.id }),
            p: chain.map(function (s) { return [s.ux, s.uy] })
        }
        kept = kept.concat([entry])
        keep.sky = JSON.stringify(kept)
    }

    function forget(index) {
        kept = kept.filter(function (e, i) { return i !== index })
        keep.sky = JSON.stringify(kept)
    }

    // A kept constellation back on the sky; stars no longer in the catalog drop out.
    function reload(entry) {
        var back = []
        for (var i = 0; i < entry.ids.length; i++) {
            for (var j = 0; j < stars.length; j++) {
                if (stars[j].id === entry.ids[i]) {
                    back.push(stars[j])
                    break
                }
            }
        }
        chain = back
        redraw()
    }

    function applyAct() {
        if (act !== "chain" || stars.length < 6 || chain.length > 0) {
            return
        }
        var sorted = stars.slice().sort(function (a, b) { return a.valence - b.valence })
        var step = Math.floor(sorted.length / 5)
        chain = [0, 1, 2, 3, 4].map(function (i) { return sorted[i * step] })
        if (kept.length === 0) {
            christen()
        }
        redraw()
    }

    onStarsChanged: {
        focused = -1
        applyAct()
        redraw()
    }
    Component.onCompleted: {
        try {
            kept = JSON.parse(keep.sky)
        } catch (e) {
            kept = []
        }
        load.request = app.loadCatalog(catalogSize)
    }

    // The collection, kept between runs.
    Settings {
        id: keep
        objectName: "memory"
        location: page.app.memoryFile
        category: "sternbild"
        property string sky: "[]"
    }

    Timer {
        interval: page.tickMs
        running: page.stars.length > 0 && page.visible
        repeat: true
        onTriggered: {
            page.clock += page.tickMs / 1000
            sky.requestPaint()
        }
    }

    readonly property string statusText: {
        if (chain.length === 0) {
            return t("Tippe Sterne nacheinander an.", "Tap stars one after another.")
        }
        var f = fades()
        var lines = f.length > 0
            ? t(" · Überblendungen ", " · crossfades ") + f.join(" s, ") + " s" : ""
        if (playing && head >= 0) {
            return t("Spielt Stern ", "Playing star ") + (head + 1) + " / " + chain.length + lines
        }
        return Lang.count(chain.length, t("Stern", "star"), t("Sterne", "stars")) + lines
    }

    ColumnLayout {
        anchors { fill: parent; margins: page.margin; topMargin: page.headRoom }
        visible: page.stars.length > 0
        spacing: Kirigami.Units.smallSpacing

        // The sky.
        Rectangle {
            id: field
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: Kirigami.Units.gridUnit * 10
            color: KanteStyle.stageColor
            border.color: Qt.alpha(KanteStyle.stageTextColor, 0.25)
            clip: true
            focus: true
            activeFocusOnTab: true
            Accessible.role: Accessible.Pane
            Accessible.name: page.t("Nachthimmel: Stimmung nach rechts, Energie nach oben. Pfeiltasten wählen einen Stern, Eingabe fügt ihn an, Rückschritt nimmt den letzten zurück.",
                                    "Night sky: mood to the right, energy up. Arrow keys pick a star, Enter adds it, Backspace takes the last one back.")

            Keys.onPressed: function (e) {
                var hops = {}
                hops[Qt.Key_Up] = [0, -1]; hops[Qt.Key_Down] = [0, 1]
                hops[Qt.Key_Left] = [-1, 0]; hops[Qt.Key_Right] = [1, 0]
                if (hops[e.key]) {
                    page.hop(hops[e.key][0], hops[e.key][1])
                    e.accepted = true
                } else if ((e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) && page.focused >= 0) {
                    page.pick(page.stars[page.focused])
                    e.accepted = true
                } else if (e.key === Qt.Key_Backspace || e.key === Qt.Key_Delete) {
                    page.unpick()
                    e.accepted = true
                }
            }

            // Room around the sky's square for the axis words.
            readonly property real padLeft: Kirigami.Units.gridUnit * 1.8
            readonly property real padBottom: Kirigami.Units.gridUnit * 1.8
            readonly property real padEdge: Kirigami.Units.gridUnit * 0.8
            readonly property real plotW: width - padLeft - padEdge
            readonly property real plotH: height - padBottom - padEdge
            readonly property real titleMax: Kirigami.Units.gridUnit * 9

            function px(u) { return padLeft + u * plotW }
            function py(u) { return padEdge + u * plotH }

            Canvas {
                id: sky
                anchors.fill: parent
                onWidthChanged: requestPaint()
                onHeightChanged: requestPaint()

                // Axes: a frame with the two words.
                function drawAxes(g, ink, dim, font) {
                    g.strokeStyle = Qt.alpha(ink, 0.2)
                    g.lineWidth = 1
                    g.strokeRect(field.px(0), field.py(0), field.plotW, field.plotH)
                    g.fillStyle = dim
                    g.font = font + "px sans-serif"
                    g.textAlign = "center"
                    g.fillText(page.t("Stimmung →  traurig · hell", "Mood →  sad · bright"),
                               field.px(0.5), field.height - font * 0.6)
                    g.save()
                    g.translate(font * 1.1, field.py(0.5))
                    g.rotate(-Math.PI / 2)
                    g.fillText(page.t("Energie ↑  ruhig · wild", "Energy ↑  calm · wild"), 0, 0)
                    g.restore()
                }

                // The lines, each with its crossfade seconds; the ones played are brighter.
                function drawLines(g, ink, dim) {
                    g.lineWidth = 1.5
                    g.textAlign = "center"
                    for (var l = 1; l < page.chain.length; l++) {
                        var a = page.chain[l - 1]
                        var b = page.chain[l]
                        var done = page.playing && l <= page.head
                        g.strokeStyle = Qt.alpha(ink, done ? 0.95 : 0.55)
                        g.beginPath()
                        g.moveTo(field.px(a.ux), field.py(a.uy))
                        g.lineTo(field.px(b.ux), field.py(b.uy))
                        g.stroke()
                        g.fillStyle = dim
                        g.fillText(page.fadeOf(l) + " s", (field.px(a.ux) + field.px(b.ux)) / 2,
                                   (field.py(a.uy) + field.py(b.uy)) / 2 - 3)
                    }
                }

                // The stars; `chosen` maps a chosen star's id to its place in the chain.
                function drawStars(g, ink, chosen) {
                    for (var i = 0; i < page.stars.length; i++) {
                        var s = page.stars[i]
                        var on = chosen[s.id] !== undefined
                        var r = page.starBase + s.energy * page.starGrow + (on ? page.chosenGrow : 0)
                        var tw = 0.65 + 0.35 * Math.sin(page.clock * 2 + s.twinkle)
                        g.fillStyle = page.moodColor(s, on ? 1 : (0.55 + 0.4 * s.energy) * tw)
                        g.beginPath()
                        g.arc(field.px(s.ux), field.py(s.uy), r, 0, Math.PI * 2)
                        g.fill()
                        if (on && page.playing && page.head === chosen[s.id]) {
                            g.strokeStyle = page.moodColor(s, 1)
                            g.lineWidth = 1.5
                            g.beginPath()
                            g.arc(field.px(s.ux), field.py(s.uy), r + 5, 0, Math.PI * 2)
                            g.stroke()
                        }
                        if (i === page.focused && field.activeFocus) {
                            g.strokeStyle = ink
                            g.setLineDash([2, 3])
                            g.lineWidth = 1
                            g.beginPath()
                            g.arc(field.px(s.ux), field.py(s.uy), r + 8, 0, Math.PI * 2)
                            g.stroke()
                            g.setLineDash([])
                        }
                    }
                }

                // Names: the chosen stars and the one in focus, each clear of the titles
                // already set if a spot allows it.
                function drawNames(g, ink, font, chosen) {
                    var named = page.chain.slice()
                    if (page.focused >= 0 && chosen[page.stars[page.focused].id] === undefined) {
                        named.push(page.stars[page.focused])
                    }
                    var rule = {
                        spots: page.titleSpots, h: font + page.titlePad, gapX: page.titleGapX, gapY: page.titleGapY,
                        left: 0, right: field.width, top: 0, bottom: field.height, full: Labels.Full.Last
                    }
                    var taken = []
                    g.fillStyle = ink
                    g.textBaseline = "middle"
                    for (var n = 0; n < named.length; n++) {
                        var star = named[n]
                        var at = { x: field.px(star.ux), y: field.py(star.uy) }
                        var text = Labels.shorten(g, star.title, field.titleMax)
                        var box = Labels.place(at, g.measureText(text).width + page.titlePad, rule, taken)
                        g.fillText(text, box.cx, box.cy)
                    }
                    g.textBaseline = "alphabetic"
                }

                onPaint: {
                    var g = getContext("2d")
                    g.reset()
                    var ink = KanteStyle.stageTextColor
                    var dim = Qt.alpha(ink, 0.7)
                    var font = Kirigami.Theme.defaultFont.pixelSize > 0
                        ? Kirigami.Theme.defaultFont.pixelSize : Kirigami.Units.gridUnit * 0.6
                    var chosen = {}
                    for (var c = 0; c < page.chain.length; c++) {
                        chosen[page.chain[c].id] = c
                    }

                    drawAxes(g, ink, dim, font)
                    drawLines(g, ink, dim)
                    drawStars(g, ink, chosen)
                    drawNames(g, ink, font, chosen)
                }
            }

            MouseArea {
                id: touch
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: page.pointed ? Qt.PointingHandCursor : Qt.CrossCursor
                onPressed: function (m) {
                    field.forceActiveFocus()
                    var star = page.starAt(m.x, m.y)
                    if (star) {
                        page.focused = page.stars.indexOf(star)
                        page.pick(star)
                    }
                }
                onPositionChanged: function (m) { page.pointed = page.starAt(m.x, m.y) }
                onExited: page.pointed = null
            }

            KanteHoverTip {
                target: touch
                text: page.pointed ? page.pointed.title + " · " + page.pointed.artist : ""
            }
        }

        // Legend: what colour, size and line mean.
        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.largeSpacing

            QQC2.Label {
                textFormat: Text.PlainText
                text: page.t("Farbe = Stimmung", "Colour = mood")
                color: KanteStyle.mutedTextColor
            }
            Rectangle {
                Layout.preferredWidth: Kirigami.Units.gridUnit * 6
                Layout.preferredHeight: Kirigami.Units.smallSpacing * 2
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: page.moodColor({ valence: 0 }, 1) }
                    GradientStop { position: 0.5; color: page.moodColor({ valence: 0.5 }, 1) }
                    GradientStop { position: 1; color: page.moodColor({ valence: 1 }, 1) }
                }
            }
            QQC2.Label {
                textFormat: Text.PlainText
                text: page.t("traurig → hell · Größe = Energie · Linie = Überblendung in Sekunden",
                             "sad → bright · size = energy · line = crossfade in seconds")
                color: KanteStyle.mutedTextColor
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
            }
        }

        QQC2.Label {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            text: page.statusText
            color: KanteStyle.textColor
            font.bold: true
            elide: Text.ElideRight
        }

        Flow {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            KanteButton {
                emphasis: KanteButton.Emphasis.Primary
                text: page.playing ? page.t("Neu abspielen", "Play again") : page.t("Abspielen", "Play")
                enabled: page.chain.length > 0
                onClicked: {
                    page.play()
                    field.forceActiveFocus()
                }
            }
            KanteButton {
                text: page.t("Taufen und sammeln", "Christen and keep")
                enabled: page.chain.length >= page.minStars
                onClicked: {
                    page.christen()
                    field.forceActiveFocus()
                }
            }
            KanteButton {
                text: page.t("Himmel leeren", "Clear the sky")
                enabled: page.chain.length > 0
                onClicked: {
                    page.clear()
                    field.forceActiveFocus()
                }
            }
        }

        QQC2.Label {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            text: page.kept.length > 0 ? page.t("Gesammelte Sternbilder", "Kept constellations") : page.hearingNote
            color: KanteStyle.mutedTextColor
            wrapMode: Text.WordWrap
        }

        Flow {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            Repeater {
                model: page.kept

                delegate: Rectangle {
                    id: card
                    required property var modelData
                    required property int index
                    readonly property string label: page.t(modelData.name.de, modelData.name.en)
                    width: row.implicitWidth + Kirigami.Units.smallSpacing * 2
                    height: row.implicitHeight + Kirigami.Units.smallSpacing * 2
                    color: KanteStyle.cardColor
                    border.color: Qt.alpha(KanteStyle.textColor, hit.containsMouse ? 0.5 : 0.2)

                    MouseArea {
                        id: hit
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: page.reload(card.modelData)
                    }
                    KanteHoverTip {
                        target: hit
                        text: card.label + page.t(" · ", " · ") + Lang.count(card.modelData.ids.length, page.t("Stern", "star"), page.t("Sterne", "stars"))
                            + page.t(", antippen zum Laden", ", tap to load")
                    }

                    RowLayout {
                        id: row
                        anchors.centerIn: parent
                        spacing: Kirigami.Units.smallSpacing

                        Canvas {
                            Layout.preferredWidth: Kirigami.Units.gridUnit * 3
                            Layout.preferredHeight: Kirigami.Units.gridUnit * 2
                            onPaint: {
                                var g = getContext("2d")
                                g.reset()
                                g.fillStyle = KanteStyle.stageColor
                                g.fillRect(0, 0, width, height)
                                g.strokeStyle = KanteStyle.stageTextColor
                                g.lineWidth = 1.5
                                g.beginPath()
                                var p = card.modelData.p
                                for (var i = 0; i < p.length; i++) {
                                    if (i === 0) {
                                        g.moveTo(p[i][0] * width, p[i][1] * height)
                                    } else {
                                        g.lineTo(p[i][0] * width, p[i][1] * height)
                                    }
                                }
                                g.stroke()
                                g.fillStyle = KanteStyle.stageTextColor
                                for (var j = 0; j < p.length; j++) {
                                    g.beginPath()
                                    g.arc(p[j][0] * width, p[j][1] * height, 2, 0, Math.PI * 2)
                                    g.fill()
                                }
                            }
                        }
                        // Text, not Label: Plasma's takes the pointer from the card below.
                        Text {
                            textFormat: Text.PlainText
                            text: card.label
                            color: KanteStyle.textColor
                            font: Kirigami.Theme.defaultFont
                        }
                        KanteButton {
                            emphasis: KanteButton.Emphasis.Quiet
                            size: KanteButton.Size.Small
                            text: "×"
                            Accessible.name: page.t("Sternbild entfernen", "Remove constellation")
                            onClicked: page.forget(card.index)
                        }
                    }
                }
            }
        }
    }

    LoadState {
        id: load
        app: page.app
        z: 1
        needsMuse: true
        blank: page.stars.length === 0
        loadingTitle: page.t("Lade den Himmel", "Loading the sky")
        emptyTitle: page.t("Kein Himmel", "No sky")
        emptyText: page.t("Die Sammlung ist noch leer oder nicht analysiert.", "The library is empty or not analysed yet.")
        museText: page.t("AudioMuse-AI fehlt: ohne Analyse kennt klang weder Stimmung noch Energie, und die Sterne haben keinen Ort.",
                         "AudioMuse-AI is missing: without analysis klang knows neither mood nor energy, and the stars have no place.")
    }
}
