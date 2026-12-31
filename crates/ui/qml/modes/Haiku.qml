import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import ".."

// Haiku: three lines of 5, 7 and 5 syllables. Each line is one of four turns of phrase; a tap
// turns it to the next. The poem is the search: shortly after the last change the collection
// is asked for it (AudioMuse's text search, always with the English search text), the first
// answer fades in and the second follows ("dann ...").
//
// A line shows its syllables and, small beneath it, the turn it would become. Keys: 1 2 3 turn
// that line; Up/Down choose a line, Right/Space/Enter turn it on, Left back.
//
// Screenshot hook (demo build only): --act turn  turns the poem to a rainy one and asks.
ModePage {
    id: page

    title: t("Haiku", "Haiku")
    thought: t(
        "Drei Zeilen, fünf, sieben, fünf Silben. Du wählst jede Zeile aus vier Wendungen; das Gedicht ist die Suchanfrage, das Lied ist seine Antwort.",
        "Three lines of five, seven and five syllables. You choose each line from four turns of phrase; the poem is the search, the song is its answer.")
    needs: t(
        "Textsuche über Klang (CLAP) von AudioMuse-AI; ohne sie bleibt das Gedicht stumm. Gesucht wird immer auf Englisch, die deutschen Zeilen sind nur die Anzeige. Die Wendungen sind eine Auswahl: AudioMuse verstünde auch freie Sätze.",
        "Text search over sound (CLAP) from AudioMuse-AI; without it the poem stays silent. The search is always in English; the German lines are display only. The turns are a selection: AudioMuse would understand free sentences too.")

    // Three lines, four turns each: the German and English text, its syllables, the English
    // search words.
    readonly property var lines: [
        [
            { de: "Nebel über Reis", en: "Mist above the rice", n: 5, q: "fog, water" },
            { de: "Regen auf dem Dach", en: "Rain upon the roof", n: 5, q: "rain, calm" },
            { de: "Neon in der Nacht", en: "Neon in the night", n: 5, q: "neon, night, city" },
            { de: "Schnee fällt ohne Laut", en: "Snow falls without sound", n: 5, q: "snow, winter, calm" }
        ],
        [
            { de: "ein Zug fährt leise vorbei", en: "a train slips by, soft and slow", n: 7, q: "train, night, longing" },
            { de: "die Stadt atmet unter Licht", en: "the city breathes under light", n: 7, q: "city, neon, night" },
            { de: "Feuer schläft in alter Glut", en: "flames sleep in the old embers", n: 7, q: "fire, desert" },
            { de: "ein Kind summt zum Fenster hin", en: "a child hums by the window", n: 7, q: "child, morning, love" }
        ],
        [
            { de: "und wir tanzen noch", en: "and we dance again", n: 5, q: "dance, euphoria" },
            { de: "der Tee wird längst kalt", en: "the tea has gone cold", n: 5, q: "calm, temple" },
            { de: "nur das Herz bleibt wach", en: "only the heart wakes", n: 5, q: "love, longing" },
            { de: "Stille hat Gewicht", en: "silence has its weight", n: 5, q: "calm, bells, fog" }
        ]
    ]

    readonly property int turnCount: 4
    readonly property int answerCount: 2
    // The search waits this long after the last change; the first answer fades in over fadeS.
    readonly property int settleMs: 900
    readonly property real fadeS: 2.5
    readonly property string serif: "Noto Serif"
    readonly property real poemScale: 2.6 // poem size in body text sizes, at full width
    readonly property real narrowScale: 0.65 // share of that on a narrow page
    readonly property real narrowPx: KanteStyle.unit(560)
    readonly property real maxPoemWidth: KanteStyle.unit(760)
    readonly property real previewOpacity: 0.7

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property bool german: t("de", "en") === "de"
    readonly property real poemPt: KanteStyle.defaultFont.pointSize * poemScale * (width < narrowPx ? narrowScale : 1)

    // Which turn each line shows, and which line the keys act on.
    property var chosen: [0, 1, 1]
    property int current: 0
    // The answer: [{id, title, artist}], the query it answered, and whether one is awaited.
    property var found: []
    property string asked: ""
    readonly property bool awaiting: askLoad.running
    property bool again: false // the poem changed while a search ran
    property bool failedAsk: false
    property string failReason: ""

    readonly property string query: chosen.map(function (c, i) { return lines[i][c].q }).join(", ")
    readonly property bool museMissing: !app.muse && app.ready

    function text(i, c) { return german ? lines[i][c].de : lines[i][c].en }

    function turn(i, by) {
        var copy = chosen.slice()
        copy[i] = (chosen[i] + by + turnCount) % turnCount
        chosen = copy
        current = i
        settle.restart()
    }

    // One search at a time: `described` carries no query, so an answer can only be matched
    // to the search that is running. A change meanwhile waits (`again`) until it ends.
    function ask() {
        if (museMissing) {
            return
        }
        if (askLoad.running) {
            again = query !== asked
            return
        }
        if (query === asked && !failedAsk) {
            return
        }
        failedAsk = false
        asked = query
        askLoad.request = app.describe(query, answerCount)
    }

    // The search ended: read the answer. The first answer fades in, the second follows.
    function finish(outcome, reason) {
        if (again) {
            again = false
            ask()
            return
        }
        // The poem turned and `settle` has not asked yet: this answer is for the old poem.
        if (query !== asked) {
            return
        }
        if (outcome === "failed") {
            failedAsk = true
            failReason = reason
            return
        }
        // A second report after a failure (the player opened late) brings the answer.
        failedAsk = false
        found = JSON.parse(app.described)
        if (found.length === 0) {
            return
        }
        var ids = found.map(function (s) { return s.id })
        app.playList(JSON.stringify(ids), fadeS, "next")
    }

    function name(s) { return s.title + " · " + s.artist }

    LoadState {
        id: askLoad
        app: page.app
        display: false
        onFinished: function (kind, outcome, reason) { page.finish(outcome, reason) }
    }

    Component.onCompleted: {
        if (act === "turn") {
            chosen = [1, 1, 3]
            ask()
        }
    }

    Timer {
        id: settle
        interval: page.settleMs
        onTriggered: page.ask()
    }

    // One line: the poem text, its syllables, and the turn it would become.
    component Verse: Item {
        id: verse

        required property int index
        readonly property int turnNow: page.chosen[index]
        readonly property int turnNext: (turnNow + 1) % page.turnCount
        readonly property bool active: page.current === index

        Layout.fillWidth: true
        implicitHeight: body.implicitHeight

        Rectangle {
            width: KanteStyle.lineWidth * 2
            height: parent.height
            color: verse.active ? KanteStyle.focusColor : KanteStyle.ruleColor
        }

        ColumnLayout {
            id: body
            anchors { left: parent.left; right: parent.right; leftMargin: KanteStyle.unit(16) }
            spacing: KanteStyle.unit(4)

            RowLayout {
                Layout.fillWidth: true
                spacing: KanteStyle.unit(12)

                QQC2.Label {
                    textFormat: Text.PlainText
                    Layout.fillWidth: true
                    text: page.text(verse.index, verse.turnNow)
                    color: KanteStyle.strongTextColor
                    font: Qt.font({ family: page.serif, pointSize: page.poemPt })
                    wrapMode: Text.WordWrap
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    text: page.lines[verse.index][verse.turnNow].n + page.t(" Silben", " syllables")
                    color: KanteStyle.mutedTextColor
                    font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
                }
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: page.t("nächste: ", "next: ") + page.text(verse.index, verse.turnNext)
                color: KanteStyle.mutedTextColor
                opacity: page.previewOpacity
                font: KanteStyle.smallFont
                elide: Text.ElideRight
            }
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                poem.forceActiveFocus()
                page.turn(verse.index, 1)
            }
        }
        KanteHoverTip { text: page.t("Tippen wandelt die Zeile", "Tap to turn the line") }
    }

    FocusScope {
        id: poem
        anchors { fill: parent; margins: page.margin; topMargin: page.headRoom }
        focus: true
        activeFocusOnTab: true
        Accessible.role: Accessible.Pane
        Accessible.name: page.t("Gedicht: Zeile 1 bis 3 mit den Tasten 1, 2, 3 wandeln, Pfeile wählen und wandeln.",
                                "Poem: turn line 1 to 3 with keys 1, 2, 3; arrows choose and turn.")

        Keys.onPressed: function (e) { e.accepted = press(e.key) }

        // One key: 1–3 turn that line, ↑/↓ choose, →/space/Enter turn on, ← back.
        function press(k) {
            if (k >= Qt.Key_1 && k <= Qt.Key_3) {
                page.turn(k - Qt.Key_1, 1)
                return true
            }
            if (k === Qt.Key_Up || k === Qt.Key_Down) {
                page.current = (page.current + (k === Qt.Key_Up ? 2 : 1)) % 3
                return true
            }
            if (k === Qt.Key_Right || k === Qt.Key_Space || k === Qt.Key_Return || k === Qt.Key_Enter) {
                page.turn(page.current, 1)
                return true
            }
            if (k === Qt.Key_Left) {
                page.turn(page.current, -1)
                return true
            }
            return false
        }

        ColumnLayout {
            anchors.centerIn: parent
            width: Math.min(parent.width, page.maxPoemWidth)
            spacing: KanteStyle.unit(32)

            Repeater {
                model: 3
                delegate: Verse {}
            }

            KanteSectionLabel {
                text: page.t("Antwort", "Answer")
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                color: KanteStyle.strongTextColor
                font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 1.1)
                text: {
                    if (page.museMissing) {
                        return page.t("AudioMuse-AI fehlt: ohne Textsuche hat das Gedicht keine Antwort.",
                                      "AudioMuse-AI is missing: without text search the poem has no answer.")
                    }
                    if (page.failedAsk) {
                        return page.t("Die Suche ist fehlgeschlagen: ", "The search failed: ") + page.failReason
                    }
                    if (page.awaiting) {
                        return page.t("Das Gedicht wird gelesen …", "The poem is being read …")
                    }
                    if (page.asked === "") {
                        return page.t("Tippe auf eine Zeile, um sie zu wandeln.", "Tap a line to turn it.")
                    }
                    if (page.found.length === 0) {
                        return page.t("Keine Antwort: die Sammlung kennt nichts dazu.", "No answer: the collection knows nothing of it.")
                    }
                    var more = page.found.length > 1 ? page.t(", dann ", ", then ") + page.name(page.found[1]) : ""
                    return page.name(page.found[0]) + more
                }
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                visible: page.asked !== ""
                text: page.t("Gesucht (englisch): ", "Searched (English): ") + page.asked
                color: KanteStyle.mutedTextColor
                font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
                wrapMode: Text.WordWrap
            }
        }

        KanteBrackets { anchors.fill: parent; active: poem.activeFocus }
    }
}
