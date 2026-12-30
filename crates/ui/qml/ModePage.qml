import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "songs.js" as Songs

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

    /** Radio is what this mode is about: no notice that there is no song. */
    property bool ofRadio: false

    /** The player's status, parsed once per change. */
    readonly property var status: app ? JSON.parse(app.status) : ({})
    readonly property var song: status.song || null
    /** The internet radio that is on (`status.onAir`), or null: music without a song. */
    readonly property var onAir: status.onAir || null

    function t(de, en) { return Lang.t(de, en) }

    /** The song this mode takes along as it opens (`opens: song` in modes.yaml), else null. */
    property var carried: null

    // It is the mode's first voice. Until then a song that follows it is taken along instead:
    // the ended one must not come back.
    property bool voiced: false
    onSongChanged: {
        if (carried && !voiced && song && song.id !== carried.id) {
            carried = song
        }
    }

    // Asks for `count` songs to pick from, with the carried one among them: its energy and
    // valence are ranks, true only beside the others'. Returns the request's id.
    function askCatalog(count) {
        return carried ? app.loadCatalogWith(count, carried.id) : app.loadCatalog(count)
    }

    // The carried song as the first voice before `list`, songs of the mode's catalog; null
    // without one. What AudioMuse does not know of it, it borrows from a song of `list`, to
    // get neighbours.
    function firstVoice(list) {
        if (!carried) {
            return null
        }
        voiced = true
        var near = list[Math.floor(Math.random() * list.length)]
        var own = songOf(carried.id) || {}
        var bpm = own.bpm || carried.bpm
        return Object.assign({ energy: near.energy, valence: near.valence }, carried, own, {
            bpm: bpm || near.bpm, guessedBpm: !bpm
        })
    }

    function songOf(id) {
        return Songs.byId(JSON.parse(app.catalog), id)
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

    footer: RadioNotice {
        air: page.ofRadio ? null : page.onAir
    }

    TroubleMessage {
        app: page.app
        anchors.topMargin: bar.covered + Kirigami.Units.largeSpacing
    }
}
