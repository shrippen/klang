import QtQuick
import QtQuick.Shapes
import Kante
import "running.js" as Running

// One song on the running waveform: its bands mirrored about the middle, its bar lines. The
// drawing is made in pieces of a few seconds and only moved from frame to frame; a piece is
// built anew as another one's turn comes, or as the lane's shape changes.
//
// The bar lines run the whole height of the drawing, above and below the waves.
//
//   ┊    │▁▃█▅▂▁   │▂▅█▇▃▁   │    stacked from the middle out: low, mid around it,
//   ┊    │▔▜▇▆▅▄▔▔▔│▔▔▔▔▔▔▔▔▔│    high outside
//   bar line
Item {
    id: lane

    /** {points, begins, ends}: the song on the axis (running.js), or null. */
    property var shape: null
    /** {rate, low, mid, high}, or null while there is none. */
    property var wave: null
    /** Its bar lines, seconds into the song. */
    property var bars: []
    /** Where the head is on the axis, seconds to pixels, and where it stands. */
    property real now: 0
    property real pixels: 10
    property real head: 0
    /** Where the name stands: over the drawing, or under it. */
    enum Edge { Above, Below }
    /** Which song this is, "" for none, in `nameRoom` pixels at `nameEdge`. */
    property string name: ""
    property real nameRoom: 0
    property int nameEdge: RunningLane.Edge.Above

    // Of half the height in thousandths: the loudest wave, the rest is for the bar lines.
    readonly property real reach: 720
    readonly property real barOpacity: 0.65

    readonly property bool drawable: shape !== null && wave !== null
    // The seconds of the song in view, and the pieces they lie in.
    readonly property real from: shape ? Math.max(shape.begins, Running.secondOf(shape, now - head / pixels)) : 0
    readonly property real to: shape ? Math.min(shape.ends, Running.secondOf(shape, now + (width - head) / pixels)) : 0
    readonly property real lasting: wave ? wave.low.length / wave.rate : 0
    readonly property int first: Math.floor(from / Running.TILE_S)
    readonly property int last: Math.floor(Math.min(to, lasting) / Running.TILE_S)

    // The sum of the three levels that fills the lane: they rarely peak at once.
    readonly property real stack: 1.8

    // As many pieces as the widest span needs, each taken up again by the next one.
    readonly property int slots: Math.ceil(Running.MOST_S / Running.TILE_S) + 3

    readonly property var shownBars: {
        var low = first * Running.TILE_S
        var high = (last + 1) * Running.TILE_S
        return shape === null ? [] : bars.filter(function (s) {
            return s >= Math.max(low, shape.begins) && s <= Math.min(high, shape.ends)
        })
    }

    DisplayMark {
        objectName: "laneName"
        visible: lane.name !== ""
        text: lane.name
        color: KanteStyle.textColor
        y: lane.nameEdge === RunningLane.Edge.Above ? 0 : lane.height - height
        width: parent.width
        // Right of the head, which stands at a third.
        horizontalAlignment: Text.AlignRight
        elide: Text.ElideRight
    }

    Item {
        id: drawing
        objectName: "drawing"
        y: lane.nameEdge === RunningLane.Edge.Above ? lane.nameRoom : 0
        width: parent.width
        height: parent.height - lane.nameRoom
        clip: true

        // Seconds 0 of the axis: all of the drawing hangs on it.
        Item {
            id: strip
            objectName: "strip"
            x: lane.head - lane.now * lane.pixels
            height: parent.height

            Repeater {
                model: lane.drawable ? lane.slots : 0
                Item {
                    id: tile
                    required property int index
                    readonly property int number: lane.first + ((index - lane.first) % lane.slots + lane.slots) % lane.slots
                    readonly property real begins: number * Running.TILE_S
                    // Where it stands on the axis.
                    readonly property real axis: lane.shape ? Running.axisOf(lane.shape, begins) : 0

                    visible: number <= lane.last
                    x: axis * lane.pixels
                    height: strip.height

                    // The geometry is built in hundredths of a second and thousandths of half the
                    // height, and scaled: moving and zooming build nothing anew.
                    Shape {
                        y: tile.height / 2
                        transform: Scale { xScale: lane.pixels / 100; yScale: tile.height / 2 / 1000 }
                        ShapePath {
                            strokeWidth: -1
                            fillColor: KanteStyle.textColor
                            PathPolyline { path: tile.outline(["low", "mid", "high"]) }
                        }
                        ShapePath {
                            strokeWidth: -1
                            fillColor: KanteStyle.infoColor
                            PathPolyline { path: tile.outline(["low", "mid"]) }
                        }
                        ShapePath {
                            strokeWidth: -1
                            fillColor: KanteStyle.accentColor
                            PathPolyline { path: tile.outline(["low"]) }
                        }
                    }

                    // The outline of the sum of these bands: each colour shows as far as its band
                    // reaches beyond the one inside it.
                    function outline(bands) {
                        var wave = lane.wave
                        var shape = lane.shape
                        if (!visible || !wave || !shape) {
                            return []
                        }
                        var values = bands.map(function (band) { return wave[band] })
                        var step = Running.TILE_S * wave.rate
                        var first = Math.max(number * step, Math.ceil(shape.begins * wave.rate))
                        var last = Math.min((number + 1) * step, wave.low.length - 1,
                            Math.floor(Math.min(shape.ends, lane.lasting) * wave.rate))
                        var top = []
                        var bottom = []
                        for (var i = first; i <= last; i++) {
                            var x = (Running.axisOf(shape, i / wave.rate) - axis) * 100
                            var sum = 0
                            for (var b = 0; b < values.length; b++) {
                                sum += values[b][i]
                            }
                            // Silence still shows as a line.
                            var y = Math.max(10, Math.min(1, sum / lane.stack) * lane.reach)
                            top.push(Qt.point(x, -y))
                            bottom.push(Qt.point(x, y))
                        }
                        bottom.reverse()
                        return top.length > 1 ? top.concat(bottom, [top[0]]) : []
                    }
                }
            }

            Repeater {
                model: lane.shownBars
                Rectangle {
                    required property real modelData
                    objectName: "barLine"
                    x: Running.axisOf(lane.shape, modelData) * lane.pixels
                    width: KanteStyle.borderWidth
                    height: strip.height
                    color: KanteStyle.textColor
                    opacity: lane.barOpacity
                }
            }
        }
    }
}
