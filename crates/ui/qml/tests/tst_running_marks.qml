import QtQuick
import QtTest
import Kante

// The seconds under the running waveform stand apart, also where it is small, as in the
// visualizer's choice.
Item {
    id: root
    width: 900
    height: 300

    TestCase {
        name: "RunningMarks"
        when: windowShown

        property Component maker: Qt.createComponent(Qt.resolvedUrl("../RunningDisplay.qml"))

        // The time marks, left to right.
        function marks(item) {
            var out = []
            for (var i = 0; i < item.children.length; i++) {
                var child = item.children[i]
                if (/\d s$/.test(child.text || "")) {
                    out.push(child)
                }
            }
            return out.sort(function (a, b) { return a.x - b.x })
        }

        function test_marks_stand_apart_data() {
            return [{ tag: "preview", units: 160 }, { tag: "card", units: 300 }, { tag: "wide", units: 800 }]
        }

        function test_marks_stand_apart(data) {
            var shown = createTemporaryObject(maker, root, { posed: true, width: KanteStyle.unit(data.units), height: KanteStyle.unit(128) })
            verify(shown, maker.errorString())
            var all = marks(shown)
            verify(all.length >= 3, all.length + " marks")
            for (var i = 1; i < all.length; i++) {
                verify(all[i - 1].x + all[i - 1].width < all[i].x, all[i - 1].text + " touches " + all[i].text)
            }
        }
    }
}
