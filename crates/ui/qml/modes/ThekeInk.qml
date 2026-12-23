import QtQuick
import QtQuick.Shapes

// One flat plane or line of the poster drawing: SVG path data, filled or stroked.
ShapePath {
    id: ink

    property string d: ""
    property real line: 0
    property color tone: "transparent"

    strokeWidth: line > 0 ? line : -1
    strokeColor: line > 0 ? tone : "transparent"
    fillColor: line > 0 ? "transparent" : tone
    capStyle: ShapePath.RoundCap
    joinStyle: ShapePath.RoundJoin
    PathSvg { path: ink.d }
}
