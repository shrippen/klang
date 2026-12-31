import QtQuick
import QtTest
import "../headtracking.js" as Tracking
import "../lang.js" as Lang

// The music stays in the room while the head turns: the settings row, what it says of the
// camera, and the mark beside the song that shows as long as the camera is on.
Item {
    id: root
    width: 900
    height: 2400

    QtObject {
        id: fakeWindow
        property int uiStyle: 1
        function closeSettings() {}
        function quit() {}
    }

    TestCase {
        name: "HeadTracking"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../SettingsPage.qml"))
        property Component keysMaker: Qt.createComponent(Qt.resolvedUrl("../HeadKeys.qml"))

        function make(hearing, asked, head) {
            var app = createTemporaryObject(fakeMaker, root)
            app.settings = JSON.stringify({ dsp: { hearing: hearing }, head: asked })
            app.status = JSON.stringify({ binaural: true, head: head })
            var page = createTemporaryObject(pageMaker, root,
                { app: app, window: fakeWindow, width: root.width, height: root.height })
            verify(page, pageMaker.errorString())
            waitForRendering(page)
            return { app: app, page: page }
        }
        function part(t, name) { return findChild(t.page, name) }
        function lastSet(app) {
            var sets = app.calls.filter(function (c) { return c.kind === "setSetting" })
            var last = sets[sets.length - 1]
            return { key: last.args[0], value: JSON.parse(last.args[1]) }
        }

        function test_only_headphones_can_switch_it_on() {
            var t = make("speakers", { follow: false, camera: null }, { state: "off", cameras: [] })
            compare(part(t, "headFollow").enabled, false)
            t = make("headphones", { follow: false, camera: null }, { state: "off", cameras: [] })
            var toggle = part(t, "headFollow")
            verify(toggle.enabled)
            compare(part(t, "headCentre").visible, false)
            compare(part(t, "headCamera").visible, false)
            mouseClick(toggle)
            compare(lastSet(t.app), { key: "head.follow", value: true })
        }

        // Left on when one goes back to speakers, it can still be switched off.
        function test_on_speakers_it_can_be_switched_off() {
            var t = make("speakers", { follow: true, camera: null }, { state: "unheard", cameras: [] })
            mouseClick(part(t, "headFollow"))
            compare(lastSet(t.app), { key: "head.follow", value: false })
        }

        function test_the_row_says_what_the_camera_does_data() {
            return [
                { tag: "rests", head: { state: "rests" }, says: Lang.t("aus, bis Musik läuft", "off until music plays"), on: false },
                { tag: "right", head: { state: "seen", yaw: 12 }, says: Lang.t("12° nach rechts", "12° to the right"), on: true },
                { tag: "left", head: { state: "seen", yaw: -7 }, says: Lang.t("7° nach links", "7° to the left"), on: true },
                { tag: "ahead", head: { state: "seen", yaw: 0 }, says: Lang.t("geradeaus", "straight ahead"), on: true },
                { tag: "lost", head: { state: "lost" }, says: Lang.t("keinen Kopf", "no head"), on: true },
                { tag: "none", head: { state: "failed", trouble: "no-camera" }, says: Lang.t("Keine Kamera", "No camera"), on: false },
                { tag: "busy", head: { state: "failed", trouble: "busy" }, says: Lang.t("anderes Programm", "Another program"), on: false },
                { tag: "broken", head: { state: "failed", trouble: "failed", detail: "xyz" }, says: "xyz", on: false },
                { tag: "rate", head: { state: "unheard" }, says: "48 kHz", on: false }
            ]
        }
        function test_the_row_says_what_the_camera_does(data) {
            var t = make("headphones", { follow: true, camera: null }, data.head)
            var hint = part(t, "headRow").hint
            verify(hint.indexOf(data.says) >= 0, hint)
            compare(part(t, "headCentre").visible, data.on)
        }

        function test_the_front_is_set_from_the_row() {
            var t = make("headphones", { follow: true, camera: null }, { state: "seen", yaw: 20, cameras: ["A"] })
            mouseClick(part(t, "headCentre"))
            compare(t.app.count("centreHead"), 1)
        }

        function test_a_camera_is_chosen_where_there_are_several() {
            var t = make("headphones", { follow: true, camera: "B" }, { state: "seen", yaw: 0, cameras: ["A", "B"] })
            var choice = part(t, "headCamera")
            verify(choice.visible)
            compare(choice.currentText, "B")
            choice.activated(1)
            compare(lastSet(t.app), { key: "head.camera", value: "A" })
            choice.activated(0)
            compare(lastSet(t.app), { key: "head.camera", value: null })

            t = make("headphones", { follow: true, camera: null }, { state: "seen", yaw: 0, cameras: ["A"] })
            compare(part(t, "headCamera").visible, false)
        }

        function test_a_chosen_camera_that_is_gone_is_named() {
            var t = make("headphones", { follow: true, camera: "B" }, { state: "failed", trouble: "gone", cameras: ["A"] })
            compare(part(t, "headCamera").currentText, "B")
            verify(part(t, "headRow").hint.indexOf(Lang.t("nicht angeschlossen", "not connected")) >= 0)
        }

        function test_the_mark_shows_as_long_as_the_camera_is_on() {
            var app = createTemporaryObject(fakeMaker, root)
            var keys = createTemporaryObject(keysMaker, root, { app: app, on: true, status: { head: { state: "rests" } } })
            verify(keys, keysMaker.errorString())
            var mark = findChild(keys, "headMark")
            compare(mark.visible, false)
            ;["opens", "seen", "lost"].forEach(function (state) {
                keys.status = { head: { state: state, yaw: 3 } }
                verify(mark.visible, state)
                // A screen reader hears it too.
                compare(mark.Accessible.description, Tracking.said(keys.head))
            })
            waitForRendering(keys)
            mouseClick(mark)
            compare(app.count("centreHead"), 1)
            keys.status = { head: { state: "failed", trouble: "busy" } }
            compare(mark.visible, false)
        }

        // An older service names no head.
        function test_a_status_without_a_head_is_off() {
            compare(Tracking.of({}).state, "off")
            compare(Tracking.films(Tracking.of(null)), false)
        }
    }
}
