import QtQuick
import QtTest
import Kante
import "../headtracking.js" as Tracking
import "../lang.js" as Lang

// The settings' card "Headphones": what only headphones have, and headtracking with its
// test and its middle. The camera never stays on behind a page that is gone.
Item {
    id: root
    width: 900
    height: 3200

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

        readonly property var curved: ({ hearing: "headphones", "headphone-curve": {
            name: "Example Studio 400", "preamp-db": 0, enabled: true, bands: [{ kind: "peak", hz: 1000, "gain-db": 2, q: 1 }] } })

        function make(hearing, asked, head, width, more) {
            var app = createTemporaryObject(fakeMaker, root)
            app.settings = JSON.stringify(Object.assign({ dsp: { hearing: hearing }, head: asked }, more || {}))
            app.status = JSON.stringify({ binaural: true, head: head })
            var page = createTemporaryObject(pageMaker, root,
                { app: app, window: fakeWindow, width: width || root.width, height: root.height })
            verify(page, pageMaker.errorString())
            waitForRendering(page)
            return { app: app, page: page }
        }
        function part(t, name) { return findChild(t.page, name) }
        function sent(t, kind) {
            return t.app.calls.filter(function (c) { return c.kind === kind }).map(function (c) { return c.args })
        }
        // The wishes that switch the camera, without those for the fast values.
        function wishes(t) {
            return sent(t, "headWish").map(function (a) { return a[0] })
                .filter(function (w) { return w !== "watch" && w !== "unwatch" })
        }
        function heard(t, wish) {
            return sent(t, "headWish").filter(function (a) { return a[0] === wish }).length
        }
        function lastSet(t) {
            var last = sent(t, "setSetting").pop()
            return { key: last[0], value: JSON.parse(last[1]) }
        }
        function click(t, name) {
            var button = part(t, name)
            verify(button && button.visible, name)
            mouseClick(button)
        }

        function test_one_card_holds_what_only_headphones_have() {
            var t = make("headphones", { follow: false }, { state: "off", cameras: [] }, 900,
                         { dsp: curved })
            var card = part(t, "headphoneCard")
            verify(card, "the card")
            compare(card.title, Lang.t("Kopfhörer", "Headphones"))
            ;["hearing", "crossfeed", "headFollow", "headTest"].forEach(function (name) {
                verify(findChild(card, name), name)
            })
            verify(findChild(card, "curveRow").hint.indexOf("Example Studio 400") >= 0)
        }

        function test_on_speakers_the_rows_say_why_and_offer_headphones() {
            var t = make("speakers", { follow: false }, { state: "off", cameras: [] })
            compare(part(t, "crossfeed").enabled, false)
            compare(part(t, "curveSearch").enabled, false)
            compare(part(t, "curveOn").enabled, false)
            compare(part(t, "headFollow").enabled, false)
            var why = Lang.t("Kopfhörer", "Headphones")
            verify(part(t, "crossfeedRow").hint.indexOf(why) >= 0)
            verify(part(t, "headRow").hint.indexOf(why) >= 0)
            click(t, "headPhones")
            compare(lastSet(t), { key: "dsp.hearing", value: "headphones" })
        }

        function test_speakers_switch_off_all_the_card_has_for_headphones_data() {
            var rows = []
            ;[false, true].forEach(function (follow) {
                ;["off", "strong"].forEach(function (crossfeed) {
                    ;["none", "off", "on"].forEach(function (kept) {
                        ;["off", "seen", "failed"].forEach(function (state) {
                            rows.push({ tag: [follow, crossfeed, kept, state].join(", "),
                                        follow: follow, crossfeed: crossfeed, kept: kept, state: state })
                        })
                    })
                })
            })
            return rows
        }
        function test_speakers_switch_off_all_the_card_has_for_headphones(data) {
            var bands = data.kept === "none" ? [] : curved["headphone-curve"].bands
            var dsp = { hearing: "headphones", crossfeed: data.crossfeed,
                        "headphone-curve": { name: "", "preamp-db": 0, enabled: data.kept === "on", bands: bands } }
            var head = { follow: data.follow }
            var t = make("headphones", head, { state: data.state, yaw: 0, cameras: [] }, 900, { dsp: dsp })
            function hearing(of) {
                dsp.hearing = of
                t.app.settings = JSON.stringify({ dsp: dsp, head: head })
            }
            function check(name, enabled, checked) {
                compare(part(t, name).enabled, enabled, name + " enabled")
                compare(part(t, name).checked, checked, name)
            }
            var chosen = ["off", "strong"].indexOf(data.crossfeed) * 3
            function headphones() {
                check("headFollow", true, data.follow)
                check("curveOn", data.kept !== "none", data.kept === "on")
                compare(part(t, "crossfeed").currentIndex, chosen)
                ;["crossfeed", "curveFile", "curveSearch", "headTest", "headCalibrate"].forEach(function (name) {
                    verify(part(t, name).enabled, name)
                })
            }
            headphones()
            hearing("speakers")
            check("headFollow", false, false)
            check("curveOn", false, false)
            compare(part(t, "crossfeed").currentIndex, 0)
            ;["crossfeed", "curveFile", "curveSearch", "headTest", "headCalibrate", "headCentre"].forEach(function (name) {
                verify(!part(t, name).enabled, name)
            })
            verify(part(t, "headCentre").visible)
            hearing("headphones")
            headphones()
        }

        function test_on_speakers_the_camera_s_choice_and_middle_are_inactive() {
            var head = { state: "off", cameras: ["A", "B"], middle: { yaw: 5, pitch: 0 } }
            var t = make("headphones", { follow: false }, head)
            verify(part(t, "headCamera").enabled && part(t, "headReset").enabled)
            t.app.settings = JSON.stringify({ dsp: { hearing: "speakers" }, head: {} })
            compare(part(t, "headCamera").enabled, false)
            compare(part(t, "headReset").enabled, false)
        }

        function test_speakers_end_a_test_of_the_camera() {
            var t = make("headphones", { follow: false }, { state: "off", cameras: [] })
            click(t, "headTest")
            t.app.settings = JSON.stringify({ dsp: { hearing: "speakers" }, head: {} })
            compare(wishes(t), ["test", "done"])
        }

        function test_the_switch_asks_for_following() {
            var t = make("headphones", { follow: false }, { state: "off", cameras: [] })
            click(t, "headFollow")
            compare(lastSet(t), { key: "head.follow", value: true })
            compare(part(t, "headPhones").visible, false)
        }

        function test_the_section_says_what_the_camera_does_data() {
            return [
                { tag: "rests", head: { state: "rests" }, says: Lang.t("aus, bis Musik läuft", "off until music plays") },
                { tag: "right", head: { state: "seen", yaw: 12 }, says: Lang.t("12° nach rechts", "12° to the right") },
                { tag: "left", head: { state: "seen", yaw: -7 }, says: Lang.t("7° nach links", "7° to the left") },
                { tag: "ahead", head: { state: "seen", yaw: 0 }, says: Lang.t("geradeaus", "straight ahead") },
                { tag: "lost", head: { state: "lost" }, says: Lang.t("keinen Kopf", "no head") },
                { tag: "none", head: { state: "failed", trouble: "no-camera" }, says: Lang.t("Keine Kamera", "No camera") },
                { tag: "broken", head: { state: "failed", trouble: "failed", detail: "xyz" }, says: "xyz" },
                { tag: "rate", head: { state: "unheard" }, says: "48 kHz" }
            ]
        }
        function test_the_section_says_what_the_camera_does(data) {
            var t = make("headphones", { follow: true }, data.head)
            var said = part(t, "headState").text
            verify(said.indexOf(data.says) >= 0, said)
            compare(part(t, "headView").visible, Tracking.films(data.head))
        }

        function test_a_head_lost_is_said_to_have_been_seen_last_there() {
            var t = make("headphones", { follow: true }, { state: "seen", yaw: 30 })
            t.app.status = JSON.stringify({ head: { state: "lost" } })
            var said = part(t, "headState").text
            verify(said.indexOf(Lang.t("Zuletzt: 30° nach rechts", "Last: 30° to the right")) >= 0, said)
        }

        function test_a_test_is_started_and_ended() {
            var t = make("headphones", { follow: false }, { state: "off", cameras: [] })
            click(t, "headTest")
            compare(wishes(t), ["test"])
            t.app.status = JSON.stringify({ head: { state: "seen", yaw: 30, test: true, heard: true } })
            t.app.headYaw = 30
            waitForRendering(t.page)
            var view = part(t, "headView")
            verify(view.visible)
            compare(view.yaw, 30)
            compare(view.lost, false)
            compare(heard(t, "watch"), 1)
            // No music: it cannot be heard.
            verify(part(t, "headHear").visible)
            t.app.status = JSON.stringify({ song: { id: "a" }, head: { state: "seen", yaw: 30, test: true, heard: true } })
            compare(part(t, "headHear").visible, false)

            click(t, "headTest")
            compare(wishes(t), ["test", "done"])
            t.app.status = JSON.stringify({ head: { state: "off", test: false } })
            compare(heard(t, "unwatch"), 1)
        }

        function test_leaving_the_page_ends_the_test_data() {
            return [{ tag: "hidden", how: function (page) { page.visible = false } },
                    { tag: "gone", how: function (page) { page.destroy() } }]
        }
        function test_leaving_the_page_ends_the_test(data) {
            var t = make("headphones", { follow: false }, { state: "off", cameras: [] })
            click(t, "headCalibrate")
            data.how(t.page)
            tryVerify(function () { return wishes(t).length === 2 })
            compare(wishes(t), ["calibrate", "done"])
        }

        // Under Wayland a minimized window only says that it is not exposed.
        function test_a_window_not_exposed_ends_the_test() {
            var t = make("headphones", { follow: false }, { state: "off", cameras: [] })
            click(t, "headTest")
            var seen = part(t, "windowSeen")
            verify(seen, "who asks the window")
            seen.probe = createTemporaryQmlObject("import QtQml; QtObject { property bool exposed: true }", root)
            seen.probe.exposed = false
            compare(wishes(t), ["test", "done"])
        }

        function test_a_camera_above_or_below_is_told_data() {
            return [
                { tag: "above", middle: { yaw: 0, pitch: 20 }, says: Lang.t("vor deiner Mitte und 20° darüber", "in front of your middle and 20° above it") },
                { tag: "below", middle: { yaw: -12, pitch: -8 }, says: Lang.t("12° links von deiner Mitte und 8° darunter", "12° left of your middle and 8° below it") },
                { tag: "nearly level", middle: { yaw: 0, pitch: 5 }, says: Lang.t("vor deiner Mitte.", "in front of your middle.") }
            ]
        }
        function test_a_camera_above_or_below_is_told(data) {
            var t = make("headphones", { follow: true }, { state: "seen", yaw: 0, middle: data.middle })
            var said = part(t, "headPlace").text
            verify(said.indexOf(data.says) >= 0, said)
        }

        // The sentence once, then only what changed: it is longer than a second.
        function test_the_countdown_is_read_out_briefly() {
            var t = make("headphones", { follow: true }, { state: "seen", yaw: 0 })
            var line = part(t, "headCalibration")
            function now(how) {
                t.app.status = JSON.stringify({ head: { state: "seen", yaw: 0, calibration: how } })
                return line.announced
            }
            verify(now({ step: "countdown", left: 3 }).indexOf(Lang.t("Schau geradeaus", "Look straight")) >= 0)
            compare(now({ step: "countdown", left: 2 }), "2")
            compare(now({ step: "countdown", left: 1 }), "1")
            compare(now({ step: "hold", left: 0 }), Lang.t("Still halten …", "Hold still …"))
            compare(now({ step: "done" }), Lang.t("Mitte eingestellt.", "The middle is set."))
        }

        function test_a_page_left_untried_sends_nothing() {
            var t = make("headphones", { follow: true }, { state: "seen", yaw: 0 })
            t.page.visible = false
            compare(wishes(t), [])
            compare(heard(t, "unwatch"), 1)
        }

        function test_setting_the_middle_is_guided_data() {
            var look = Lang.t("Schau geradeaus", "Look straight")
            return [
                { tag: "countdown", how: { step: "countdown", left: 3 }, says: [look, "3 …"], busy: true },
                { tag: "hold", how: { step: "hold", left: 0 }, says: [look, Lang.t("Still halten", "Hold still")], busy: true },
                { tag: "done", how: { step: "done" }, says: [Lang.t("Mitte eingestellt", "The middle is set")], busy: false },
                { tag: "moved", how: { step: "moved" }, says: [Lang.t("bewegt", "moved"), Lang.t("nichts geändert", "nothing changed")], busy: false },
                { tag: "unseen", how: { step: "unseen" }, says: [Lang.t("keinen Kopf", "no head")], busy: false },
                { tag: "busy", how: { step: "failed", trouble: "busy" }, says: [Lang.t("Ein anderes Programm", "Another program"), Lang.t("nichts geändert", "nothing changed")], busy: false },
                { tag: "failed", how: { step: "failed" }, says: [Lang.t("Ohne Kamera", "without a camera")], busy: false }
            ]
        }
        function test_setting_the_middle_is_guided(data) {
            var t = make("headphones", { follow: true }, { state: "seen", yaw: 0, calibration: data.how })
            var said = part(t, "headCalibration").text
            data.says.forEach(function (words) { verify(said.indexOf(words) >= 0, said) })
            compare(part(t, "headCalibrate").enabled, !data.busy)
        }

        function test_the_camera_place_is_told_and_forgotten_data() {
            return [
                { tag: "left", middle: { yaw: -12, pitch: 3 }, says: Lang.t("12° links von deiner Mitte", "12° left of your middle") },
                { tag: "right", middle: { yaw: 40, pitch: 0 }, says: Lang.t("40° rechts von deiner Mitte", "40° right of your middle") },
                { tag: "ahead", middle: { yaw: 0, pitch: 0 }, says: Lang.t("vor deiner Mitte", "in front of your middle") },
                { tag: "none", middle: null, says: Lang.t("Keine Mitte", "No middle") }
            ]
        }
        function test_the_camera_place_is_told_and_forgotten(data) {
            var t = make("headphones", { follow: true }, { state: "seen", yaw: 0, middle: data.middle })
            var said = part(t, "headPlace").text
            verify(said.indexOf(data.says) >= 0, said)
            compare(part(t, "headReset").visible, data.middle !== null)
            if (data.middle) {
                click(t, "headReset")
                compare(wishes(t), ["reset"])
            }
        }

        // It would take the place of the countdown.
        function test_front_is_here_waits_while_the_middle_is_set() {
            var t = make("headphones", { follow: true }, { state: "seen", yaw: 0, calibration: { step: "countdown", left: 2 } })
            compare(part(t, "headCentre").enabled, false)
        }

        function test_the_front_is_set_from_the_section() {
            var t = make("headphones", { follow: true }, { state: "seen", yaw: 20 })
            click(t, "headCentre")
            compare(wishes(t), ["front"])
        }

        function test_a_camera_is_chosen_where_there_are_several() {
            var t = make("headphones", { follow: true, camera: "B" }, { state: "seen", yaw: 0, cameras: ["A", "B"] })
            var choice = part(t, "headCamera")
            verify(choice.visible)
            compare(choice.currentText, "B")
            choice.activated(1)
            compare(lastSet(t), { key: "head.camera", value: "A" })
            choice.activated(0)
            compare(lastSet(t), { key: "head.camera", value: null })

            t = make("headphones", { follow: true, camera: null }, { state: "seen", yaw: 0, cameras: ["A"] })
            compare(part(t, "headCamera").visible, false)
            t = make("headphones", { follow: true, camera: "B" }, { state: "failed", trouble: "gone", cameras: ["A"] })
            compare(part(t, "headCamera").currentText, "B")
        }

        // Nothing sticks out of a narrow window.
        function test_the_section_fits_at_360() {
            var t = make("speakers", { follow: true }, { state: "seen", yaw: 30, test: true, middle: { yaw: -12, pitch: 0 }, cameras: ["A", "B"] }, 360)
            var card = part(t, "headphoneCard")
            ;["headView", "headTest", "headCalibrate", "headCentre", "headReset", "headPhones", "headFollow"].forEach(function (name) {
                var item = part(t, name)
                var at = item.mapToItem(card, 0, 0)
                verify(at.x >= 0 && at.x + item.width <= card.width + 0.5, name + ": " + at.x + " + " + item.width + " in " + card.width)
            })
        }

        // An older service names no head.
        function test_a_status_without_a_head_is_off() {
            compare(Tracking.of({}).state, "off")
            compare(Tracking.films(Tracking.of(null)), false)
        }
    }
}
