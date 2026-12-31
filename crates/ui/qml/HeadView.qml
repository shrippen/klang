import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang

// The listener from above, as the music gets the head: it turns, the two speakers stay.
// Plain values in, so anything can draw a head with it.
//
//            L        middle        R
//              ▢         ┊        ▢
//                  ▣     ┊   ╱           ▣ camera, where it stands from the middle
//                        ┊  ╱  sight
//                       (●)▲
Column {
    id: view

    /** Degrees the head is turned to the right. */
    property real yaw: 0
    /** The head is out of sight: it is drawn faint. */
    property bool lost: false
    /** {yaw} of the camera in degrees from the middle; null while not known. */
    property var camera: null
    /** Degrees from and to which the head was seen; equal while never. */
    property real seenFrom: 0
    property real seenTo: 0
    /** What a screen reader hears of the picture. */
    property string words: ""

    /** The speakers' place, degrees to either side (`spatial/room.rs`). */
    readonly property real speakers: 30

    spacing: KanteStyle.unit(8)

    Canvas {
        id: canvas
        objectName: "headCanvas"
        width: view.width
        height: Math.min(KanteStyle.unit(260), Math.round(view.width * 0.65))
        Accessible.role: Accessible.Graphic
        Accessible.name: view.words

        readonly property real middleX: width / 2
        readonly property real middleY: height * 0.78
        readonly property real far: Math.min(width * 0.46, height * 0.66)
        // Everything the picture is made of: any change paints it anew.
        readonly property var drawn: [width, height, view.yaw, view.lost, view.camera, view.seenFrom, view.seenTo,
                                      KanteStyle.textColor, KanteStyle.accentColor, KanteStyle.mutedTextColor,
                                      KanteStyle.selectionColor, KanteStyle.frameColor]
        onDrawnChanged: requestPaint()

        function at(degrees, reach) {
            var angle = degrees * Math.PI / 180
            return Qt.point(middleX + Math.sin(angle) * reach, middleY - Math.cos(angle) * reach)
        }

        function line(ctx, to, color, dashed) {
            ctx.strokeStyle = color
            ctx.setLineDash(dashed ? [3, 3] : [])
            ctx.beginPath()
            ctx.moveTo(middleX, middleY)
            ctx.lineTo(to.x, to.y)
            ctx.stroke()
        }

        onPaint: {
            var ctx = getContext("2d")
            ctx.reset()
            ctx.lineWidth = 2
            var head = far * 0.14

            if (view.seenFrom !== view.seenTo) {
                ctx.fillStyle = KanteStyle.selectionColor
                ctx.beginPath()
                ctx.moveTo(middleX, middleY)
                ctx.arc(middleX, middleY, far * 0.9, (view.seenFrom - 90) * Math.PI / 180,
                        (view.seenTo - 90) * Math.PI / 180)
                ctx.closePath()
                ctx.fill()
            }
            line(ctx, at(0, far), KanteStyle.frameColor, true)

            ctx.globalAlpha = view.lost ? 0.4 : 1
            line(ctx, at(view.yaw, far * 0.85), KanteStyle.accentColor, false)
            // The nose, then the head over its foot.
            var nose = at(view.yaw, head * 1.6)
            var left = at(view.yaw - 35, head * 0.9)
            var right = at(view.yaw + 35, head * 0.9)
            ctx.fillStyle = KanteStyle.textColor
            ctx.beginPath()
            ctx.moveTo(nose.x, nose.y)
            ctx.lineTo(left.x, left.y)
            ctx.lineTo(right.x, right.y)
            ctx.closePath()
            ctx.fill()
            ctx.beginPath()
            ctx.arc(middleX, middleY, head, 0, 2 * Math.PI)
            ctx.fill()
            ctx.globalAlpha = 1

            // The speakers: squares turned to the head.
            var size = far * 0.11
            var sides = [-view.speakers, view.speakers]
            ctx.fillStyle = KanteStyle.mutedTextColor
            for (var i = 0; i < sides.length; i++) {
                var spot = at(sides[i], far)
                ctx.save()
                ctx.translate(spot.x, spot.y)
                ctx.rotate(sides[i] * Math.PI / 180)
                ctx.fillRect(-size, -size / 2, 2 * size, size)
                ctx.restore()
            }

            if (view.camera) {
                // A body and a lens that looks back at the head.
                var eye = at(view.camera.yaw, far * 0.62)
                ctx.save()
                ctx.translate(eye.x, eye.y)
                ctx.rotate(view.camera.yaw * Math.PI / 180)
                ctx.strokeStyle = KanteStyle.textColor
                ctx.setLineDash([])
                ctx.strokeRect(-size * 0.8, -size * 0.5, size * 1.6, size)
                ctx.beginPath()
                ctx.arc(0, size * 0.85, size * 0.3, 0, 2 * Math.PI)
                ctx.stroke()
                ctx.restore()
            }
        }

        Repeater {
            model: [{ mark: "L", side: -1 }, { mark: "R", side: 1 }]
            delegate: QQC2.Label {
                required property var modelData
                readonly property point spot: canvas.at(modelData.side * view.speakers, canvas.far)
                x: spot.x + modelData.side * canvas.far * 0.17 - width / 2
                y: spot.y - height / 2
                textFormat: Text.PlainText
                text: modelData.mark
                color: KanteStyle.mutedTextColor
                Accessible.ignored: true
            }
        }
    }

    Flow {
        objectName: "headLegend"
        width: view.width
        spacing: KanteStyle.unit(12)
        Key { mark: "▲"; text: Lang.t("dein Kopf", "your head") }
        Key { mark: "╱"; ink: KanteStyle.accentColor; text: Lang.t("Blick", "where you look") }
        Key { mark: "▬"; ink: KanteStyle.mutedTextColor; text: Lang.t("Lautsprecher, stehen im Raum", "speakers, fixed in the room") }
        Key { mark: "┊"; ink: KanteStyle.mutedTextColor; text: Lang.t("Mitte", "middle") }
        Key { visible: view.camera !== null; mark: "▢"; text: Lang.t("Kamera", "camera") }
        Key { visible: view.seenFrom !== view.seenTo; mark: "◔"; ink: KanteStyle.mutedTextColor; text: Lang.t("bisher gesehen", "seen so far") }
    }

    component Key: Row {
        property string mark
        property color ink: KanteStyle.textColor
        property alias text: words.text
        spacing: KanteStyle.unit(4)
        QQC2.Label {
            textFormat: Text.PlainText
            text: parent.mark
            color: parent.ink
            font: KanteStyle.smallFont
            Accessible.ignored: true
        }
        QQC2.Label {
            id: words
            textFormat: Text.PlainText
            color: KanteStyle.mutedTextColor
            font: KanteStyle.smallFont
        }
    }
}
