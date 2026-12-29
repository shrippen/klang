import QtQuick
import QtQuick.Layouts
import Kante
import ".."
import "../comingqueue.js" as Coming
import "linie.js" as Line
import "../tempo.js" as Tempo

// Linie: the queue as a railway line. Every song is a stop with the clock time it begins, the
// person sits in the train and says how far it goes. It holds the queue: never a scene.
//
//   [ sign: next stop, terminus ]   LinieSign
//   [ carriage and landscape    ]   LinieRide: the 3D ride (LinieStage, Vulkan) or
//                                   LinieCarriage, shaders/linie-land.frag
//   [ map, or rows when narrow  ]   LinieMap, LinieRows (stops dragged by LinieGrip)
//   [ platform: queues aside    ]   LiniePlatform
//
// Screenshot hooks (demo build only, window.arg): --hour 23  the sky at that hour.
//   --act play|pause  the library's songs are put on (and held), from the --from'th.
ModePage {
    id: page
    byPointer: true

    title: t("Linie", "Line")
    thought: t(
        "Eine Warteschlange ist ein Versprechen über Zeit. Hier ist sie eine Strecke: jedes Lied ein Halt mit Uhrzeit, du sitzt im Zug und bestimmst, wie weit er fährt.",
        "A queue is a promise about time. Here it is a line: every song is a stop with a clock time, you sit in the train and you decide how far it goes.")
    needs: t(
        "Die Warteschlange und die Länge jedes Lieds. Um die Strecke zu verlängern: Stimmung, Energie und Tempo aus AudioMuse-AI (ähnliche Lieder aus einer Stichprobe der Sammlung).",
        "The queue and every song's length. To lengthen the line: mood, energy and tempo from AudioMuse-AI (similar songs from a sample of the library).")

    readonly property int catalogCount: 300
    readonly property int narrowBelow: KanteStyle.unit(700)
    // Stops closer than this would let their labels touch.
    readonly property real stopGap: KanteStyle.unit(46)
    // The map's room before the first stop and behind the terminus.
    readonly property real leadIn: KanteStyle.unit(48)
    readonly property real tail: KanteStyle.unit(280)
    readonly property real rowHeight: KanteStyle.unit(44)
    // A row stands for a song of this length when the terminus is dragged past the last.
    readonly property real rowSongS: 200
    // How far off the line a dragged stop is dropped from it.
    readonly property real offLine: KanteStyle.unit(70)
    readonly property color lineColor: KanteStyle.labelColor("yellow")
    readonly property int tickMs: 1000

    readonly property var queue: app ? JSON.parse(app.queue) : ({})
    readonly property var entries: queue.entries || []
    readonly property var heard: Coming.heard(status, queue)
    readonly property int current: heard.entry ? heard.entry.key : -1
    readonly property real songLength: heard.length
    readonly property real position: heard.position
    readonly property var stops: Line.stops(entries, current, songLength)
    readonly property var ahead: stops.filter(function (s) { return s.state === Line.State.Ahead })
    readonly property real endT: Line.endOf(stops)
    readonly property bool empty: entries.length === 0
    readonly property bool narrow: width < narrowBelow
    readonly property var plan: narrow ? Line.rows(stops, rowHeight, rowSongS)
        : Line.layout(stops, width - leadIn - tail, stopGap)
    readonly property string repeats: status.repeat || "off"
    // The song playing follows itself: nothing behind it has a time.
    readonly property bool looping: repeats === "one"
    // A station is on: the queue stands, and no stop has a time.
    readonly property bool onStation: heard.air !== null
    readonly property string afterwards: looping ? t("danach dasselbe Lied noch einmal", "then the same song again")
        : repeats === "all" ? t("danach von vorn", "then from the start again")
        : t("danach fährt klang nach Gehör weiter", "after that klang goes on by ear")
    readonly property var catalog: load.phase === "ok" ? JSON.parse(app.catalog) : []

    /** The clock, epoch s. */
    property real now: Date.now() / 1000
    // Song seconds per second heard.
    readonly property real pace: Tempo.ratio(status)
    property real forcedHour: window && window.arg ? Number(window.arg("--hour", "-1")) : -1
    readonly property real hour: forcedHour >= 0 ? forcedHour
        : new Date(now * 1000).getHours() + new Date(now * 1000).getMinutes() / 60
    readonly property string act: window && window.arg ? window.arg("--act", "") : ""

    // The stop the keys chose (a key); the song playing until then.
    property int picked: -1
    readonly property int selected: stops.some(function (s) { return s.key === picked }) ? picked
        : current >= 0 ? current : stops.length > 0 ? stops[0].key : -1
    // The keys are in use: the chosen stop shows a ring.
    property bool keyed: false
    // Where the dragged terminus stands (s on the line), else null.
    property var dragT: null
    readonly property var taken: dragT === null ? [] : Line.beyond(stops, dragT)
    // What was taken off while the toast is up ([{key, id, title}]), the queue's keys with
    // those still in place, and what an undo still owes: {known, waits: [{id, before}]}.
    property var removed: []
    property var order: []
    property var owed: null
    property string note: ""
    // Songs asked for that the queue does not show yet.
    property var asked: []

    function clockAt(t) { return onStation || (looping && t > 0) ? "--:--" : Line.hhmm(Line.when(t, position, now, pace)) }
    function stopName(stop) {
        var number = ahead.findIndex(function (s) { return s.key === stop.key }) + 1
        var which = stop.state === Line.State.Passed ? t("Vorbei", "Passed")
            : stop.state === Line.State.Now ? t("Im Zug", "Now")
            : t("Halt ", "Stop ") + number
        return which + ", " + clockAt(stop.start) + ", " + stop.title + ", " + stop.artist
    }

    // ---- what the person does with the line -------------------------------------------

    // The hook `--act`: the screenshots and tools/modes-check.sh need a train under way.
    function perform() {
        if (act === "" || catalog.length === 0) {
            return
        }
        var ids = catalog.map(function (s) { return s.id })
        app.playFrom(JSON.stringify(ids), Number(window.arg("--from", "0")), 0, "never")
        if (act === "pause") {
            app.pause()
        }
    }
    onCatalogChanged: perform()

    function jump(key) {
        if (key >= 0) {
            app.jump(key)
        }
    }

    // `before` as `queueMove` takes it; undefined: nothing to do.
    function move(key, before) {
        if (before !== undefined) {
            app.queueMove(key, before)
        }
    }

    // A dragged stop let go: `at` px along the line, `off` px beside it.
    function drop(key, at, off) {
        if (off > offLine) {
            takeOff([key])
            return
        }
        move(key, Line.dropBefore(stops, plan.xs, key, at, Line.xOf(plan, position)))
    }

    // The song playing stays. While the toast is up, what goes joins the same undo.
    function takeOff(keys) {
        if (!undo.shown) {
            removed = []
            order = []
        }
        var out = removed.map(function (r) { return r.key })
        var gone = stops.filter(function (s) {
            return keys.indexOf(s.key) >= 0 && s.state !== Line.State.Now && out.indexOf(s.key) < 0
        })
        if (gone.length === 0) {
            return
        }
        order = Line.merged(order, entries.map(function (e) { return e.key }), out)
        removed = removed.concat(gone.map(function (s) { return { key: s.key, id: s.id, title: s.title } }))
        gone.forEach(function (s) { app.queueRemove(s.key) })

        undo.title = removed.length === 1 ? removed[0].title : removed.length + t(" Halte", " stops")
        undo.show()
    }

    // Adds what was taken off at the end, in the order it had; each then goes back to its
    // place, once the queue shows it (it has a new key).
    function putBack() {
        var gone = removed.map(function (r) { return r.key })
        var back = removed.slice().sort(function (a, b) { return order.indexOf(a.key) - order.indexOf(b.key) })
        var keys = entries.map(function (e) { return e.key })
        var left = keys.filter(function (k) { return gone.indexOf(k) < 0 })
        var waits = back.map(function (r) { return { id: r.id, before: Line.placeOf(order, r.key, left) } })

        owed = { known: owed ? owed.known : keys, waits: (owed ? owed.waits : []).concat(waits) }
        app.queueAdd(JSON.stringify(back.map(function (r) { return r.id })), "end")
        removed = []
    }

    function payBack() {
        if (!owed) {
            return
        }
        var known = owed.known.slice()
        var waits = owed.waits.filter(function (wait) {
            var back = entries.find(function (e) { return e.song.id === wait.id && known.indexOf(e.key) < 0 })
            if (!back) {
                return true
            }
            known.push(back.key)
            if (wait.before >= 0) {
                app.queueMove(back.key, wait.before)
            }
            return false
        })
        owed = waits.length > 0 ? { known: known, waits: waits } : null
    }

    // Songs like the last one that are not queued, nearest first: [{id, duration}].
    function similar() {
        if (catalog.length === 0) {
            return []
        }
        var from = Line.anchor(entries, catalog)
        var queued = entries.map(function (e) { return e.song.id }).concat(asked)
        var long = {}
        catalog.forEach(function (s) { long[s.id] = s.duration })
        return JSON.parse(app.nearestMany(from.valence, from.energy, from.bpm || 0, catalog.length, JSON.stringify(queued)))
            .map(function (n) { return { id: n.id, duration: long[n.id] } })
    }

    // Why no song could join.
    function whyNone() {
        if (load.phase === "loading") {
            return t("Die Sammlung lädt noch.", "The library is still loading.")
        }
        if (load.phase === "failed") {
            return t("Die Sammlung ließ sich nicht laden: ", "The library did not load: ") + load.reason
        }
        if (catalog.length === 0) {
            return t("Die Sammlung hat keine analysierten Lieder: die Strecke lässt sich nicht verlängern.",
                     "The library has no analysed songs: the line cannot be lengthened.")
        }
        return t("Nichts Ähnliches mehr: weiter geht es nach Gehör.", "Nothing alike left: klang goes on by ear.")
    }

    function add(ids) {
        note = ids.length > 0 ? "" : whyNone()
        if (ids.length > 0) {
            asked = asked.concat(ids)
            app.queueAdd(JSON.stringify(ids), "end")
        }
    }

    // The terminus put at `t` s.
    function endAt(t) {
        if (t < endT) {
            takeOff(Line.beyond(stops, t))
            return
        }
        var ids = Line.extension(similar(), endT, t)
        if (ids.length > 0 || t - endT > rowSongS / 2) {
            add(ids)
        }
    }

    function earlier() {
        if (ahead.length > 0) {
            takeOff([ahead[ahead.length - 1].key])
        }
    }

    function further() {
        add(similar().slice(0, 1).map(function (s) { return s.id }))
    }

    // ---- the keys -----------------------------------------------------------------------

    function choose(by) {
        var at = stops.findIndex(function (s) { return s.key === selected })
        var next = stops[Math.max(0, Math.min(stops.length - 1, at + by))]
        if (next) {
            picked = next.key
        }
    }

    function removeChosen() {
        var at = stops.findIndex(function (s) { return s.key === selected })
        var key = selected
        // The song playing stays, and so does the choice.
        if (at >= 0 && stops[at].state !== Line.State.Now && at + 1 < stops.length) {
            picked = stops[at + 1].key
        }
        takeOff([key])
    }

    // True when the key was the line's.
    function pressed(event) {
        var shifted = event.modifiers & Qt.ShiftModifier
        switch (event.key) {
        case Qt.Key_Left:
        case Qt.Key_Up:
            shifted ? move(selected, Line.stepBefore(stops, selected, -1)) : choose(-1)
            return true
        case Qt.Key_Right:
        case Qt.Key_Down:
            shifted ? move(selected, Line.stepBefore(stops, selected, 1)) : choose(1)
            return true
        case Qt.Key_Return:
        case Qt.Key_Enter:
            jump(selected)
            return true
        case Qt.Key_Delete:
        case Qt.Key_Backspace:
            removeChosen()
            return true
        case Qt.Key_Plus:
        case Qt.Key_Equal:
            further()
            return true
        case Qt.Key_Minus:
            earlier()
            return true
        }
        return false
    }

    onEntriesChanged: {
        payBack()
        asked = asked.filter(function (id) { return !entries.some(function (e) { return e.song.id === id }) })
    }
    onDragTChanged: note = ""
    Component.onCompleted: {
        load.request = app.loadCatalog(catalogCount)
        stage.forceActiveFocus()
    }

    Timer {
        interval: page.tickMs
        running: page.visible
        repeat: true
        onTriggered: page.now = Date.now() / 1000
    }

    // The catalog is only asked for songs to add: the line stands without it.
    LoadState {
        id: load
        app: page.app
        display: false
        // What the note said about the load is over with it.
        onFinished: page.note = ""
    }

    ColumnLayout {
        id: stage
        anchors.fill: parent
        spacing: 0
        focus: true
        activeFocusOnTab: true
        Accessible.name: page.t("Strecke: Pfeile wählen einen Halt, Eingabe fährt hin, Umschalt und Pfeile verschieben, Entf streicht, Plus und Minus verlegen die Endstation.",
                                "Line: arrows choose a stop, Return goes there, Shift and arrows move it, Delete removes, plus and minus move the terminus.")

        Keys.onPressed: function (event) {
            if (page.empty || !page.pressed(event)) {
                return
            }
            page.keyed = true
            event.accepted = true
        }

        LinieSign {
            host: page
            visible: !page.empty
            Layout.fillWidth: true
        }
        LinieRide {
            objectName: "ride"
            host: page
            Layout.fillWidth: true
            Layout.fillHeight: !page.narrow || page.empty
            Layout.preferredHeight: KanteStyle.unit(150)
            Layout.minimumHeight: KanteStyle.unit(120)
        }
        LinieMap {
            objectName: "map"
            host: page
            visible: !page.narrow && !page.empty
            Layout.fillWidth: true
            Layout.preferredHeight: KanteStyle.unit(200)
        }
        LinieRows {
            objectName: "rows"
            host: page
            visible: page.narrow && !page.empty
            Layout.fillWidth: true
            Layout.fillHeight: true
        }

        KanteEmptyState {
            objectName: "linieEmpty"
            visible: page.empty
            Layout.fillWidth: true
            Layout.margins: page.margin
            title: page.t("Kein Zug unterwegs", "No train running")
            text: platform.visible
                ? page.t("Leg etwas auf, oder steig am Bahnsteig wieder ein.", "Put something on, or board again at the platform.")
                : page.t("Leg etwas auf, dann fährt die Strecke los.", "Put something on and the line sets off.")

            KanteButton {
                visible: !!page.window && !!page.window.openMode
                text: page.t("Zum Player", "To the player")
                onClicked: Qt.callLater(page.window.openMode, "jetzt")
            }
        }

        KanteLegend {
            visible: !page.empty
            Layout.fillWidth: true
            Layout.leftMargin: page.margin
            Layout.rightMargin: page.margin
            Layout.topMargin: KanteStyle.unit(4)
            Layout.bottomMargin: KanteStyle.unit(8)
            model: [
                { color: page.lineColor, marker: "line", text: page.narrow ? page.t("Strecke", "Line") : page.t("Strecke: Abstand ist Liedlänge", "Line: distance is song length") },
                { color: page.lineColor, marker: "ring", text: page.narrow ? page.t("Lied (doppelt: als Nächstes)", "Song (double: up next)")
                    : page.t("Halt: ein Lied beginnt (doppelt: als Nächstes)", "Stop: a song begins (double: up next)") },
                { color: KanteStyle.mutedTextColor, marker: "line", text: page.narrow ? page.t("┄ danach", "┄ beyond") : page.t("gestrichelt: hinter der Endstation", "dashed: beyond the terminus") }
            ]
        }

        LiniePlatform {
            id: platform
            objectName: "platform"
            host: page
            Layout.fillWidth: true
        }
    }

    KanteToast {
        id: undo
        objectName: "linieUndo"
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: page.margin }
        width: Math.min(implicitWidth, page.width - 2 * page.margin)
        life: 10000
        text: page.t("Aus der Fahrt genommen", "Taken off the line")
        actionText: page.t("Rückgängig", "Undo")
        onActionTriggered: page.putBack()
    }
}
