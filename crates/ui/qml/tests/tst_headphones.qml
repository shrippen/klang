import QtQuick
import QtTest
import Kante
import "../headtracking.js" as Tracking
import "../lang.js" as Lang

// The headphones' button and its panel: what is changed while listening.
Item {
    id: root
    width: 360
    height: 640

    TestCase {
        name: "Headphones"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../HeadphoneButton.qml"))

        function make(settings, head) {
            var app = createTemporaryObject(fakeMaker, root)
            app.settings = JSON.stringify(settings)
            var button = createTemporaryObject(maker, root, { app: app, status: { head: head } })
            verify(button, maker.errorString())
            waitForRendering(button)
            return { app: app, button: button }
        }
        function on(head) {
            return make({ dsp: { hearing: "headphones", crossfeed: "strong",
                                 "headphone-curve": curve("off") },
                          head: { follow: true }, "sound-of": { id: "d" } }, head)
        }
        // The headphones' curve: "none" chosen, or one that is "off" or "on".
        function curve(of) {
            var bands = of === "none" ? [] : [{ kind: "peak", hz: 1000, "gain-db": 2, q: 1 }]
            return { name: of === "none" ? "" : "Example Studio 400", "preamp-db": 0, enabled: of === "on", bands: bands }
        }
        function opened(t) {
            mouseClick(t.button)
            tryVerify(function () { return t.button.open })
        }
        function part(t, name) { return findChild(t.button, name) }
        function sent(t, kind) {
            return t.app.calls.filter(function (c) { return c.kind === kind }).map(function (c) { return c.args })
        }

        function test_the_button_shows_what_the_camera_does_data() {
            return [{ tag: "off", follow: false, head: { state: "off" }, marked: false, sign: "" },
                    { tag: "films", follow: true, head: { state: "seen", yaw: 3 }, marked: true, sign: "camera-web" },
                    { tag: "tested", follow: false, head: { state: "opens" }, marked: false, sign: "camera-web" },
                    { tag: "lost", follow: true, head: { state: "lost" }, marked: true, sign: "dialog-warning" },
                    { tag: "failed", follow: true, head: { state: "failed", trouble: "no-camera" }, marked: true, sign: "dialog-warning" }]
        }
        function test_the_button_shows_what_the_camera_does(data) {
            var t = make({ dsp: { hearing: "headphones" }, head: { follow: data.follow } }, data.head)
            verify(t.button.visible)
            compare(t.button.checked, data.marked)
            compare(part(t, "headSign").visible, data.sign !== "")
            if (data.sign !== "") {
                compare(part(t, "headSign").source, data.sign)
                // A screen reader hears it too.
                verify(t.button.Accessible.description.indexOf(Tracking.said(data.head)) >= 0,
                       t.button.Accessible.description)
            }
        }

        function test_the_panel_changes_what_is_heard() {
            var t = on({ state: "seen", yaw: 12 })
            opened(t)
            verify(part(t, "panelHead").text.indexOf("12°") >= 0)
            verify(part(t, "panelRoom").visible)
            verify(part(t, "panelProfile").text.indexOf("Example Studio 400") >= 0)
            mouseClick(part(t, "panelCentre"))
            compare(sent(t, "headWish").pop(), ["front"])
            mouseClick(part(t, "panelFollow"))
            compare(sent(t, "setSetting").pop(), ["head.follow", "false"])
            mouseClick(part(t, "panelCrossfeed"))
            compare(sent(t, "setSetting").pop(), ["dsp.crossfeed", "\"off\""])
            mouseClick(part(t, "panelCurve"))
            compare(sent(t, "setSound").pop(), ["d", "{\"dsp.headphone-curve.enabled\":true}"])
            part(t, "panelHearing").activated(0)
            compare(sent(t, "setSetting").pop(), ["dsp.hearing", "\"speakers\""])
        }

        function test_front_is_here_waits_while_the_middle_is_set() {
            var t = on({ state: "seen", yaw: 0, calibration: { step: "hold", left: 0 } })
            opened(t)
            compare(part(t, "panelCentre").enabled, false)
        }

        function test_front_is_here_given_up_is_told() {
            var t = on({ state: "lost", calibration: { step: "unseen" } })
            opened(t)
            var said = part(t, "panelMiddle")
            verify(said && said.visible, "not told")
            verify(said.text.indexOf(Lang.t("keinen Kopf", "no head")) >= 0, said.text)
        }

        // The level chosen in the settings comes back.
        function test_crossfeed_comes_back_as_it_was() {
            var t = on({ state: "off" })
            opened(t)
            var settings = JSON.parse(t.app.settings)
            settings.dsp.crossfeed = "off"
            t.app.settings = JSON.stringify(settings)
            mouseClick(part(t, "panelCrossfeed"))
            compare(sent(t, "setSetting").pop(), ["dsp.crossfeed", "\"strong\""])
        }

        // Every mix of what is kept and what the camera says, to speakers and back.
        function test_speakers_switch_off_all_that_only_headphones_have_data() {
            var rows = []
            var cameras = [{ state: "off" }, { state: "seen", yaw: 12 }, { state: "lost" },
                           { state: "failed", trouble: "no-camera" }]
            ;[false, true].forEach(function (follow) {
                ;["off", "strong"].forEach(function (crossfeed) {
                    ;["none", "off", "on"].forEach(function (kept) {
                        cameras.forEach(function (head) {
                            rows.push({ tag: [follow ? "follows" : "still", crossfeed, "curve " + kept, head.state].join(", "),
                                        follow: follow, crossfeed: crossfeed, kept: kept, head: head })
                        })
                    })
                })
            })
            return rows
        }
        function test_speakers_switch_off_all_that_only_headphones_have(data) {
            var settings = { dsp: { hearing: "headphones", crossfeed: data.crossfeed, "headphone-curve": curve(data.kept) },
                             head: { follow: data.follow }, "sound-of": { id: "d" } }
            var t = make(settings, data.head)
            opened(t)
            function hearing(of) {
                settings.dsp.hearing = of
                t.app.settings = JSON.stringify(settings)
            }
            function check(name, enabled, checked) {
                compare(part(t, name).enabled, enabled, name + " enabled")
                compare(part(t, name).checked, checked, name)
            }
            function headphones() {
                check("panelFollow", true, data.follow)
                check("panelCrossfeed", true, data.crossfeed !== "off")
                check("panelCurve", data.kept !== "none", data.kept === "on")
                compare(part(t, "panelCentre").visible, Tracking.films(data.head))
                compare(t.button.checked, data.follow)
                compare(part(t, "headSign").visible, data.head.state !== "off")
                compare(part(t, "panelProfile").visible, true)
                compare(part(t, "panelProfile").text.indexOf("Example Studio 400") >= 0, data.kept !== "none")
            }
            headphones()
            // A hand on a switch ends no binding.
            ;["panelFollow", "panelCrossfeed"].forEach(function (name) {
                mouseClick(part(t, name))
                mouseClick(part(t, name))
            })
            hearing("speakers")
            ;["panelFollow", "panelCrossfeed", "panelCurve"].forEach(function (name) {
                check(name, false, false)
            })
            var front = part(t, "panelCentre")
            verify(front.visible && !front.enabled, "front is here")
            verify(!part(t, "panelHead").visible && !part(t, "panelMiddle").visible && !part(t, "panelRoom").visible)
            compare(t.button.checked, false)
            compare(part(t, "headSign").visible, false)
            compare(t.button.Accessible.description, "")
            hearing("headphones")
            headphones()
            compare(sent(t, "setSetting").filter(function (a) { return a[0] === "dsp.hearing" }).length, 0)
        }

        function test_on_speakers_one_can_still_come_back() {
            var t = make({ dsp: { hearing: "speakers" }, head: { follow: false } }, { state: "off" })
            opened(t)
            compare(part(t, "panelFollow").enabled, false)
            compare(part(t, "panelCrossfeed").enabled, false)
            compare(part(t, "panelCentre").enabled, false)
            part(t, "panelHearing").activated(1)
            compare(sent(t, "setSetting").pop(), ["dsp.hearing", "\"headphones\""])
        }

        function test_the_keys_open_it_and_reach_the_settings() {
            var t = on({ state: "off" })
            var asked = createTemporaryObject(spyMaker, root, { target: t.button, signalName: "setUp" })
            t.button.forceActiveFocus()
            keyClick(Qt.Key_Space)
            tryVerify(function () { return t.button.open })
            var setUp = part(t, "panelSetUp")
            for (var i = 0; i < 20 && !setUp.activeFocus; i++) {
                keyClick(Qt.Key_Tab)
            }
            verify(setUp.activeFocus, "Tab reaches the way to the settings")
            keyClick(Qt.Key_Space)
            compare(asked.count, 1)
            tryVerify(function () { return !t.button.open })
        }

        property Component spyMaker: Component { SignalSpy {} }

        function test_the_panel_fits_at_360() {
            var t = on({ state: "seen", yaw: 0 })
            opened(t)
            ;["panelHearing", "panelSetUp", "panelFollow"].forEach(function (name) {
                var item = part(t, name)
                var at = item.mapToItem(null, 0, 0)
                verify(at.x >= 0 && at.x + item.width <= root.width, name + ": " + at.x + " + " + item.width)
            })
        }
    }
}
