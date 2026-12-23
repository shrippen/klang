import QtQuick

// One display by its name, as wide as it is given.
Loader {
    id: view

    /** The KlangApp object. */
    property var app
    /** One of displays.js NAMES. */
    property string name: "wave"
    property bool live: false
    // What the waveform shows (see Waveform.qml).
    property string songId: ""
    property real position: 0
    property real length: 0
    property bool playable: false
    property bool asks: true

    sourceComponent: ({
        wave: wave,
        spectrum: spectrum,
        spectrogram: spectrogram,
        loudness: loudness,
        vu: vu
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
}
