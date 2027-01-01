import QtQuick
import QtTest
import ".."
import QtQuick.Controls as QQC2
import "../commands.js" as Commands

// The bar over a mode (`ModeBar`): when it comes, stays and goes, and what it leaves the mode.
Item {
    id: root
    width: 100
    height: 100

    ShellCase {
        name: "ModeBar"
        host: root

        readonly property int slowMs: 2000

        // On the mode `id` (Haiku: arrows and Space are its own), the bar gone.
        function quiet(id) {
            var t = start(id || "haiku")
            arrive(t, id || "haiku")
            // Offscreen the pointer rests in a corner, under the bar: off it.
            mouseMove(page(t), 20, 400)
            bar(t).lingerMs = quickMs
            bar(t).wake(quickMs)
            gone(t)
            return t
        }
        function gone(t) {
            tryCompare(bar(t), "shown", false, 2 * slowMs)
            tryCompare(part(t, "barStrip"), "visible", false, 2000)
        }
        function move(t) {
            mouseMove(page(t), 40, 500)
            mouseMove(page(t), 60, 520)
        }
        // Near the top edge, in every mode.
        function reach(t) {
            mouseMove(page(t), 40, 30)
            mouseMove(page(t), 60, 3)
        }
        // Slid in all the way. It stays longer for that: on a busy machine the slide outlasts
        // the short time of the tests.
        function here(t) {
            bar(t).wake(slowMs)
            tryVerify(function () { return bar(t).shown && part(t, "barStrip").y === 0 })
        }

        readonly property var keyed: ["skip", "back", "louder", "quieter", "settings"]
        property var asListed: ({})
        function initTestCase() {
            keyed.forEach(function (id) { asListed[id] = Commands.KEYS[id] })
        }
        function cleanup() {
            keyed.forEach(function (id) { Commands.KEYS[id] = asListed[id] })
        }

        function volumes(t) {
            return t.app.calls.filter(function (c) { return c.kind === "setSetting" })
                .map(function (c) { return c.args.join(" ") })
        }

        function test_its_keys_work() {
            var t = quiet()
            keyClick(Qt.Key_Right, Qt.ControlModifier)
            compare(t.app.count("skip"), 1)
            keyClick(Qt.Key_Left, Qt.ControlModifier)
            compare(t.app.count("back"), 1)
            keyClick(Qt.Key_Up, Qt.ControlModifier)
            keyClick(Qt.Key_Down, Qt.ControlModifier)
            compare(volumes(t), ["output.volume 0.85", "output.volume 0.75"])
            var label = part(t, "barSettings").text
            verify(label === "Einstellungen (Strg+,)" || label === "Settings (Ctrl+,)", label)
            keyClick(Qt.Key_Comma, Qt.ControlModifier)
            settings(t)
        }

        // The keys are those of the list, not the bar's own.
        function test_a_key_moved_in_the_list_moves_in_the_bar() {
            var moved = { skip: "J", back: "B", louder: "U", quieter: "D", settings: "P" }
            keyed.forEach(function (id) {
                Commands.KEYS[id] = { de: "Strg+" + moved[id], en: "Ctrl+" + moved[id] }
            })
            var t = quiet()
            keyClick(Qt.Key_Right, Qt.ControlModifier)
            keyClick(Qt.Key_Left, Qt.ControlModifier)
            keyClick(Qt.Key_Up, Qt.ControlModifier)
            keyClick(Qt.Key_Down, Qt.ControlModifier)
            compare(t.app.count("skip") + t.app.count("back") + t.app.count("setSetting"), 0)
            keyClick(Qt.Key_J, Qt.ControlModifier)
            compare(t.app.count("skip"), 1)
            keyClick(Qt.Key_B, Qt.ControlModifier)
            compare(t.app.count("back"), 1)
            keyClick(Qt.Key_U, Qt.ControlModifier)
            keyClick(Qt.Key_D, Qt.ControlModifier)
            compare(volumes(t), ["output.volume 0.85", "output.volume 0.75"])
            var label = part(t, "barSettings").text
            verify(label === "Einstellungen (Strg+P)" || label === "Settings (Ctrl+P)", label)
            keyClick(Qt.Key_P, Qt.ControlModifier)
            settings(t)
        }

        function test_it_shows_when_a_page_opens_and_leaves() {
            var t = start("haiku")
            arrive(t, "haiku")
            compare(bar(t).openMs, 3000)
            compare(bar(t).lingerMs, 2500)
            compare(bar(t).shown, true)
            // Off the bar: offscreen the pointer rests in a corner, under it.
            mouseMove(page(t), 20, 400)
            tryCompare(bar(t), "shown", false, 4000)
        }

        // What `Main.qml` sets for pictures (`--shot`, with `--bar`) and for `--perf`.
        function test_a_test_run_hides_or_pins_it() {
            var hidden = start("haiku", { bars: ModeBar.Policy.Hidden })
            arrive(hidden, "haiku")
            compare(bar(hidden).visible, false)
            var pinned = start("haiku", { bars: ModeBar.Policy.Pinned })
            arrive(pinned, "haiku")
            bar(pinned).wake(1)
            wait(2 * quickMs)
            compare(bar(pinned).shown, true)
        }

        function test_only_near_the_top_the_pointer_brings_it() {
            var t = quiet()
            move(t)
            mouseMove(page(t), 80, 120)
            compare(bar(t).shown, false)
            mouseMove(page(t), 80, 30)
            compare(bar(t).shown, true)
            move(t)
            gone(t)
        }

        function test_no_key_but_escape_brings_it() {
            var t = quiet()
            keyClick(Qt.Key_X)
            compare(bar(t).shown, false)
            keyClick(Qt.Key_Escape)
            compare(bar(t).shown, true)
        }

        // What a mode says at its top stands below the bar.
        function test_the_bar_covers_no_words_data() {
            return ["bohrkern", "garten"].map(function (id) { return { tag: id } })
        }
        function test_the_bar_covers_no_words(data) {
            var t = start(data.tag)
            arrive(t, data.tag)
            verify(page(t).headRoom >= part(t, "barStrip").height)
            compare(part(t, "content").y, page(t).headRoom)
        }

        // Every text a mode shows right away, whatever its layout.
        function texts(item, found) {
            for (var i = 0; i < item.children.length; i++) {
                var child = item.children[i]
                if (!child.visible || child.opacity === 0 || child.objectName === "barStrip") {
                    continue
                }
                if (typeof child.text === "string" && child.text !== "" && child.height > 0) {
                    found.push(child)
                }
                texts(child, found)
            }
            return found
        }
        function test_no_text_starts_under_the_bar_data() {
            return ["pendel", "satz", "flur", "echolot", "schaerfe", "treppenhaus", "wetter", "funkpeilung", "lauschen",
                    "dirigent", "geiger", "klangkarte"].map(function (id) { return { tag: id } })
        }
        function test_no_text_starts_under_the_bar(data) {
            var t = start(data.tag)
            arrive(t, data.tag)
            wait(50)
            // Also what waits for its load.
            var hidden = page(t).contentItem.children
            for (var i = 0; i < hidden.length; i++) {
                hidden[i].visible = true
            }
            wait(50)
            texts(page(t).contentItem, []).forEach(function (item) {
                var y = item.mapToItem(page(t), 0, 0).y
                verify(y >= part(t, "barStrip").height || y + item.height <= 0, item.text + " at " + y)
            })
        }

        function test_a_key_the_mode_takes_does_not_data() {
            return [{ tag: "haiku", mode: "haiku", key: Qt.Key_Right },
                    { tag: "bonsai's shears", mode: "bonsai", key: Qt.Key_S },
                    { tag: "to the hall's end", mode: "flur", key: Qt.Key_End, stage: { rooms: [{ year: 2001, songs: [] }] } },
                    { tag: "the aperture", mode: "schaerfe", key: Qt.Key_Plus, stage: { lineup: [{ id: "a", title: "A", depth: 0.5, side: 0 }] } },
                    { tag: "a modifier alone", mode: "haiku", key: Qt.Key_Shift }]
        }
        function test_a_key_the_mode_takes_does_not(data) {
            var t = quiet(data.mode)
            if (data.stage) {
                // Something to walk through: the stage has the keys only then.
                var name = Object.keys(data.stage)[0]
                page(t)[name] = data.stage[name]
                page(t).forceActiveFocus()
                wait(50)
                verify(t.window.activeFocusItem !== page(t))
            }
            keyClick(data.key)
            compare(bar(t).shown, false)
        }

        function test_escape_brings_it_with_the_focus_on_back() {
            var t = quiet()
            keyClick(Qt.Key_Escape)
            compare(bar(t).shown, true)
            compare(part(t, "barPlayer").activeFocus, true)
            compare(part(t, "barPlayer").Accessible.name.length > 0, true)
        }

        function test_focus_on_it_keeps_it_and_tab_goes_on() {
            var t = quiet()
            keyClick(Qt.Key_Escape)
            wait(2 * quickMs)
            compare(bar(t).shown, true)
            keyClick(Qt.Key_Tab)
            compare(part(t, "barModes").activeFocus, true)
        }

        function test_the_pointer_on_it_keeps_it() {
            var t = quiet()
            move(t)
            here(t)
            var strip = part(t, "barStrip")
            mouseMove(strip, strip.width / 2, strip.height / 2)
            bar(t).wake(quickMs)
            wait(3 * quickMs)
            compare(bar(t).shown, true)
            move(t)
            gone(t)
        }

        function test_its_list_keeps_it_and_gives_the_keys_back() {
            var t = quiet()
            var before = t.window.activeFocusItem
            move(t)
            here(t)
            var popup = part(t, "barList")
            mouseClick(part(t, "barModes"))
            tryCompare(popup, "opened", true)
            compare(t.window.activeFocusItem, row(findChild(popup.contentItem, "modes"), "haiku"))
            bar(t).wake(quickMs)
            wait(3 * quickMs)
            compare(bar(t).shown, true)
            keyClick(Qt.Key_Escape)
            tryCompare(popup, "visible", false)
            tryVerify(function () { return t.window.activeFocusItem === before })
            gone(t)
        }

        // By mouse the focus never leaves the mode; by keyboard it goes back after the use.
        function test_a_button_leaves_the_keys_with_the_mode() {
            var t = quiet()
            var before = t.window.activeFocusItem
            move(t)
            here(t)
            mouseClick(part(t, "mute"))
            compare(t.window.activeFocusItem, before)
            keyClick(Qt.Key_Escape)
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Tab)
            verify(t.window.activeFocusItem !== before)
            part(t, "barIdea").forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            var dialog = part(t, "thought")
            tryCompare(dialog, "opened", true)
            compare(bar(t).shown, true)
            dialog.close()
            tryVerify(function () { return t.window.activeFocusItem === before })
        }

        function test_a_held_button_keeps_it_away() {
            var t = quiet()
            reach(t)
            here(t)
            mousePress(page(t), 300, 500)
            compare(bar(t).shown, false)
            mouseMove(page(t), 340, 520)
            compare(bar(t).shown, false)
            mouseRelease(page(t), 340, 520)
            reach(t)
            compare(bar(t).shown, true)
        }

        function test_a_tap_on_the_mode_does_not_bring_it() {
            var t = quiet()
            mouseClick(page(t), 300, 500)
            compare(bar(t).shown, false)
        }

        // Geiger is played by moving over the field, with its meters at the top: there only the
        // window's edge brings the bar, and Esc.
        function test_a_mode_played_by_pointer_keeps_its_top_free_data() {
            return ["geiger", "ouija", "tusche", "wetter", "sternbild", "bruecke", "funkpeilung", "puls", "fahrzeit", "linie", "bonsai", "block"].map(function (id) { return { tag: id } })
        }
        function test_a_mode_played_by_pointer_keeps_its_top_free(data) {
            var t = quiet(data.tag)
            move(t)
            mouseMove(page(t), 80, 30)
            mouseClick(page(t), 80, 300)
            compare(bar(t).shown, false)
            mouseMove(page(t), 80, 3)
            compare(bar(t).shown, true)
            move(t)
            gone(t)
        }

        // Without a mouse or keys there is no other way out.
        function test_a_finger_at_the_edge_brings_it_data() { return [{ tag: "geiger" }, { tag: "haiku" }] }
        function test_a_finger_at_the_edge_brings_it(data) {
            var t = quiet(data.tag)
            var touch = touchEvent(page(t))
            touch.press(0, page(t), 200, 2).commit()
            touch.release(0, page(t), 200, 2).commit()
            tryCompare(bar(t), "shown", true, 500)
        }

        // Tusche wipes its sheet on Esc; with the focus on the bar Esc is the bar's.
        function test_escape_on_the_bar_leaves_every_mode_data() {
            return ["tusche", "haut", "lauschen", "ouija"].map(function (id) { return { tag: id } })
        }
        function test_escape_on_the_bar_leaves_every_mode(data) {
            var t = quiet(data.tag)
            // Esc is the mode's own here: F10 brings the bar.
            keyClick(Qt.Key_F10)
            verify(bar(t).shown)
            tryCompare(part(t, "barPlayer"), "activeFocus", true)
            keyClick(Qt.Key_Escape)
            tryCompare(t.window, "mode", "jetzt")
        }

        // Under the hidden bar lies the mode: a click there is the mode's.
        function test_hidden_it_takes_no_click() {
            var t = quiet()
            var stage = page(t)
            var spy = Qt.createQmlObject("import QtQuick; MouseArea { property int hits: 0; width: parent.width; height: 40; z: 50; onClicked: hits++ }", stage.contentItem)
            mouseClick(stage, 200, 20)
            compare(spy.hits, 1)
            here(t)
            mouseClick(stage, 200, 20)
            compare(spy.hits, 1, "the click fell through the bar")
            spy.destroy()
        }

        function test_the_bar_says_that_the_camera_is_on() {
            var t = quiet()
            t.window.width = 360
            tryCompare(page(t), "width", 360)
            // On speakers the button shows nothing of the camera.
            t.app.settings = JSON.stringify({ dsp: { hearing: "headphones" } })
            t.app.status = JSON.stringify({ head: { state: "seen", yaw: 3 } })
            move(t)
            here(t)
            var mark = part(t, "headphones")
            verify(mark.visible)
            verify(part(t, "headSign").visible)
            verify(mark.Accessible.name !== "")
            verify(mark.Accessible.description !== "")
            var strip = part(t, "barStrip")
            // Without an icon theme (Fusion here) every button shows its words instead.
            var names = part(t, "mute").iconMissing ? ["headphones"]
                : ["barPlayer", "barModes", "headphones", "barPlay", "mute", "volume", "barIdea", "barSettings"]
            names.forEach(function (name) {
                var item = part(t, name)
                tryVerify(function () {
                    var at = item.mapToItem(strip, 0, 0)
                    return item.visible && at.x >= 0 && at.x + item.width <= strip.width
                }, 1000, name)
            })
            t.app.status = JSON.stringify({ head: { state: "rests" } })
            tryCompare(part(t, "headSign"), "visible", false)
            verify(mark.visible, "the button stays: it is the way to the panel")
        }

        function test_narrow_every_part_stays_in_reach() {
            var t = quiet()
            t.window.width = 384
            tryCompare(page(t), "width", 384)
            move(t)
            here(t)
            var strip = part(t, "barStrip")
            if (part(t, "mute").iconMissing) {
                // Without an icon theme (Fusion here) every button shows its words instead.
                skip("no icon theme in this style")
            }
            var names = ["barPlayer", "barModes", "headphones", "barPlay", "mute", "volume", "barIdea", "barSettings"]
            names.forEach(function (name) {
                var item = part(t, name)
                tryVerify(function () {
                    var at = item.mapToItem(strip, 0, 0)
                    return item.visible && at.x >= 0 && at.x + item.width <= strip.width
                }, 1000, name)
            })
            verify(!part(t, "barSong").visible || part(t, "barSong").width === 0)
            compare(part(t, "barPlayer").display, QQC2.AbstractButton.IconOnly)
        }
    }
}
