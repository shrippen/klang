import QtQuick
import Kante

// A still drawing of a sound, out of outlines: what it is like, not what it measures.
//
//   room: walls close     hall: arcs going out     old record: grooves     dream: rings adrift
Item {
    id: picture

    /** A variant's id, see magic.js. */
    property string variant: "room"
    property color ink: KanteStyle.textColor

    // Each outline as [x, y, width, height, roundness 0..1], in shares of the picture's height,
    // x from the middle.
    readonly property var drawings: ({
        "room": [[0, 0.5, 0.9, 0.8, 0.1], [0, 0.5, 0.6, 0.52, 0.1], [0, 0.5, 0.3, 0.24, 0.1],
                 [0, 0.5, 0.06, 0.06, 1]],
        "hall": [[0, 0.5, 0.06, 0.06, 1], [0, 0.5, 0.26, 0.26, 1], [0, 0.5, 0.5, 0.5, 1],
                 [0, 0.5, 0.74, 0.74, 1], [0, 0.5, 0.98, 0.98, 1]],
        "old-record": [[0, 0.5, 0.96, 0.96, 1], [0, 0.5, 0.82, 0.82, 1], [0, 0.5, 0.7, 0.7, 1],
                       [0, 0.5, 0.34, 0.34, 1], [0, 0.5, 0.06, 0.06, 1]],
        "dream": [[-0.42, 0.56, 0.5, 0.5, 1], [-0.1, 0.42, 0.68, 0.68, 1],
                  [0.32, 0.54, 0.82, 0.82, 1], [0.66, 0.4, 0.4, 0.4, 1]]
    })

    Accessible.ignored: true

    Repeater {
        model: picture.drawings[picture.variant] || []
        Rectangle {
            required property var modelData
            required property int index

            width: Math.round(modelData[2] * picture.height)
            height: Math.round(modelData[3] * picture.height)
            x: Math.round(picture.width / 2 + modelData[0] * picture.height - width / 2)
            y: Math.round(modelData[1] * picture.height - height / 2)
            radius: modelData[4] * Math.min(width, height) / 2
            color: "transparent"
            border.color: picture.ink
            border.width: KanteStyle.borderWidth
        }
    }
}
