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
    /** The song's `cover`, for Milkdrop. */
    property var art: null
    /** `status.onAir`, for Milkdrop. */
    property var air: null
    property real position: 0
    property real length: 0
    property bool playable: false
    /** The cover's colour, for the visualizers. */
    property color tint: "transparent"
    /** Another waveform on the page loads the same song: this one only shows it. */
    property bool asks: true
    /** A small one to choose from: it stands still until `live`, and asks for no grid. */
    property bool preview: false
    /** MilkdropState, and whose window this is (MilkdropDisplay.Role). */
    property var milk: null
    property int role: MilkdropDisplay.Role.Big
    /** False where the display is scrolled out of its list. */
    property bool inSight: true
    /** The list it stands in and that list's `Wheel`, for a display the wheel steps. */
    property Flickable within: null
    property var pager: null

    sourceComponent: ({
        wave: wave,
        running: running,
        spectrum: spectrum,
        spectrogram: spectrogram,
        loudness: loudness,
        vu: vu,
        oscilloscope: oscilloscope,
        stereo: stereo,
        night: night,
        mountains: mountains,
        prism: prism,
        clock: clock,
        milkdrop: milkdrop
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
        id: running
        RunningDisplay {
            posed: view.preview
            inSight: view.inSight
            objectName: "runningDisplay"
            within: view.within
            pager: view.pager
            app: view.app
            live: view.live
        }
    }
    Component {
        id: spectrum
        SpectrumDisplay {
            posed: view.preview
            inSight: view.inSight
            objectName: "spectrumDisplay"
            app: view.app
            live: view.live
        }
    }
    Component {
        id: spectrogram
        SpectrogramDisplay {
            posed: view.preview
            inSight: view.inSight
            objectName: "spectrogramDisplay"
            app: view.app
            live: view.live
        }
    }
    Component {
        id: loudness
        LoudnessDisplay {
            posed: view.preview
            inSight: view.inSight
            objectName: "loudnessDisplay"
            app: view.app
            live: view.live
        }
    }
    Component {
        id: vu
        VuDisplay {
            posed: view.preview
            inSight: view.inSight
            objectName: "vuDisplay"
            app: view.app
            live: view.live
        }
    }
    Component {
        id: oscilloscope
        ScopeDisplay {
            posed: view.preview
            inSight: view.inSight
            objectName: "oscilloscopeDisplay"
            app: view.app
            live: view.live
        }
    }
    Component {
        id: stereo
        StereoDisplay {
            posed: view.preview
            inSight: view.inSight
            objectName: "stereoDisplay"
            app: view.app
            live: view.live
        }
    }
    Component {
        id: night
        NightDisplay {
            posed: view.preview
            inSight: view.inSight
            objectName: "nightDisplay"
            app: view.app
            live: view.live
            tint: view.tint
        }
    }
    Component {
        id: mountains
        MountainDisplay {
            posed: view.preview
            inSight: view.inSight
            objectName: "mountainsDisplay"
            app: view.app
            live: view.live
            tint: view.tint
        }
    }
    Component {
        id: prism
        PrismDisplay {
            posed: view.preview
            inSight: view.inSight
            objectName: "prismDisplay"
            app: view.app
            live: view.live
            tint: view.tint
        }
    }
    Component {
        id: clock
        ClockDisplay {
            posed: view.preview
            inSight: view.inSight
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
    Component {
        id: milkdrop
        MilkdropDisplay {
            objectName: "milkdropDisplay"
            app: view.app
            milk: view.milk
            role: view.preview ? MilkdropDisplay.Role.Preview : view.role
            inSight: view.inSight
            live: view.live
            songId: view.songId
            position: view.position
            art: view.art
            air: view.air
        }
    }
}
