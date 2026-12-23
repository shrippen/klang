import QtQuick

// One display or visualizer by its name, as large as it is given.
Loader {
    id: view

    /** The KlangApp object. */
    property var app
    /** One of displays.js COVER. */
    property string name: "wave"
    property bool live: false
    // What the waveform shows (see Waveform.qml).
    property string songId: ""
    property real position: 0
    property real length: 0
    property bool playable: false
    /** The cover's colour, for the visualizers. */
    property color tint: "transparent"
    /** Another waveform on the page loads the same song: this one only shows it. */
    property bool asks: true
    /** A small one to choose from: it asks for no grid. */
    property bool preview: false

    sourceComponent: ({
        wave: wave,
        spectrum: spectrum,
        spectrogram: spectrogram,
        loudness: loudness,
        vu: vu,
        night: night,
        mountains: mountains,
        prism: prism,
        clock: clock
    })[name]

    Component {
        id: wave
        Waveform {
            objectName: "waveDisplay"
            app: view.app
            songId: view.songId
            position: view.position
            length: view.length
            playable: view.playable
            asks: view.asks
        }
    }
    Component {
        id: spectrum
        SpectrumDisplay {
            objectName: "spectrumDisplay"
            app: view.app
            live: view.live
        }
    }
    Component {
        id: spectrogram
        SpectrogramDisplay {
            objectName: "spectrogramDisplay"
            app: view.app
            live: view.live
        }
    }
    Component {
        id: loudness
        LoudnessDisplay {
            objectName: "loudnessDisplay"
            app: view.app
            live: view.live
        }
    }
    Component {
        id: vu
        VuDisplay {
            objectName: "vuDisplay"
            app: view.app
            live: view.live
        }
    }
    Component {
        id: night
        NightDisplay {
            objectName: "nightDisplay"
            app: view.app
            live: view.live
            tint: view.tint
        }
    }
    Component {
        id: mountains
        MountainDisplay {
            objectName: "mountainsDisplay"
            app: view.app
            live: view.live
            tint: view.tint
        }
    }
    Component {
        id: prism
        PrismDisplay {
            objectName: "prismDisplay"
            app: view.app
            live: view.live
            tint: view.tint
        }
    }
    Component {
        id: clock
        ClockDisplay {
            objectName: "clockDisplay"
            app: view.app
            live: view.live
            tint: view.tint
            songId: view.songId
            position: view.position
            length: view.length
            asks: !view.preview
        }
    }
}
