import QtQuick
import QtTest

// Warp: the ship's start speed, the tunnel's redraw and the route label without a route.
Item {
    id: root
    width: 900
    height: 700

    readonly property var route: [
        { id: "a", title: "A", artist: "X", bpm: 100, duration: 200 },
        { id: "b", title: "B", artist: "X", bpm: 120, duration: 200 }
    ]

    ModeCase {
        name: "Warp"
        host: root

        // The first canvas under `item`.
        function canvasOf(item) {
            for (var i = 0; i < item.data.length; i++) {
                var kid = item.data[i]
                if (kid && kid.requestPaint !== undefined) {
                    return kid
                }
                var found = kid && kid.children !== undefined ? canvasOf(kid) : null
                if (found) {
                    return found
                }
            }
            return null
        }

        function test_starts_at_idle_speed() {
            var m = open("Warp")
            compare(m.page.speedNow, m.page.idleSpeed * m.page.ringsPerSec120)
        }

        function test_route_label_without_warning() {
            var m = open("Warp")
            failOnWarning(/TypeError/)
            m.page.stops = root.route
            m.page.stops = []
            m.page.stops = root.route
            wait(50)
        }

        function test_tunnel_redraws_when_route_ends() {
            var m = open("Warp")
            var tunnel = canvasOf(m.page)
            verify(tunnel, "no canvas")
            m.page.stops = root.route
            wait(200)
            var spy = createTemporaryObject(spyMaker, root, { target: tunnel, signalName: "painted" })
            m.page.stops = []
            wait(200)
            verify(spy.count > 0, "tunnel not redrawn after the route ended")
        }

        Component {
            id: spyMaker
            SignalSpy {}
        }
    }
}
