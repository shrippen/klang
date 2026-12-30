import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import ".."

// Ouija: a spirit board as search. The planchette follows the pointer (or the arrow keys)
// with lag; resting on a letter for a moment adds it to the word. "Fragen" (or Enter) asks
// AudioMuse-AI's text search (`describe`) for three songs; they answer as voices from
// behind and above the listener, muffled, and draw slowly closer while they play.
//
//        ┌──────────── board ────────────┐
//        │   A B C D E F G H I J K L M   │   the planchette ◯ lags behind the pointer
//        │   N O P Q R S T U V W X Y Z   │   word: NACHT
//        └───────────────────────────────┘
//             voices: behind-left, behind, behind-right, above, 4.5 m -> 1.8 m
//
// Screenshot switch (demo build only): --act ask   asks for "NACHT" at once.
ModePage {
    id: page
    byPointer: true

    title: t("Ouija", "Ouija")
    thought: t(
        "Eine Suche, die man nicht tippt, sondern herbeiruft. Der Zeiger gleitet träge übers Brett, bleibt er auf einem Buchstaben, gehört der zum Wort. Gefragt wird nach Klang, nicht nach Namen, und die Antworten kommen aus dem Dunkel hinter dir und rücken langsam näher.",
        "A search you do not type but summon. The planchette drifts lazily over the board; where it rests on a letter, the letter joins the word. It asks for sound, not for names, and the answers come from the dark behind you and slowly draw nearer.")
    needs: t(
        "AudioMuse-AI (Textsuche über Klang, CLAP). Ohne AudioMuse-AI bleibt das Brett stumm. Hinter dir und über dir hörst du nur mit Kopfhörern. Die Treffer sind nicht nach Stimmung geordnet, einzelne Wörter versteht die Suche schlechter als Sätze.",
        "AudioMuse-AI (text search over sound, CLAP). Without AudioMuse-AI the board stays silent. Behind and above you is heard only on headphones. The hits are not ordered by mood, and the search understands single words worse than sentences.")

    // The board's own palette (sketch 07): violet dark, pale letters, lamp yellow.
    readonly property color boardColor: "#0d0814"
    readonly property color glowColor: "#2a1740"
    readonly property color letterColor: "#9a82c8"
    readonly property color dimColor: "#917fb8"
    readonly property color lampColor: "#ffe9a8"

    readonly property var alphabet: "ABCDEFGHIJKLMNOPQRSTUVWXYZ".split("")
    readonly property int perRow: 13
    readonly property var quickWords: [
        { word: "NACHT", query: "night", de: "Nacht", en: "Night" },
        { word: "MEER", query: "sea", de: "Meer", en: "Sea" },
        { word: "LIEBE", query: "love", de: "Liebe", en: "Love" }
    ]
    readonly property int maxWord: 14
    readonly property int answerCount: 3

    // The planchette closes this much of the way to the pointer per second, and must rest on
    // a letter `dwellS` seconds, within `reachFrac` of the board's width, to write it.
    readonly property real followRate: 5
    readonly property real dwellS: 0.7
    readonly property real reachFrac: 0.035
    readonly property real keyStepFrac: 0.03

    // The voices: where they sit and how they draw closer. Place: x right, y ahead, z up (m).
    readonly property real seatSpread: 0.9
    readonly property real farM: 4.5
    readonly property real nearM: 1.8
    readonly property real highFarM: 1.8
    readonly property real highNearM: 0.9
    readonly property real closeS: 45
    readonly property real muffledHz: 700
    readonly property real clearedHz: 1500
    readonly property real voiceGain: 0.6
    readonly property real gainStep: 0.12
    readonly property real minGain: 0.1
    readonly property int sendMs: 250
    readonly property real glideS: 0.6
    readonly property real farewellS: 1.5
    readonly property real fadeInS: 2

    readonly property string act: window ? window.arg("--act", "") : ""

    property string word: ""
    // The answers {song, seat}; `answered` is the word they answer, `asked` the last word
    // asked (it differs while a question runs or when it failed); `playedS` how long they
    // have sounded (only unpaused time).
    property var answers: []
    property string asked: ""
    property string answered: ""
    // True while this page has voices in the scene.
    property bool voicing: false
    property real playedS: 0
    property real closeness: 0
    readonly property bool waiting: askLoad.running
    property bool askFailed: false
    readonly property bool hasMuse: app.muse === true
    // A question may start only when none runs.
    readonly property bool idle: !askLoad.running
    withoutPhones: t("Mit Kopfhörern kommen die Stimmen von hinten und von oben: Einstellungen, „Hören über“.",
        "With headphones the voices come from behind and above: settings, “Listen on”.")
    readonly property var heard: loudBySong()

    function seatName(i) {
        return [t("hinter dir links", "behind you, left"), t("hinter dir", "behind you"),
                t("hinter dir rechts", "behind you, right")][i]
    }

    function addLetter(letter) {
        if (word.length < maxWord) {
            word += letter
        }
    }

    // The text search (CLAP) is trained on English: a called word is asked in English,
    // a word the person spelled as it is.
    function ask(query) {
        if (word === "" || !hasMuse || !idle) {
            return
        }
        asked = word
        askFailed = false
        askLoad.request = app.describe(query || word.toLowerCase(), answerCount)
    }

    function callWord(quick) {
        word = quick.word
        ask(quick.query)
    }

    function loadDone(outcome) {
        if (outcome === "failed") {
            askFailed = true
            return
        }
        // A second report after a failure (the player opened late) brings the answer.
        askFailed = false
        var songs = JSON.parse(app.described).slice(0, answerCount)
        answers = songs.map(function (s, i) { return { song: s, seat: i } })
        answered = asked
        if (songs.length === 0) {
            silence()
            return
        }
        playedS = 0
        closeness = 0
        send()
    }

    // Ends the session: the voices fade out, the word is gone.
    function farewell() {
        askLoad.request = 0
        answers = []
        asked = ""
        answered = ""
        askFailed = false
        word = ""
        silence()
    }

    // Fades out the voices this page sent; music that played before is not ours to stop.
    function silence() {
        if (!voicing) {
            return
        }
        voicing = false
        app.scene("[]", farewellS)
    }

    function mix(far, near) { return far + (near - far) * closeness }

    // Four times a second: each voice at its seat, a little nearer and clearer than before.
    function send() {
        if (answers.length === 0) {
            return
        }
        var first = playedS === 0
        closeness = Math.min(1, playedS / closeS)
        var r = mix(farM, nearM)
        var z = mix(highFarM, highNearM)
        var parts = answers.map(function (a) {
            var angle = (a.seat - 1) * seatSpread
            return {
                id: a.song.id,
                gain: Math.max(minGain, voiceGain - a.seat * gainStep),
                once: true,
                place: { x: Math.sin(angle) * r, y: -Math.cos(angle) * r, z: z },
                strip: { lowpass: mix(muffledHz, clearedHz) }
            }
        })
        voicing = true
        app.scene(JSON.stringify(parts), first ? fadeInS : glideS)
    }

    function letterX(i, w) { return w * 0.1 + ((i % perRow) / (perRow - 1)) * w * 0.8 }

    function letterY(i, h) {
        var f = (i % perRow) / (perRow - 1)
        return h * (i < perRow ? 0.3 : 0.52) - Math.sin(f * Math.PI) * h * 0.07
    }

    Component.onCompleted: {
        if (act === "ask" && hasMuse) {
            callWord(quickWords[0])
        }
    }

    // A farewell drops the question: its answer is not waited for.
    LoadState {
        id: askLoad
        app: page.app
        display: false
        onFinished: function (kind, outcome) { page.loadDone(outcome) }
    }

    Timer {
        interval: page.sendMs
        running: page.answers.length > 0 && !page.paused && page.closeness < 1
        repeat: true
        onTriggered: {
            page.playedS += page.sendMs / 1000
            page.send()
        }
    }

    ColumnLayout {
        anchors { fill: parent; margins: page.margin; topMargin: page.headRoom }
        spacing: KanteStyle.unit(8)

        Rectangle {
            id: board
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: KanteStyle.unit(160)
            clip: true
            focus: true
            activeFocusOnTab: true
            gradient: Gradient {
                GradientStop { position: 0; color: page.glowColor }
                GradientStop { position: 1; color: page.boardColor }
            }

            // The planchette's place, its goal (the pointer), the letter it rests on.
            property real px: 0
            property real py: 0
            property real gx: 0
            property real gy: 0
            // The board's size those two places belong to; 0 before the first.
            property real placedWidth: 0
            property real placedHeight: 0
            property int over: -1
            property real dwell: 0
            // The letter just typed: resting on it does not write it again. `arrived`: the
            // planchette has reached it; once it leaves, the mark goes.
            property int typed: -1
            property bool arrived: false
            // A goal on another letter ends the mark; a jitter within the letter does not.
            onGxChanged: dropMark()
            onGyChanged: dropMark()
            onWidthChanged: place()
            onHeightChanged: place()

            // Starts below the letters, in the middle of the board; keeps its place on the board
            // when that changes its size.
            function place() {
                if (width <= 0 || height <= 0) {
                    return
                }
                if (placedHeight <= 0) {
                    px = gx = width / 2
                    py = gy = height * 0.78
                } else {
                    px *= width / placedWidth
                    gx *= width / placedWidth
                    py *= height / placedHeight
                    gy *= height / placedHeight
                }
                placedWidth = width
                placedHeight = height
            }
            readonly property real reach: width * page.reachFrac + KanteStyle.unit(14)

            Accessible.role: Accessible.Pane
            Accessible.name: page.t("Geisterbrett: Pfeiltasten führen den Zeiger, Buchstabentasten schreiben, Enter fragt, Rücktaste löscht, Escape verabschiedet.",
                                    "Spirit board: arrow keys steer the planchette, letter keys write, Enter asks, Backspace deletes, Escape says farewell.")
            Keys.onPressed: function (e) { e.accepted = press(e) }

            // Steers, writes, asks or says farewell; false for a key it does not use.
            function press(e) {
                var step = width * page.keyStepFrac
                if (e.key === Qt.Key_Left) {
                    gx = Math.max(0, gx - step)
                    return true
                }
                if (e.key === Qt.Key_Right) {
                    gx = Math.min(width, gx + step)
                    return true
                }
                if (e.key === Qt.Key_Up) {
                    gy = Math.max(0, gy - step)
                    return true
                }
                if (e.key === Qt.Key_Down) {
                    gy = Math.min(height, gy + step)
                    return true
                }
                if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) {
                    page.ask()
                    return true
                }
                if (e.key === Qt.Key_Backspace) {
                    page.word = page.word.slice(0, -1)
                    return true
                }
                if (e.key === Qt.Key_Escape) {
                    page.farewell()
                    return true
                }
                var letter = e.text.length === 1 ? page.alphabet.indexOf(e.text.toUpperCase()) : -1
                if (letter < 0) {
                    return false
                }
                gx = page.letterX(letter, width)
                gy = page.letterY(letter, height)
                page.addLetter(page.alphabet[letter])
                typed = letter
                arrived = false
                return true
            }

            function dropMark() {
                if (typed >= 0 && nearest(gx, gy) !== typed) {
                    typed = -1
                }
            }

            // The letter within reach of the point, or -1.
            function nearest(x, y) {
                var best = -1
                var bestD = 1e9
                for (var i = 0; i < page.alphabet.length; i++) {
                    var d = Math.hypot(page.letterX(i, width) - x, page.letterY(i, height) - y)
                    if (d < bestD) {
                        bestD = d
                        best = i
                    }
                }
                return bestD < reach ? best : -1
            }

            // Resting on a letter writes it, once, until the planchette leaves it. A letter
            // typed is already written: it counts as left only after the planchette arrived
            // on it and went on.
            function rest(near, dt) {
                if (typed >= 0 && near === typed) {
                    arrived = true
                } else if (arrived) {
                    typed = -1
                    arrived = false
                }
                if (near !== over) {
                    over = near
                    dwell = 0
                }
                if (near < 0 || near === typed || dwell < 0) {
                    return
                }
                dwell += dt
                if (dwell >= page.dwellS) {
                    page.addLetter(page.alphabet[near])
                    dwell = -1
                }
            }

            // Lags behind the goal.
            FrameAnimation {
                running: board.visible && !page.paused
                onTriggered: {
                    var k = Math.min(1, frameTime * page.followRate)
                    board.px += (board.gx - board.px) * k
                    board.py += (board.gy - board.py) * k
                    board.rest(board.nearest(board.px, board.py), frameTime)
                }
            }

            MouseArea {
                anchors.fill: parent
                hoverEnabled: true
                // Above the letters: Plasma's Label would take the pointer from it.
                z: 1
                onPositionChanged: function (m) {
                    board.gx = m.x
                    board.gy = m.y
                }
                onPressed: function (m) {
                    board.forceActiveFocus()
                    board.gx = m.x
                    board.gy = m.y
                }
            }

            Repeater {
                model: page.alphabet
                delegate: QQC2.Label {
                    textFormat: Text.PlainText
                    required property string modelData
                    required property int index
                    x: page.letterX(index, board.width) - width / 2
                    y: page.letterY(index, board.height) - height / 2
                    text: modelData
                    font.family: "Noto Serif"
                    font.pixelSize: Math.max(KanteStyle.unit(18), board.width / 24)
                    color: board.over === index ? page.lampColor : page.letterColor
                }
            }

            QQC2.Label {
                textFormat: Text.PlainText
                x: board.width * 0.1
                y: board.height * 0.08
                text: page.t("JA", "YES")
                color: page.dimColor
                font.family: "Noto Serif"
                font.pixelSize: KanteStyle.unit(18)
            }
            QQC2.Label {
                textFormat: Text.PlainText
                x: board.width * 0.9 - width
                y: board.height * 0.08
                text: page.t("NEIN", "NO")
                color: page.dimColor
                font.family: "Noto Serif"
                font.pixelSize: KanteStyle.unit(18)
            }
            QQC2.Label {
                textFormat: Text.PlainText
                anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: KanteStyle.unit(24) }
                text: page.t("Wenn du fragst, antworte ich mit Musik", "Ask, and I answer with music")
                color: page.dimColor
                font.family: "Noto Serif"
                font.italic: true
            }

            // The planchette: an oval of lamp light with a core that grows while it rests.
            Item {
                x: board.px - width / 2
                y: board.py - height / 2
                width: KanteStyle.unit(54)
                height: KanteStyle.unit(38)

                Rectangle {
                    anchors.fill: parent
                    radius: height / 2
                    color: Qt.alpha(page.lampColor, 0.12)
                    border.color: page.lampColor
                    border.width: 2
                }
                Rectangle {
                    anchors.centerIn: parent
                    width: parent.width * 0.7 * Math.max(0, board.dwell) / page.dwellS
                    height: parent.height * 0.7 * Math.max(0, board.dwell) / page.dwellS
                    radius: height / 2
                    color: Qt.alpha(page.lampColor, 0.5)
                }
            }

            KanteBrackets { anchors.fill: parent; active: board.activeFocus }
        }

        QQC2.Label {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: page.word === "" ? page.t("Lass den Zeiger auf Buchstaben ruhen.", "Let the planchette rest on letters.") : page.word
            color: page.word === "" ? KanteStyle.mutedTextColor : KanteStyle.strongTextColor
            font: page.word === "" ? KanteStyle.defaultFont : KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 1.8)
            elide: Text.ElideRight
        }

        Flow {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignHCenter
            spacing: KanteStyle.unit(8)

            KanteSectionLabel {
                text: page.t("oder rufe", "or call")
                height: askButton.height
                verticalAlignment: Text.AlignVCenter
            }
            Repeater {
                model: page.quickWords
                delegate: KanteButton {
                    required property var modelData
                    text: page.t(modelData.de, modelData.en)
                    enabled: page.hasMuse && page.idle
                    onClicked: {
                        page.callWord(modelData)
                        board.forceActiveFocus()
                    }
                }
            }
            KanteButton {
                id: askButton
                text: page.t("Fragen", "Ask")
                enabled: page.hasMuse && page.word !== "" && page.idle
                onClicked: {
                    page.ask()
                    board.forceActiveFocus()
                }
            }
            KanteButton {
                text: page.t("Löschen", "Clear")
                enabled: page.word !== ""
                onClicked: {
                    page.word = ""
                    board.forceActiveFocus()
                }
            }
            KanteButton {
                text: page.t("Verabschieden", "Say farewell")
                enabled: page.answers.length > 0 || page.word !== ""
                onClicked: {
                    page.farewell()
                    board.forceActiveFocus()
                }
            }
        }

        // The answers, one line per voice: where it sits, what it is, how loud it sounds.
        ColumnLayout {
            Layout.fillWidth: true
            spacing: KanteStyle.unit(2)

            KanteBusyIndicator {
                Layout.alignment: Qt.AlignHCenter
                running: page.waiting
                visible: running
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                visible: !page.hasMuse || page.askFailed || (page.asked !== "" && !page.waiting && page.answers.length === 0)
                wrapMode: Text.WordWrap
                color: KanteStyle.warningColor
                text: !page.hasMuse
                    ? page.t("Ohne AudioMuse-AI kann das Brett nichts hören: die Textsuche über Klang fehlt. Trage es in den Einstellungen ein.",
                             "Without AudioMuse-AI the board hears nothing: the text search over sound is missing. Set it up in the settings.")
                    : page.askFailed
                    ? page.t("Die Geister schweigen: die Anfrage ließ sich nicht stellen. Oben steht, warum.",
                             "The spirits are silent: the question could not be asked. The reason is at the top.")
                    : page.t("Nichts antwortet auf „" + page.asked + "“.", "Nothing answers “" + page.asked + "”.")
            }
            Repeater {
                model: page.answers
                delegate: RowLayout {
                    id: line
                    required property var modelData
                    readonly property real level: page.heard[modelData.song.id] || 0
                    Layout.fillWidth: true
                    spacing: KanteStyle.unit(8)

                    Rectangle {
                        Layout.preferredWidth: KanteStyle.unit(10)
                        Layout.preferredHeight: KanteStyle.unit(10)
                        radius: width / 2
                        color: page.lampColor
                        opacity: 0.2 + Math.min(1, line.level * 4) * 0.8
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        text: page.seatName(line.modelData.seat)
                        color: KanteStyle.mutedTextColor
                        font: KanteStyle.smallFont
                        Layout.preferredWidth: KanteStyle.unit(130)
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        Layout.fillWidth: true
                        text: line.modelData.song.title + " · " + line.modelData.song.artist
                        color: KanteStyle.textColor
                        elide: Text.ElideRight
                        KanteHoverTip { text: page.t("Eine Antwort auf „" + page.answered + "“", "An answer to “" + page.answered + "”") }
                    }
                }
            }
        }

        EarsHint {
            page: page
            Layout.fillWidth: true
        }
    }
}
