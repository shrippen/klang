import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "../lang.js" as Lang
import "../radio.js" as Radio
import ".."
import "../volume.js" as Volume
import "../time.js" as Time

// Deck: a command line in a cyberdeck. Music is typed. Every command is one call on `app`:
//
//   ▶ Title · Artist  1:23 / 3:45                 ▁▂▄▆█▇▅▃▂▁   <- status bar: song, spectrum
//   > suche regen nacht                                          <- what was typed
//    1  Title            Artist           120  e0.42 v0.61      <- numbered results
//   klang> play 1                                                <- input line
//
// Results are numbered; `play 3`, `liste 1-4`, `pfad 2 7` take those numbers. The window
// is German and English: the commands too (`suche`/`search`, `ähnlich`/`like`), the answers
// follow the page language. A terminal look may leave Kante (agent.md): the colours are the
// deck's own.
//
// Screenshot hook (demo build only, window.arg): --act demo  types a few commands.
ModePage {
    id: page

    title: t("Deck", "Deck")
    thought: t(
        "Eine Kommandozeile im Cyberdeck. Musik wird getippt: suche, ähnlich, pfad, lauter. Für alle, die Wörter schneller finden als Bilder und für die die Maus nie die Hand war.",
        "A command line in a cyberdeck. Music is typed: search, like, path, louder. For those who find words faster than pictures and for whom the mouse was never the hand.")
    needs: t(
        "Katalog mit Energie, Stimmung und Tempo, Textsuche und Wege zwischen Liedern (AudioMuse-AI). „Ähnlich“ heißt: nah in Stimmung, Energie und Tempo.",
        "A catalog with energy, mood and tempo, text search and paths between songs (AudioMuse-AI). \"Like\" means close in mood, energy and tempo.")

    // The terminal's own colours.
    readonly property color paper: "#05080a"
    readonly property color bar: "#0b1512"
    readonly property color edge: "#17302a"
    readonly property color accent: "#59f09a"
    readonly property color ink: "#bfeed2"
    readonly property color typed: "#66aaee"
    readonly property color faint: "#77aa99"
    readonly property color alarm: "#ff8888"

    readonly property int catalogCount: 300
    readonly property int listCount: 12
    readonly property int searchCount: 8
    readonly property int likeCount: 6
    readonly property int pathSteps: 4
    readonly property int maxLines: 400
    readonly property real fadeS: 1.5
    readonly property real volumeStep: 0.1
    readonly property int scriptMs: 400
    readonly property int sparkCount: 24
    readonly property string sparkGlyphs: " ▁▂▃▄▅▆▇█"
    readonly property int titleWidth: 20
    readonly property int artistWidth: 16

    // The commands by every name they answer to.
    readonly property var aliases: ({
        hilfe: "help", help: "help", ls: "ls", suche: "search", search: "search",
        play: "play", "ähnlich": "like", like: "like", pfad: "path", path: "path",
        liste: "list", list: "list", danach: "next", next: "next", lauter: "up", louder: "up",
        leiser: "down", quieter: "down", pause: "pause", weiter: "resume", resume: "resume",
        stop: "stop", status: "status", clear: "clear"
    })

    readonly property string act: window ? window.arg("--act", "") : ""
    // The catalog of this mode's own load: `app.catalog` may hold another mode's.
    property var songs: []
    readonly property var spectrum: app ? JSON.parse(app.spectrum) : []
    readonly property real volume: Volume.of(settings)

    // id -> song: the catalog and every song a search has shown.
    property var known: ({})
    // The last numbered result; the numbers in the commands point into it.
    property var results: []
    // The load a command waits for ("describe"), and the typed commands still to run.
    property var script: []
    property var history: []
    property int historyAt: 0
    property bool greeted: false
    // What the catalog load said when it failed.
    property string catalogTrouble: ""

    function pad(text, width) {
        var s = String(text)
        return s.length > width ? s.slice(0, width - 1) + "…" : s + " ".repeat(width - s.length)
    }

    // Appends a line; the oldest go once there are more than `maxLines`.
    function say(kind, text, songId) {
        lines.append({ kind: kind, text: text, songId: songId || "" })
        while (lines.count > maxLines) {
            lines.remove(0)
        }
    }
    function fail(de, en) { say("err", t(de, en)) }

    function museMissing() {
        fail("AudioMuse-AI fehlt: ohne Analyse gibt es keine Suche nach Klang und keine Pfade.",
             "AudioMuse-AI is missing: without analysis there is no search by sound and no paths.")
    }

    // Why the catalog is empty: the load's own failure first, AudioMuse-AI only if it is missing.
    function catalogMissing() {
        if (catalogTrouble !== "") {
            say("err", catalogTrouble)
            return
        }
        if (!app.muse) {
            museMissing()
            return
        }
        fail("Der Katalog ist leer.", "The catalog is empty.")
    }

    // One numbered line: Nr, title, artist, bpm, energy, valence (a dash where unanalysed).
    function row(song, i) {
        var s = known[song.id] || song
        var bpm = s.bpm ? Math.round(s.bpm) : "-"
        var e = s.energy !== undefined ? "e" + s.energy.toFixed(2) : "e -  "
        var v = s.valence !== undefined ? "v" + s.valence.toFixed(2) : "v -  "
        return String(i + 1).padStart(2) + "  " + pad(s.title, titleWidth) + " "
            + pad(s.artist, artistWidth) + " " + String(bpm).padStart(3) + "  " + e + " " + v
    }

    function show(list) {
        if (list.length > 0) {
            results = list
        }
        list.forEach(function (song, i) { say("row", row(song, i), song.id) })
        if (list.length === 0) {
            say("dim", t("nichts gefunden", "nothing found"))
        }
    }

    function remember(list) { list.forEach(function (s) { known[s.id] = Object.assign({}, known[s.id], s) }) }

    // "3", "2-5", "all": the songs of the last result by number; null says what is wrong.
    function numbered(words) {
        var picked = []
        for (var i = 0; i < words.length; i++) {
            var w = words[i]
            var range = /^(\d+)-(\d+)$/.exec(w)
            if (w === "all" || w === "alle") {
                picked = picked.concat(results)
            } else if (range) {
                picked = picked.concat(results.slice(Number(range[1]) - 1, Number(range[2])))
            } else if (/^\d+$/.test(w) && results[Number(w) - 1]) {
                picked.push(results[Number(w) - 1])
            } else {
                fail("Keine Nr. " + w + " in der Liste.", "No no. " + w + " in the list.")
                return null
            }
        }
        if (picked.length === 0) {
            fail("Nr. fehlt: z. B. 1 3 oder 2-5.", "No. missing: e.g. 1 3 or 2-5.")
            return null
        }
        return picked
    }

    // A number of the last result, else a title or artist in the catalog.
    function find(word) {
        var w = word.trim().toLowerCase()
        if (/^\d+$/.test(w)) {
            return results[Number(w) - 1] || null
        }
        var hit = null
        songs.forEach(function (s) {
            if (!hit && s.title.toLowerCase().indexOf(w) >= 0) {
                hit = s
            }
        })
        songs.forEach(function (s) {
            if (!hit && s.artist.toLowerCase().indexOf(w) >= 0) {
                hit = s
            }
        })
        return hit
    }

    function ids(list) { return JSON.stringify(list.map(function (s) { return s.id })) }

    // ---- commands: each takes the rest of the line ----

    function cmdHelp() {
        say("dim", t(
            "ls · suche <text> · play <nr|text> · ähnlich · pfad <nr> <nr> · liste <nr…> · danach <nr…>\n"
            + "lauter · leiser · pause · weiter · stop · status · clear   (Nr: 3, 2-5, alle)\n"
            + "Pfeil hoch/runter: Verlauf, Tab: Befehl vervollständigen. Auch englisch: help, search, like, path, list, next.",
            "ls · search <text> · play <no|text> · like · path <no> <no> · list <no…> · next <no…>\n"
            + "louder · quieter · pause · resume · stop · status · clear   (no: 3, 2-5, all)\n"
            + "Arrow up/down: history, Tab: complete a command. German works too: hilfe, suche, ähnlich, pfad, liste, danach."))
    }

    function cmdLs() {
        if (songs.length === 0) {
            if (catalogLoad.running) {
                say("dim", t("Katalog lädt noch …", "The catalog is still loading …"))
                return
            }
            catalogMissing()
            return
        }
        show(songs.slice(0, listCount))
    }

    function cmdSearch(text) {
        if (text === "") {
            fail("suche <text>, z. B. suche regen nacht", "search <text>, e.g. search rainy night")
            return
        }
        if (!app.muse) {
            museMissing()
            return
        }
        say("call", "describe(\"" + text + "\", " + searchCount + ")")
        askLoad.request = app.describe(text, searchCount)
    }

    function described() {
        var found = JSON.parse(app.described)
        remember(found)
        show(found)
    }

    function playSong(id) {
        var picked = known[id]
        app.play(id)
        say("dim", "▶ " + (picked ? picked.title + " · " + picked.artist : id))
    }

    function cmdPlay(text) {
        if (text === "") {
            fail("play <nr|text>", "play <no|text>")
            return
        }
        var song = find(text)
        if (!song) {
            fail("Kein Lied „" + text + "“. Mit suche findest du eines.",
                 "No song \"" + text + "\". Use search to find one.")
            return
        }
        playSong(song.id)
    }

    // The catalog neighbours of the song playing, by valence, energy and tempo.
    function cmdLike() {
        if (!song) {
            fail("Nichts läuft.", "Nothing is playing.")
            return
        }
        var now = known[song.id]
        if (!now || now.energy === undefined) {
            fail("Das Lied ist nicht im Katalog analysiert: keine Nachbarn.",
                 "That song is not analysed in the catalog: no neighbours.")
            return
        }
        var found = JSON.parse(app.nearestMany(now.valence, now.energy, now.bpm || 0, Object.keys(known).length, JSON.stringify([now.id])))
        // Asked for all: the player's catalog may hold songs this page does not know.
        var near = found.filter(function (f) { return known[f.id] }).slice(0, likeCount).map(function (f) { return known[f.id] })
        say("call", "catalog.neighbours(\"" + now.title + "\", " + likeCount + ")")
        show(near)
    }

    function cmdPath(words) {
        var two = words.split(/\s+/).filter(function (w) { return w !== "" })
        if (two.length !== 2) {
            fail("pfad <nr> <nr>", "path <no> <no>")
            return
        }
        if (!app.muse) {
            museMissing()
            return
        }
        var from = find(two[0])
        var to = find(two[1])
        if (!from || !to) {
            fail("Diese Nr. gibt es nicht in der Liste.", "No such no. in the list.")
            return
        }
        say("call", "bridgePath(\"" + from.title + "\", \"" + to.title + "\", " + pathSteps + ")")
        var way = JSON.parse(app.bridgePath(from.id, to.id, pathSteps))
        if (way.length === 0) {
            fail("Zwischen den beiden findet sich kein Weg.", "No way was found between the two.")
            return
        }
        var stones = way.map(function (id) { return known[id] || { id: id, title: id, artist: "?" } })
        show(stones)
        say("dim", t("Spielen mit: liste alle", "Play with: list all"))
    }

    function cmdList(words, queued) {
        var picked = numbered(words.split(/\s+/).filter(function (w) { return w !== "" }))
        if (!picked) {
            return
        }
        if (queued) {
            app.queueList(ids(picked))
            say("dim", t("danach: ", "next: ") + Lang.count(picked.length, t("Lied", "song"), t("Lieder", "songs")))
            return
        }
        app.playList(ids(picked), fadeS, "next")
        say("dim", "▶ " + Lang.count(picked.length, t("Lied", "song"), t("Lieder", "songs")))
    }

    function cmdVolume(sign) {
        var v = Volume.stepped(volume, sign * volumeStep)
        app.setSetting("output.volume", JSON.stringify(v))
        say("dim", t("Pegel ", "Level ") + Math.round(v * 100))
    }

    // The status line of an internet radio: no length, only the time heard.
    function radioLine() {
        return (paused || onAir.state === "failed" ? "❚❚ " : "▶ ") + Radio.title(onAir) + (onAir.title ? " · " + onAir.name : "") + "  "
            + Time.clock(status.position || 0) + " / Live"
    }

    function cmdStatus() {
        if (onAir) {
            say("dim", radioLine())
            return
        }
        if (!song) {
            say("dim", t("▮ leer", "▮ idle"))
            return
        }
        var state = paused ? "❚❚ " : "▶ "
        var len = status.length ? " / " + Time.clock(status.length) : ""
        say("dim", state + song.title + " · " + song.artist + "  " + Time.clock(status.position || 0) + len)
        if (status.next && status.next.song) {
            say("dim", t("danach: ", "next: ") + status.next.song.title)
        }
        say("dim", t("Pegel ", "Level ") + Math.round(volume * 100))
    }

    // The handler of each command, ready to take the rest of the line.
    function handlers(rest) {
        return {
            help: cmdHelp,
            ls: cmdLs,
            search: function () { cmdSearch(rest) },
            play: function () { cmdPlay(rest) },
            like: cmdLike,
            path: function () { cmdPath(rest) },
            list: function () { cmdList(rest, false) },
            next: function () { cmdList(rest, true) },
            up: function () { cmdVolume(1) },
            down: function () { cmdVolume(-1) },
            pause: function () { app.pause(); say("dim", "❚❚") },
            resume: function () { app.resume(); say("dim", "▶") },
            stop: function () { app.stop(); say("dim", "■") },
            status: cmdStatus,
            clear: function () { lines.clear() }
        }
    }

    function run(line) {
        var s = line.trim()
        if (s === "") {
            return
        }
        say("typed", "> " + s)
        var space = s.search(/\s/)
        var word = (space < 0 ? s : s.slice(0, space)).toLowerCase()
        var rest = space < 0 ? "" : s.slice(space).trim()
        var verb = aliases[word]

        if (!verb) {
            fail("Kenne ich nicht: " + word + ". Tippe hilfe.", "Unknown: " + word + ". Type help.")
            return
        }
        handlers(rest)[verb]()
    }

    function submit(text) {
        var s = text.trim()
        if (s !== "") {
            history.push(s)
            historyAt = history.length
        }
        run(s)
    }

    // Tab: a command name completes; several candidates are listed.
    function complete(text) {
        if (/\s/.test(text) || text === "") {
            return text
        }
        var w = text.toLowerCase()
        var names = Object.keys(aliases).filter(function (n) { return n.indexOf(w) === 0 }).sort()
        if (names.length === 0) {
            return text
        }
        if (names.length === 1) {
            return names[0] + " "
        }
        say("dim", names.join("  "))
        var prefix = names[0]
        names.forEach(function (n) {
            while (n.indexOf(prefix) !== 0) {
                prefix = prefix.slice(0, -1)
            }
        })
        return prefix
    }

    function sparkline() {
        var out = ""
        var stride = Math.max(1, Math.floor(spectrum.length / sparkCount))
        for (var i = 0; i < sparkCount && i * stride < spectrum.length; i++) {
            var v = Math.max(0, Math.min(1, spectrum[i * stride]))
            out += sparkGlyphs[Math.min(sparkGlyphs.length - 1, Math.floor(v * sparkGlyphs.length))]
        }
        return out
    }

    function greet() {
        if (greeted || songs.length === 0) {
            return
        }
        greeted = true
        say("dim", "klang deck · " + Lang.count(songs.length, t("Lied", "song"), t("Lieder", "songs")) + t(" im Speicher · tippe hilfe", " in memory · type help"))
        if (act === "demo") {
            script = ["ls", "suche slow piano at night", "play 1", "ähnlich", "pfad 1 4", "lauter"]
        }
    }

    // The catalog load ended: a failure or an empty catalog says why, in the terminal.
    function catalogDone(outcome, reason) {
        catalogTrouble = outcome === "failed" ? reason : ""
        if (outcome !== "failed") {
            songs = JSON.parse(app.catalog)
        }
        if (outcome !== "failed" && songs.length > 0) {
            return
        }
        catalogMissing()
    }

    onSongsChanged: {
        remember(songs)
        greet()
    }

    Component.onCompleted: {
        catalogLoad.request = app.loadCatalog(catalogCount)
        input.forceActiveFocus()
    }

    // The catalog and a search are loads of their own; either may be out while the other ends.
    LoadState {
        id: catalogLoad
        app: page.app
        display: false
        onFinished: function (kind, outcome, reason) { page.catalogDone(outcome, reason) }
    }

    LoadState {
        id: askLoad
        app: page.app
        display: false
        onFinished: function (kind, outcome, reason) {
            if (outcome === "failed") {
                page.say("err", reason)
                return
            }
            page.described()
        }
    }

    // The screenshot script: one command at a time, when the last load is done.
    Timer {
        interval: page.scriptMs
        running: page.script.length > 0
        repeat: true
        onTriggered: {
            if (askLoad.running || catalogLoad.running) {
                return
            }
            var next = page.script[0]
            if (next === "ähnlich" && !page.song) {
                return
            }
            page.script = page.script.slice(1)
            page.submit(next)
        }
    }

    ListModel { id: lines }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: page.margin
        spacing: 0

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: page.paper
            border.color: page.edge
            clip: true

            // Clicking the terminal puts the cursor back in the input line.
            MouseArea {
                anchors.fill: parent
                onClicked: input.forceActiveFocus()
            }

            ColumnLayout {
                anchors.fill: parent
                spacing: 0

                // Status bar: what plays, and the spectrum (30 Hz to 16 kHz, left to right).
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: statusLine.implicitHeight + KanteStyle.unit(10)
                    color: page.bar

                    RowLayout {
                        anchors { fill: parent; leftMargin: KanteStyle.unit(10); rightMargin: KanteStyle.unit(10) }
                        spacing: KanteStyle.unit(16)

                        Text {
                            id: statusLine
                            textFormat: Text.PlainText
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            color: page.accent
                            font: KanteStyle.monoFont(Kirigami.Theme.defaultFont.pointSize, false)
                            text: page.onAir ? page.radioLine()
                                : !page.song ? "▮ " + page.t("leer", "idle")
                                : (page.paused ? "❚❚ " : "▶ ") + page.song.title + " · " + page.song.artist
                                  + "  " + Time.clock(page.status.position || 0)
                                  + (page.status.length ? " / " + Time.clock(page.status.length) : "")
                        }
                        Text {
                            id: sparkText
                            textFormat: Text.PlainText
                            color: page.accent
                            font: KanteStyle.monoFont(Kirigami.Theme.defaultFont.pointSize, false)
                            text: page.sparkline()
                            Accessible.ignored: true
                            KanteHoverTip {
                                text: page.t("Spektrum, 30 Hz bis 16 kHz, links tief, rechts hoch",
                                             "Spectrum, 30 Hz to 16 kHz, low left, high right")
                            }
                        }
                    }
                    Rectangle { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 1; color: page.edge }
                }

                ListView {
                    id: view
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.margins: KanteStyle.unit(10)
                    clip: true
                    model: lines
                    QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
                    Wheel { target: view }
                    onCountChanged: Qt.callLater(view.positionViewAtEnd)
                    Accessible.role: Accessible.List
                    Accessible.name: page.t("Ausgabe", "Output")

                    delegate: Text {
                        textFormat: Text.PlainText
                        width: view.width
                        wrapMode: Text.WrapAnywhere
                        text: model.text
                        font: KanteStyle.monoFont(Kirigami.Theme.defaultFont.pointSize, false)
                        color: model.kind === "err" ? page.alarm
                             : model.kind === "typed" ? page.typed
                             : model.kind === "call" ? page.faint
                             : model.kind === "dim" ? page.faint : page.ink

                        // A numbered row plays on a click.
                        MouseArea {
                            anchors.fill: parent
                            enabled: model.songId !== ""
                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onClicked: { page.playSong(model.songId); input.forceActiveFocus() }
                        }
                    }
                }

                // Example commands: a click runs one.
                Flow {
                    Layout.fillWidth: true
                    Layout.margins: KanteStyle.unit(6)
                    spacing: KanteStyle.unit(6)

                    Repeater {
                        model: page.t(
                            ["ls", "suche rain at night", "play 6", "ähnlich", "pfad 6 9", "liste 1-5", "lauter", "stop"],
                            ["ls", "search rain at night", "play 6", "like", "path 6 9", "list 1-5", "louder", "stop"])

                        delegate: Rectangle {
                            required property string modelData
                            implicitWidth: chipText.implicitWidth + KanteStyle.unit(16)
                            implicitHeight: chipText.implicitHeight + KanteStyle.unit(6)
                            color: "transparent"
                            border.color: chipArea.containsMouse ? page.accent : page.edge

                            Text {
                                id: chipText
                                textFormat: Text.PlainText
                                anchors.centerIn: parent
                                text: parent.modelData
                                color: page.accent
                                font: KanteStyle.monoFont(Kirigami.Theme.defaultFont.pointSize * 0.85, false)
                            }
                            MouseArea {
                                id: chipArea
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: { page.submit(parent.modelData); input.forceActiveFocus() }
                                Accessible.role: Accessible.Button
                                Accessible.name: parent.modelData
                            }
                        }
                    }
                }

                // The input line.
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: promptRow.implicitHeight + KanteStyle.unit(14)
                    color: "transparent"
                    Rectangle { anchors { left: parent.left; right: parent.right; top: parent.top } height: 1; color: page.edge }

                    RowLayout {
                        id: promptRow
                        anchors { fill: parent; leftMargin: KanteStyle.unit(10); rightMargin: KanteStyle.unit(10) }
                        spacing: KanteStyle.unit(8)

                        Text {
                            textFormat: Text.PlainText
                            text: "klang>"
                            color: page.accent
                            font: KanteStyle.monoFont(Kirigami.Theme.defaultFont.pointSize, true)
                        }
                        TextInput {
                            id: input
                            objectName: "deckInput"
                            Layout.fillWidth: true
                            color: "#e6fff0"
                            selectionColor: page.accent
                            selectedTextColor: page.paper
                            font: KanteStyle.monoFont(Kirigami.Theme.defaultFont.pointSize, false)
                            focus: true
                            activeFocusOnTab: true
                            Accessible.role: Accessible.EditableText
                            Accessible.name: page.t("Befehl", "Command")

                            onAccepted: {
                                page.submit(text)
                                text = ""
                            }
                            Keys.onTabPressed: function (e) { text = page.complete(text); cursorPosition = text.length; e.accepted = true }
                            Keys.onUpPressed: {
                                if (page.history.length > 0) {
                                    page.historyAt = Math.max(0, page.historyAt - 1)
                                    text = page.history[page.historyAt]
                                }
                            }
                            Keys.onDownPressed: {
                                page.historyAt = Math.min(page.history.length, page.historyAt + 1)
                                text = page.history[page.historyAt] || ""
                            }
                        }
                    }
                }
            }
        }
    }
}
