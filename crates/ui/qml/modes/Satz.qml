import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Ein Satz: one big sentence with gaps; a tap on a gap picks the next word. The collection
// answers with a second sentence that names three songs; a tap on one plays from it on.
// The answer comes from AudioMuse-AI's text search when it is there (English sentence), else
// from the nearest songs to a point in the mood plane (energy x valence).
//
// Screenshot hook (demo build only, window.arg): --act ask  sets a sentence and shows the answer.
ModePage {
    id: page

    title: t("Ein Satz", "One sentence")
    thought: t("Jede Suche fragt: Was willst du hören? Ehrlicher wäre: Wie geht es dir? Niemand kennt den Namen des Lieds, das er jetzt braucht, aber jeder kann sagen, wie spät es ist und wonach ihm ist. Musik als Antwort, nicht als Treffer.",
               "Every search asks: what do you want to hear? More honest would be: how are you? Nobody knows the name of the song they need now, but everyone can say what time it is and what they feel like. Music as an answer, not as a hit.")
    needs: t("Textsuche über Klang (CLAP) oder Stimmungswerte aus AudioMuse; ohne AudioMuse vereinfacht auf Energie und Stimmung.",
             "Text search over sound (CLAP) or mood values from AudioMuse; without AudioMuse reduced to energy and mood.")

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
    property bool awaiting: false
    property bool acted: false

    readonly property bool german: t(true, false)
    readonly property real sentencePt: Math.max(Kirigami.Theme.defaultFont.pointSize, Math.min(Kirigami.Theme.defaultFont.pointSize * sentenceScale, width / sentenceChars * 0.75))

    function choice(slot) { return slots[slot][pick[slot]] }
    function word(slot) { return t(choice(slot).de, choice(slot).en) }

    function pickAt(slot, index) {
        var next = Object.assign({}, pick)
        next[slot] = index
        pick = next
    }

    // The sentence as KanteChoiceText parts: text, and a choice per gap with the punctuation after it.
    function clozeModel(parts, picks) {
        var out = []
        parts.forEach(function (part) {
            if (typeof part === "string") {
                out.push({ text: part + " " })
                return
            }
            var words = slots[part.slot].map(function (o) { return t(o.de, o.en) })
            out.push({ choices: words, index: picks[part.slot], slot: part.slot })
            out.push({ text: (part.after || "") + " " })
        })
        return out
    }

    // English sentence for the text search: "It is late. I am tired and want it to stay this way. ..."
    function english() {
        return "It is " + choice("zeit").en + ". I am " + choice("ich").en + " and want " + choice("will").en
            + ". The music should " + choice("soll").en + "."
    }

    // The sentence as a point: each choice moves it; contradicting turns it around.
    function target() {
        var e = midpoint
        var v = midpoint
        Object.keys(slots).forEach(function (slot) {
            e += choice(slot).e
            v += choice(slot).v
        })
        if (choice("soll").flip) {
            e = 1 - e
            v = 1 - v
        }
        return { e: Math.max(0, Math.min(1, e)), v: Math.max(0, Math.min(1, v)) }
    }

    // `have` songs first, then the nearest to the point that are not among them.
    function fill(have) {
        var out = have.slice(0, answerCount)
        var point = target()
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
        awaiting = false
        museTimer.stop()
        if (app.muse && !choice("soll").flip) {
            museTimer.restart()
        }
    }

    function catalogLoaded() {
        var songs = {}
        JSON.parse(app.catalog).forEach(function (s) { songs[s.id] = s })
        known = songs
        applyAct()
        ask()
    }

    function museAnswered() {
        if (!awaiting) {
            return
        }
        awaiting = false
        var songs = JSON.parse(app.described)
        if (songs.length > 0) {
            found = fill(songs)
        }
    }

    function playFrom(i) {
        var ids = found.slice(i).map(function (s) { return s.id })
        app.playList(JSON.stringify(ids), fadeS)
    }

    function applyAct() {
        if (acted || window.arg("--act", "") !== "ask") {
            return
        }
        acted = true
        pick = { zeit: 3, ich: 5, will: 3, soll: 1 }
    }

    onPickChanged: ask()

    Component.onCompleted: app.loadCatalog(catalogCount)

    Connections {
        target: page.app
        function onCatalogChanged() { page.catalogLoaded() }
        function onDescribedChanged() { page.museAnswered() }
    }

    Timer {
        id: museTimer
        interval: page.museDelayMs
        onTriggered: {
            page.awaiting = true
            page.app.describe(page.english(), page.answerCount)
        }
    }

    KanteScrollArea {
        anchors.fill: parent

        Item {
            width: parent.width
            implicitHeight: column.implicitHeight + Kirigami.Units.gridUnit * 2

            ColumnLayout {
                id: column
                x: Math.max(Kirigami.Units.largeSpacing, (parent.width - width) / 2)
                y: Kirigami.Units.gridUnit
                width: Math.min(parent.width - Kirigami.Units.largeSpacing * 2, page.maxTextWidth)
                spacing: Kirigami.Units.largeSpacing

                KanteSectionLabel {
                    Layout.fillWidth: true
                    text: page.t("Du · tippe auf die markierten Stellen", "You · tap the marked gaps")
                }

                KanteChoiceText {
                    id: sentence
                    Layout.fillWidth: true
                    Layout.bottomMargin: Kirigami.Units.gridUnit
                    font: KanteStyle.headingFont(page.sentencePt)
                    model: page.clozeModel(page.german ? page.askDe : page.askEn, page.pick)
                    onChosen: function (part, index) { page.pickAt(model[part].slot, index) }
                }

                KanteSectionLabel {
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

                KanteEmptyState {
                    Layout.fillWidth: true
                    visible: page.found.length === 0
                    title: page.t("Noch keine Antwort", "No answer yet")
                    text: page.t("Die Sammlung wird gelesen oder ist leer.", "The collection is being read, or is empty.")
                }
            }
        }
    }

    // A word of the answer, or a song you can play.
    component Piece: Item {
        id: piece
        required property var modelData

        readonly property bool isSong: typeof modelData === "object" && modelData.song !== undefined
        readonly property var track: isSong ? (page.found[modelData.song] || null) : null
        readonly property bool playing: track !== null && page.song !== null && page.song.id === track.id

        implicitWidth: isSong ? song.width : plain.implicitWidth
        implicitHeight: isSong ? song.height : plain.implicitHeight
        visible: !isSong || track !== null

        Text {
            id: plain
            visible: !piece.isSong
            text: typeof piece.modelData === "string" ? KanteStyle.caps(piece.modelData, font) : ""
            color: KanteStyle.textColor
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
                    color: piece.playing ? KanteStyle.focusColor : KanteStyle.primaryColor
                    border.width: titleScope.activeFocus ? KanteStyle.lineWidth * 2 : 0
                    border.color: KanteStyle.textColor
                    opacity: songTap.pressed ? KanteStyle.doneOpacity : 1

                    Text {
                        id: titleText
                        anchors.centerIn: parent
                        width: Math.min(implicitWidth, parent.width - KanteStyle.unit(12))
                        text: piece.track ? piece.track.title : ""
                        color: piece.playing ? KanteStyle.inkOn(KanteStyle.focusColor) : KanteStyle.primaryTextColor
                        font: answerFont()
                        elide: Text.ElideRight
                    }
                    TapHandler { id: songTap; onTapped: page.playFrom(piece.modelData.song) }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                }
            }
            Text {
                text: piece.track ? page.t("von ", "by ") + piece.track.artist + piece.modelData.tail : ""
                color: KanteStyle.textColor
                font: answerFont()
                elide: Text.ElideRight
                width: Math.min(implicitWidth, Math.max(0, reply.width - titleScope.width - parent.spacing))
            }
        }

        function answerFont() {
            return Qt.font({ family: Kirigami.Theme.defaultFont.family, pointSize: page.sentencePt * page.answerScale })
        }
    }
}
