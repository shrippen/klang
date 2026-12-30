import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "../scroll.js" as Scroll
import ".."
import "../range.js" as Range

// Ein Satz: one big sentence with gaps; a tap on a gap picks the next word. The collection
// answers with a second sentence that names three songs; a tap on one plays from it on.
// The answer comes from AudioMuse-AI's text search when it is there (English sentence), else
// from the nearest songs to a point in the mood plane (energy x valence).
//
// The page is a yellow sheet that takes the sentence's mood (duller when sad, hotter when
// wild) and breathes with the music; the words rise and fall with it, and a changed word
// settles in from below.
//
// Music never stops, and the sentence goes on with it: a song starts, some seconds later one
// word of the sentence slips to what that song says (the gap that brings the sentence
// nearest to it), the answer is asked again, and what follows is the new answer. A word the
// person changed holds the sentence still until the next song.
//
// Screenshot hooks (demo build only, window.arg): --act ask  sets a sentence and shows the answer;
// --act play  also plays it; --hurry 1  jumps each song to its last seconds.
ModePage {
    id: page

    title: t("Ein Satz", "One sentence")
    thought: t("Jede Suche fragt: Was willst du hören? Ehrlicher wäre: Wie geht es dir? Niemand kennt den Namen des Lieds, das er jetzt braucht, aber jeder kann sagen, wie spät es ist und wonach ihm ist. Musik als Antwort, nicht als Treffer.",
               "Every search asks: what do you want to hear? More honest would be: how are you? Nobody knows the name of the song they need now, but everyone can say what time it is and what they feel like. Music as an answer, not as a hit.")
    needs: t("Textsuche über Klang (CLAP) oder Stimmungswerte aus AudioMuse; ohne AudioMuse vereinfacht auf Energie und Stimmung.",
             "Text search over sound (CLAP) or mood values from AudioMuse; without AudioMuse reduced to energy and mood.")

    // The mode's own palette (sketch 08): yellow sheet, ink, red gaps.
    readonly property color fieldColor: "#e9b824"
    readonly property color brightColor: "#fbdb6b"
    readonly property color duskColor: "#a98414"
    readonly property color heatColor: "#e2742a"
    readonly property color inkColor: "#14213d"
    readonly property color gapColor: "#b3261e"
    readonly property string serif: "Noto Serif"

    readonly property int catalogCount: 300
    readonly property int answerCount: 3
    readonly property real midpoint: 0.5
    readonly property int museDelayMs: 600
    readonly property real fadeS: 1.5
    readonly property string contradict: "contradict"
    readonly property real sentenceScale: 3 // sentence size in body text sizes, at full width
    readonly property real answerScale: 0.6 // answer size in sentence sizes
    readonly property real sentenceChars: 24 // characters of the sentence font that fit the width
    readonly property real maxTextWidth: KanteStyle.unit(820)
    // The sentence rewrites itself this long after a song starts, if it gains at least `driftGain`
    // (distance in the mood plane) by it.
    readonly property int driftMs: 20000
    readonly property real driftGain: 0.02
    readonly property int followWaitMs: 2500
    // Breathing: words rise and fall this far (grid units) at rest and with the music, one
    // breath per `breathS` seconds, each word a little later than the one before.
    readonly property real breathRest: 0.5
    readonly property real breathLoud: 2
    readonly property real breathS: 5
    readonly property real breathLag: 0.7
    // A changed word leaves upward and the new one rises in from below.
    readonly property real settleRise: 12
    readonly property int settleOutMs: 220
    readonly property int settleInMs: 650
    readonly property int answerStaggerMs: 140
    // Ambient frame step with music and without.
    readonly property int tickPlayingMs: 33
    readonly property int tickIdleMs: 66

    // Each choice moves the target: de, en (also the words of the search text),
    // energy and mood deltas.
    readonly property var slots: ({
        zeit: [
            { de: "früh am Morgen", en: "early in the morning", e: -0.2, v: 0.1 },
            { de: "mitten am Tag", en: "the middle of the day", e: 0.1, v: 0.05 },
            { de: "spät", en: "late", e: -0.15, v: -0.1 },
            { de: "viel zu spät", en: "far too late", e: -0.3, v: -0.2 }
        ],
        ich: [
            { de: "müde", en: "tired", e: -0.25, v: 0 },
            { de: "aufgekratzt", en: "wired", e: 0.3, v: 0.1 },
            { de: "traurig", en: "sad", e: -0.05, v: -0.35 },
            { de: "verliebt", en: "in love", e: 0.05, v: 0.3 },
            { de: "wütend", en: "angry", e: 0.35, v: -0.3 },
            { de: "leer", en: "empty", e: -0.1, v: -0.15 }
        ],
        will: [
            { de: "dass es so bleibt", en: "it to stay this way", e: 0, v: 0 },
            { de: "woanders sein", en: "to be somewhere else", e: 0.05, v: 0.25 },
            { de: "mich bewegen", en: "to move", e: 0.3, v: 0.05 },
            { de: "verschwinden", en: "to disappear", e: -0.3, v: -0.05 }
        ],
        soll: [
            { de: "mich in Ruhe lassen", en: "leave me alone", e: -0.15, v: 0 },
            { de: "mich tragen", en: "carry me", e: 0, v: 0.15 },
            { de: "mir widersprechen", en: "contradict me", e: 0, v: 0, flip: true },
            { de: "den Raum füllen", en: "fill the room", e: 0.2, v: 0 }
        ]
    })

    // The sentence: words, and gaps with the punctuation that follows them.
    readonly property var askDe: ["Es ist", { slot: "zeit", after: "." }, "Ich bin", { slot: "ich" }, "und will", { slot: "will", after: "." }, "Die Musik soll", { slot: "soll", after: "." }]
    readonly property var askEn: ["It is", { slot: "zeit", after: "." }, "I am", { slot: "ich" }, "and want", { slot: "will", after: "." }, "The music should", { slot: "soll", after: "." }]
    readonly property var answerDe: ["Dann fang mit", { song: 0, tail: " an." }, "Wenn es stimmt, bleib bei", { song: 1, tail: "." }, "Und wenn du so weit bist:", { song: 2, tail: "." }]
    readonly property var answerEn: ["Then start with", { song: 0, tail: "." }, "If it fits, stay with", { song: 1, tail: "." }, "And when you are ready:", { song: 2, tail: "." }]

    property var pick: ({ zeit: 2, ich: 0, will: 0, soll: 1 })
    property var known: ({}) // catalog songs by id
    property var found: [] // the three songs of the answer
    property bool acted: false
    // The person changed a word since the song began: the sentence stays as it is.
    property bool touched: false
    // The sentence slipped by itself and the answer waits to become what follows.
    property bool slipped: false
    // The person has turned a word or played from the sentence. Before that it leaves the
    // queue alone.
    property bool chosen: false
    property real clock: 0

    // The text search is out and not answered.
    readonly property bool awaiting: search.running
    readonly property bool german: t(true, false)
    readonly property string songId: song ? song.id : ""
    readonly property string foundKey: found.map(function (s) { return s.id }).join()
    readonly property real sentencePt: Math.max(Kirigami.Theme.defaultFont.pointSize, Math.min(Kirigami.Theme.defaultFont.pointSize * sentenceScale, width / sentenceChars * 0.75))
    readonly property var mood: target(pick)
    readonly property bool playing: song !== null && !paused

    function choice(slot) { return slots[slot][pick[slot]] }
    function word(slot) { return t(choice(slot).de, choice(slot).en) }

    function pickAt(slot, index) {
        var next = Object.assign({}, pick)
        next[slot] = index
        pick = next
    }

    // The sentence as tokens: a word, or a gap with the punctuation that follows it.
    function tokens(parts) {
        var out = []
        parts.forEach(function (part) {
            if (typeof part !== "string") {
                out.push({ slot: part.slot, after: part.after || "" })
                return
            }
            part.split(" ").forEach(function (w) { out.push({ slot: "", text: w }) })
        })
        return out
    }

    // English sentence for the text search: "It is late. I am tired and want it to stay this way. ..."
    function english() {
        return "It is " + choice("zeit").en + ". I am " + choice("ich").en + " and want " + choice("will").en
            + ". The music should " + choice("soll").en + "."
    }

    // The sentence as a point: each choice moves it; contradicting turns it around.
    function target(picks) {
        var e = midpoint
        var v = midpoint
        Object.keys(slots).forEach(function (slot) {
            e += slots[slot][picks[slot]].e
            v += slots[slot][picks[slot]].v
        })
        if (slots.soll[picks.soll].flip) {
            e = 1 - e
            v = 1 - v
        }
        return { e: Range.clamp(e), v: Range.clamp(v) }
    }

    // `have` songs first, then the nearest to the point that are not among them.
    function fill(have) {
        var out = have.slice(0, answerCount)
        var point = target(pick)
        while (out.length < answerCount) {
            var skip = JSON.stringify(out.map(function (s) { return s.id }))
            var id = app.nearest(point.v, point.e, skip)
            if (id === "" || !known[id]) {
                break
            }
            out.push(known[id])
        }
        return out
    }

    // Shows the nearest songs at once; the text search replaces them when it answers.
    function ask() {
        found = fill([])
        search.request = 0
        museTimer.stop()
        if (app.muse && !choice("soll").flip) {
            museTimer.restart()
        }
        if (slipped) {
            followTimer.restart()
        }
    }

    // The answer becomes what follows the song now, so the sentence and the music stay one.
    function follow() {
        slipped = false
        followTimer.stop()
        var ids = found.filter(function (s) { return s.id !== songId }).map(function (s) { return s.id })
        app.queueList(JSON.stringify(ids))
    }

    // Only an answer that brought songs is read: the catalog may hold what another mode loaded.
    function catalogLoaded(outcome) {
        if (outcome === "failed") {
            return
        }
        var songs = {}
        if (outcome === "ok") {
            JSON.parse(app.catalog).forEach(function (s) { songs[s.id] = s })
        }
        known = songs
        applyAct()
        ask()
        if (acted && window.arg("--act", "") === "play") {
            playFrom(0)
        }
    }

    function museAnswered(outcome) {
        if (outcome !== "ok") {
            return
        }
        var songs = JSON.parse(app.described)
        if (songs.length > 0) {
            found = fill(songs)
        }
        if (slipped) {
            follow()
        }
    }

    function playFrom(i) {
        chosen = true
        var ids = found.slice(i).map(function (s) { return s.id })
        app.playList(JSON.stringify(ids), fadeS, "next")
    }

    // One word of the sentence moves to where the song now playing is: the single change that
    // brings the sentence nearest to the song. Nothing moves when no change helps.
    function slip() {
        var now = known[songId]
        if (!chosen || touched || paused || !now) {
            return
        }
        var best = null
        var bestGap = distance(target(pick), now) - driftGain
        Object.keys(slots).forEach(function (slot) {
            slots[slot].forEach(function (option, index) {
                if (index === pick[slot]) {
                    return
                }
                var changed = Object.assign({}, pick)
                changed[slot] = index
                var gap = distance(target(changed), now)
                if (gap < bestGap) {
                    best = { slot: slot, index: index }
                    bestGap = gap
                }
            })
        })
        if (!best) {
            return
        }
        slipped = true
        pickAt(best.slot, best.index)
    }

    function distance(point, s) {
        return Math.hypot(point.v - s.valence, point.e - s.energy)
    }

    function hurry() {
        if (window && window.arg("--hurry", "") !== "") {
            hurryTimer.restart()
        }
    }

    function applyAct() {
        if (acted || ["ask", "play"].indexOf(window.arg("--act", "")) < 0) {
            return
        }
        acted = true
        pick = { zeit: 3, ich: 5, will: 3, soll: 1 }
    }

    onPickChanged: ask()
    onSongIdChanged: {
        touched = false
        driftTimer.restart()
        hurry()
    }

    Component.onCompleted: load.request = app.loadCatalog(catalogCount)

    LoadState {
        id: load
        app: page.app
        emptyTitle: page.t("Keine Lieder", "No songs")
        emptyText: page.t("Sobald deine Bibliothek Lieder hat, antwortet sie hier.", "Once your library has songs, it answers here.")
        onFinished: function (kind, outcome) { page.catalogLoaded(outcome) }
    }

    // The text search; it shows nothing of its own, the nearest songs stay when it fails.
    LoadState {
        id: search
        app: page.app
        display: false
        onFinished: function (kind, outcome) { page.museAnswered(outcome) }
    }

    Timer {
        id: museTimer
        interval: page.museDelayMs
        onTriggered: {
            search.request = page.app.describe(page.english(), page.answerCount)
        }
    }

    // Screenshot hook (demo build only): --hurry 1 jumps each song to its last seconds, so a
    // session walks through fast.
    Timer {
        id: hurryTimer
        interval: page.driftMs + 3000
        onTriggered: page.app.seek(Math.max(0, page.status.length - 5))
    }

    // The slip's answer follows when the text search has answered, or after this wait if it did
    // not (the same answer does not announce itself).
    Timer {
        id: followTimer
        interval: page.app.muse ? page.museDelayMs + page.followWaitMs : 1
        onTriggered: page.follow()
    }

    Timer {
        id: driftTimer
        interval: page.driftMs
        onTriggered: page.slip()
    }

    // The ambient clock: the shader and the breathing of the words run on it.
    Timer {
        interval: page.playing ? page.tickPlayingMs : page.tickIdleMs
        running: !page.paused
        repeat: true
        onTriggered: page.clock += interval / 1000
    }

    // The sheet.
    ShaderEffect {
        anchors.fill: parent
        property real time: page.clock
        property real aspect: width / Math.max(1, height)
        property real level: page.paused ? 0 : page.app.level
        property real low: page.paused ? 0 : page.app.low
        property real energy: page.mood.e
        property real valence: page.mood.v
        property color field: page.fieldColor
        property color bright: page.brightColor
        property color dusk: page.duskColor
        property color heat: page.heatColor
        property color ink: page.inkColor
        fragmentShader: "qrc:/klang/shaders/satz-field.frag.qsb"

        Behavior on energy { NumberAnimation { duration: 900 } }
        Behavior on valence { NumberAnimation { duration: 900 } }
    }

    KanteScrollArea {
        wheelLines: Qt.styleHints.wheelScrollLines
        lineHeight: Scroll.LINE
        anchors.fill: parent

        Item {
            width: parent.width
            implicitHeight: column.implicitHeight + page.headRoom + page.margin

            ColumnLayout {
                id: column
                x: Math.max(page.margin, (parent.width - width) / 2)
                y: page.headRoom
                width: Math.min(parent.width - page.margin * 2, page.maxTextWidth)
                spacing: Kirigami.Units.largeSpacing

                Label {
                    Layout.fillWidth: true
                    text: page.t("Du · tippe auf die roten Stellen", "You · tap the red gaps")
                }

                Flow {
                    id: sentence
                    Layout.fillWidth: true
                    Layout.bottomMargin: Kirigami.Units.gridUnit
                    spacing: spaceProbe.advanceWidth

                    TextMetrics {
                        id: spaceProbe
                        font: page.sentenceFont(false)
                        text: " "
                    }

                    Repeater {
                        model: page.tokens(page.german ? page.askDe : page.askEn)
                        delegate: Loader {
                            required property var modelData
                            required property int index
                            sourceComponent: modelData.slot === "" ? plainWord : gapWord
                        }
                    }
                }

                Label {
                    Layout.fillWidth: true
                    text: page.t("Die Sammlung antwortet", "The collection answers")
                }

                Flow {
                    id: reply
                    Layout.fillWidth: true
                    spacing: page.sentencePt * 0.4
                    Repeater {
                        model: page.german ? page.answerDe : page.answerEn
                        delegate: Piece {}
                    }
                }
            }
        }
    }

    function sentenceFont(italic) {
        return Qt.font({ family: serif, pointSize: sentencePt, italic: italic })
    }

    // The small mono caption over a sentence.
    component Label: QQC2.Label {
        textFormat: Text.PlainText
        color: page.inkColor
        font.family: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize).family
        font.pointSize: Kirigami.Theme.smallFont.pointSize
        font.capitalization: Font.AllUppercase
        font.letterSpacing: 1.5
    }

    // The rise and fall of a word at its place in the sentence: slow at rest, wider with the music.
    function breath(index) {
        var amp = breathRest + (paused ? 0 : app.level * breathLoud)
        return Math.sin((clock / breathS + index * breathLag / breathS) * 2 * Math.PI) * KanteStyle.unit(amp)
    }

    Component {
        id: plainWord
        Item {
            implicitWidth: text.implicitWidth
            implicitHeight: text.implicitHeight
            Text {
                id: text
                textFormat: Text.PlainText
                y: page.breath(parent.parent.index)
                text: parent.parent.modelData.text
                color: page.inkColor
                font: page.sentenceFont(false)
            }
        }
    }

    // A gap: a tap or Enter moves to the next word; the old one leaves upward and the new
    // one rises in. The options show as a tip.
    Component {
        id: gapWord
        FocusScope {
            id: gap
            readonly property var token: parent.modelData
            readonly property string slot: token.slot
            readonly property string chosen: page.word(slot)
            property string shown: chosen

            implicitWidth: row.implicitWidth
            implicitHeight: row.implicitHeight
            activeFocusOnTab: true
            Keys.onReturnPressed: next()
            Keys.onSpacePressed: next()
            Accessible.role: Accessible.Button
            Accessible.name: shown
            onChosenChanged: swap.restart()

            function next() {
                page.touched = true
                page.chosen = true
                page.pickAt(slot, (page.pick[slot] + 1) % page.slots[slot].length)
            }

            Row {
                id: row
                y: page.breath(gap.parent.index)

                Item {
                    implicitWidth: label.implicitWidth
                    implicitHeight: label.implicitHeight

                    Text {
                        id: label
                        textFormat: Text.PlainText
                        text: gap.shown
                        color: page.gapColor
                        font: page.sentenceFont(true)
                    }
                    Rectangle {
                        y: label.implicitHeight * 0.93
                        width: label.implicitWidth
                        height: gap.activeFocus || tap.hovered ? 3 : 1.5
                        color: page.gapColor
                        opacity: label.opacity
                    }
                    Rectangle {
                        anchors { fill: parent; margins: -KanteStyle.unit(3) }
                        z: -1
                        color: page.gapColor
                        opacity: tap.hovered || gap.activeFocus ? 0.14 : 0
                        Behavior on opacity { NumberAnimation { duration: 120 } }
                    }
                }
                Text {
                    textFormat: Text.PlainText
                    text: gap.token.after
                    color: page.inkColor
                    font: page.sentenceFont(false)
                }
            }

            SequentialAnimation {
                id: swap
                NumberAnimation { target: label; property: "opacity"; to: 0; duration: page.settleOutMs }
                ScriptAction { script: { gap.shown = gap.chosen; label.y = KanteStyle.unit(page.settleRise) } }
                ParallelAnimation {
                    NumberAnimation { target: label; property: "y"; to: 0; duration: page.settleInMs; easing.type: Easing.OutBack }
                    NumberAnimation { target: label; property: "opacity"; to: 1; duration: page.settleInMs }
                }
            }

            TapHandler { id: tapper; onTapped: gap.next() }
            HoverHandler { id: tap; cursorShape: Qt.PointingHandCursor }
            KanteHoverTip {
                target: gap
                text: page.slots[gap.slot].map(function (o) { return page.t(o.de, o.en) }).join(" · ")
            }
        }
    }

    // A word of the answer, or a song you can play. The answer settles in, word by word,
    // whenever it changes.
    component Piece: Item {
        id: piece
        required property var modelData
        required property int index

        readonly property bool isSong: typeof modelData === "object" && modelData.song !== undefined
        readonly property var track: isSong ? (page.found[modelData.song] || null) : null
        readonly property bool sounding: track !== null && page.song !== null && page.song.id === track.id
        readonly property string key: page.foundKey
        property real settled: 1

        implicitWidth: isSong ? song.width : plain.implicitWidth
        implicitHeight: isSong ? song.height : plain.implicitHeight
        visible: !isSong || track !== null
        opacity: settled
        transform: Translate { y: (1 - piece.settled) * KanteStyle.unit(page.settleRise) }
        onKeyChanged: settle.restart()

        SequentialAnimation {
            id: settle
            NumberAnimation { target: piece; property: "settled"; to: 0; duration: 1 }
            PauseAnimation { duration: piece.index * page.answerStaggerMs }
            NumberAnimation { target: piece; property: "settled"; to: 1; duration: page.settleInMs; easing.type: Easing.OutCubic }
        }

        Text {
            id: plain
            textFormat: Text.PlainText
            visible: !piece.isSong
            text: typeof piece.modelData === "string" ? piece.modelData : ""
            color: page.inkColor
            font: answerFont()
        }

        // A song of the answer: its title as a button, then who made it.
        Row {
            id: song
            visible: piece.isSong
            spacing: page.sentencePt * 0.3
            width: Math.min(implicitWidth, reply.width)

            FocusScope {
                id: titleScope
                width: titleBox.width
                height: titleBox.height
                activeFocusOnTab: piece.isSong
                Keys.onReturnPressed: page.playFrom(piece.modelData.song)
                Keys.onSpacePressed: page.playFrom(piece.modelData.song)
                Accessible.role: Accessible.Button
                Accessible.name: piece.track ? piece.track.title : ""

                Rectangle {
                    id: titleBox
                    width: Math.min(titleText.implicitWidth + KanteStyle.unit(12), reply.width)
                    height: titleText.implicitHeight + KanteStyle.unit(4)
                    color: piece.sounding ? page.gapColor : page.inkColor
                    border.width: titleScope.activeFocus ? KanteStyle.lineWidth * 2 : 0
                    border.color: page.gapColor
                    opacity: songTap.pressed ? KanteStyle.doneOpacity : 1
                    // The song that sounds swells a little with the low end.
                    scale: piece.sounding && !page.paused ? 1 + page.app.low * 0.06 : 1

                    Text {
                        id: titleText
                        textFormat: Text.PlainText
                        anchors.centerIn: parent
                        width: Math.min(implicitWidth, parent.width - KanteStyle.unit(12))
                        text: piece.track ? piece.track.title : ""
                        color: piece.sounding ? "#ffffff" : page.fieldColor
                        font: answerFont()
                        elide: Text.ElideRight
                    }
                    TapHandler { id: songTap; onTapped: page.playFrom(piece.modelData.song) }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                }
            }
            Text {
                textFormat: Text.PlainText
                text: piece.track ? page.t("von ", "by ") + piece.track.artist + piece.modelData.tail : ""
                color: page.inkColor
                font: answerFont()
                elide: Text.ElideRight
                width: Math.min(implicitWidth, Math.max(0, reply.width - titleScope.width - parent.spacing))
            }
        }

        function answerFont() {
            return Qt.font({ family: page.serif, pointSize: page.sentencePt * page.answerScale })
        }
    }
}
