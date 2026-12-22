import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang

// What every mode is: a page that fills the window, its own world drawn inside, and the
// thought behind it one tap away. A mode sets `thought` and `needs` and draws into the page.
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

    /** The player's status, parsed once per change. */
    readonly property var status: app ? JSON.parse(app.status) : ({})
    readonly property var song: status.song || null

    function t(de, en) { return Lang.t(de, en) }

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
    globalToolBarStyle: Kirigami.ApplicationHeaderStyle.ToolBar
    background: Rectangle { color: KanteStyle.backgroundColor }
    KanteScope { target: page }

    readonly property bool paused: status.paused === true
    readonly property var settings: app ? JSON.parse(app.settings) : ({})

    // Every mode can at least pause and set the volume, whatever else it offers.
    actions: [
        Kirigami.Action {
            text: page.paused ? page.t("Weiter", "Play") : page.t("Pause", "Pause")
            icon.name: page.paused ? "media-playback-start" : "media-playback-pause"
            enabled: page.song !== null
            onTriggered: page.paused ? page.app.resume() : page.app.pause()
        },
        VolumeAction {
            app: page.app
            settings: page.settings
        },
        Kirigami.Action {
            text: page.t("Gedanke", "The idea")
            icon.name: "help-about"
            onTriggered: thoughtDialog.open()
        }
    ]

    Thought {
        id: thoughtDialog
        title: page.title
        thought: page.thought
        needs: page.needs
    }

    TroubleMessage { app: page.app }
}
