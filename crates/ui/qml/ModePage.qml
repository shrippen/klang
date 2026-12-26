import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang

// What every mode is: a page that fills the window, its own world drawn inside, a bar over it
// when asked for (`ModeBar`) and the thought behind it one tap away. A mode sets `thought` and
// `needs` and draws into the page.
Kirigami.Page {
    id: page

    /** The KlangApp object (properties: status, level, beats, catalog, shelf, …). */
    property var app
    /** The window, for its size and `t`. */
    property var window
    /** Why this mode exists: what it says about music. */
    property string thought: ""
    /** What it needs from Navidrome and AudioMuse-AI. */
    property string needs: ""

    /** The pointer plays this mode, or what one watches meanwhile is at the top: the mouse brings
     *  the bar only at the very edge of the window. */
    property bool byPointer: false

    /** The player's status, parsed once per change. */
    readonly property var status: app ? JSON.parse(app.status) : ({})
    readonly property var song: status.song || null

    function t(de, en) { return Lang.t(de, en) }

    /** The song this mode takes along as it opens (`opens: song` in modes.yaml), else null. */
    property var carried: null
    // `carried` with AudioMuse's energy, valence and tempo; null if it has none.
    property var carriedSound: null

    // It is the mode's first voice. Until then a song that follows it is taken along instead:
    // the ended one must not come back.
    property bool voiced: false
    onSongChanged: {
        if (carried && !voiced && song && song.id !== carried.id) {
            carried = song
        }
    }

    // Asks AudioMuse about the carried song, then calls `then`, which loads the mode's catalog:
    // that is a sample of the library and may lack the song. Each load replaces `catalog`.
    function meetCarried(then) {
        if (!carried) {
            then()
            return
        }
        meeting.then = then
        meeting.request = app.loadSounds(JSON.stringify([carried.id]))
    }

    // The carried song as the first voice before `list`, the mode's catalog; null without one.
    // Unknown to AudioMuse, it borrows the values of a song of `list` to get neighbours.
    function firstVoice(list) {
        if (!carried) {
            return null
        }
        voiced = true
        if (carriedSound && carriedSound.id === carried.id) {
            return carriedSound
        }
        var near = list[Math.floor(Math.random() * list.length)]
        return Object.assign({}, carried, {
            energy: near.energy, valence: near.valence,
            bpm: carried.bpm || near.bpm, guessedBpm: !carried.bpm
        })
    }

    LoadState {
        id: meeting
        property var then: null
        app: page.app
        display: false
        onFinished: function (kind, outcome) {
            var next = meeting.then
            if (!next) {
                return
            }
            meeting.then = null
            if (outcome === "ok") {
                page.carriedSound = JSON.parse(page.app.catalog)[0] || null
            }
            next()
        }
    }

    // What stands at the window's edge (text, legend, buttons) keeps this far from it; a stage
    // or picture is drawn to the edge.
    readonly property real margin: KanteStyle.unit(20)
    // At the top it also stays clear of the bar, whether that is there or not: nothing moves.
    readonly property real headRoom: bar.room + KanteStyle.unit(8)
    // Text on the stage (dark in every look) that stands back, still 4.5:1.
    readonly property color stageMutedColor: Qt.alpha(KanteStyle.stageTextColor, 0.7)

    /** Whether "Listen on" is set to headphones. */
    readonly property bool headphones: settings.dsp ? settings.dsp.hearing === "headphones" : false
    /** What one misses without headphones; a mode with places in space sets it. */
    property string withoutPhones: ""
    /** The line such a mode shows: what is missed, or why binaural is off, else "". */
    readonly property string earsHint: !headphones ? withoutPhones
        : status.binaural === false
            ? t("Kopfhörer gewählt, aber binaurales Hören geht auf diesem Ausgabegerät nicht (meist weder 44,1 noch 48 kHz).",
                "Headphones chosen, but binaural hearing does not work on this output device (mostly neither 44.1 nor 48 kHz).")
            : ""

    // How loud each song id sounds now, from the engine (after strip and place). A mode binds
    // `heard` to it; a function, so that the others do not pay for it at every status.
    function loudBySong() {
        var levels = {}
        var voices = status.voices || []
        for (var i = 0; i < voices.length; i++) {
            levels[voices[i].id] = voices[i].heard
        }
        return levels
    }

    padding: 0
    globalToolBarStyle: Kirigami.ApplicationHeaderStyle.None
    background: Rectangle { color: KanteStyle.backgroundColor }
    KanteScope { target: page }

    readonly property bool paused: status.paused === true
    readonly property var settings: app ? JSON.parse(app.settings) : ({})

    /** The idea's dialog is open. */
    readonly property bool telling: thoughtDialog.visible
    function tellThought() { thoughtDialog.open() }

    Thought {
        id: thoughtDialog
        objectName: "thought"
        title: page.title
        thought: page.thought
        needs: page.needs
        onClosed: Qt.callLater(bar.restore)
    }

    // Every mode can at least be left, paused and set in volume: by the bar, which the pointer
    // and the keys the mode does not take bring.
    ModeBar {
        id: bar
        objectName: "modeBar"
        page: page
    }
    HoverHandler { onPointChanged: bar.moved(point.position) }
    // Connected late: after a mode's own handlers on the page, which may take the key.
    Component.onCompleted: Keys.pressed.connect(bar.keyPressed)

    TroubleMessage {
        app: page.app
        anchors.topMargin: bar.covered + Kirigami.Units.largeSpacing
    }
}
