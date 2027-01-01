import QtQuick
import QtTest
import Kante

// Klangzauber: the popup's cards and its one control, the button beside the song that opens
// it, and the ways from the settings and the palette.
Item {
    id: root
    width: 900
    height: 700

    ShellCase {
        name: "Magic"
        host: root

        readonly property string playing:
            '{"song":{"id":"a","title":"A","artist":"B","duration":100},"position":1,"length":100}'

        function magic(variant) {
            return JSON.stringify({ dsp: { magic: { variant: variant, room: 0.5, hall: 0.25,
                                                    "old-record": 0.5, dream: 0.5 } } })
        }

        function popup(t) { return findChild(page(t), "magicPopup") }
        function inside(t, name) {
            var found = findChild(popup(t).contentItem, name)
            verify(found, name)
            return found
        }
        function player(variant) {
            var t = start("jetzt", {}, { status: playing, settings: magic(variant) })
            arrive(t, "jetzt")
            return t
        }
        function open(variant) {
            var t = player(variant)
            mouseClick(part(t, "magic"))
            tryCompare(popup(t), "opened", true)
            return t
        }

        // The calls of setSetting, as "key value".
        function asked(app) {
            return app.calls.filter(function (call) { return call.kind === "setSetting" })
                .map(function (call) { return call.args.join(" ") })
        }

        function test_every_frame_is_in_view_data() {
            return [{ tag: "wide", width: 900 }, { tag: "narrow", width: 360 }]
        }
        // A card's frame is one pixel, centred on its shape's edge: hover and focus draw in it.
        function test_every_frame_is_in_view(data) {
            var t = open("hall")
            mouseClick(inside(t, "magicOff"))
            t.window.width = data.width
            var view = inside(t, "magicView")
            var half = 0.5
            ;["room", "hall", "old-record", "dream"].forEach(function (id) {
                var shape = inside(t, "magic-" + id + "-frame")
                var at = shape.mapToItem(view, 0, 0)
                var said = [id, at.x, at.y, shape.width, view.width].join(" ")
                verify(at.x - half >= 0 && at.y - half >= 0, said)
                verify(at.x + shape.width + half <= view.width, said)
                verify(at.y + shape.height + half <= view.height, said)
            })
            t.window.destroy()
        }

        function test_a_card_sets_its_variant_at_once() {
            var t = open(null)
            verify(inside(t, "magicOff").checked)
            verify(!inside(t, "magicAmount").enabled)

            mouseClick(inside(t, "magic-hall"))
            compare(asked(t.app), ['dsp.magic.variant "hall"'])

            t.app.settings = magic("hall")
            verify(!inside(t, "magicOff").checked)
            verify(inside(t, "magic-hall").Accessible.checked)
            compare(inside(t, "magicPercent").text, "25 %")

            mouseClick(inside(t, "magicOff"))
            compare(asked(t.app)[1], "dsp.magic.variant null")
            t.window.destroy()
        }

        function test_the_one_control_sets_the_amount_of_the_variant_chosen() {
            var t = open("hall")
            var slider = inside(t, "magicAmount")
            compare(slider.value, 0.25)

            slider.forceActiveFocus()
            keyClick(Qt.Key_Right)

            compare(asked(t.app).length, 1)
            var parts = asked(t.app)[0].split(" ")
            compare(parts[0], "dsp.magic.hall")
            fuzzyCompare(Number(parts[1]), 0.3, 0.001)
            t.window.destroy()
        }

        // Plasma's style marks no button that cannot be toggled: a tick says it.
        function test_off_is_marked_while_chosen() {
            var t = open(null)
            var off = inside(t, "magicOff")
            verify(off.icon.name !== "", "no mark")
            if (!KanteStyle.themed) {
                compare(off.icon.color, KanteStyle.accentColor)
            }
            t.app.settings = magic("hall")
            compare(off.icon.name, "")
            t.window.destroy()
        }

        function test_an_amount_out_of_range_is_shown_within() {
            var t = open("hall")
            t.app.settings = JSON.stringify({ dsp: { magic: { variant: "hall", hall: 5 } } })
            compare(inside(t, "magicPercent").text, "100 %")
            t.app.settings = JSON.stringify({ dsp: { magic: { variant: "hall", hall: -1 } } })
            compare(inside(t, "magicPercent").text, "0 %")
            t.window.destroy()
        }

        function view(t) { return inside(t, "magicView") }

        function test_it_says_what_the_chosen_sound_does() {
            var t = open("room")
            verify(inside(t, "magicSays").text.length > 0)
            var said = inside(t, "magicSays").text
            t.app.settings = magic("hall")
            verify(inside(t, "magicSays").text !== said)
            t.window.destroy()
        }

        function test_it_fits_a_narrow_window() {
            var t = player("hall")
            t.window.width = 360
            t.window.height = 640
            wait(100)
            mouseClick(part(t, "magic"))
            tryCompare(popup(t), "opened", true)
            var left = popup(t).contentItem.mapToItem(null, 0, 0).x - popup(t).leftPadding
            verify(left >= 0 && left + popup(t).width <= 360, left + " + " + popup(t).width)
            compare(view(t).contentHeight, view(t).height, "scrolls although it has room")
            t.window.destroy()
        }

        // The wheel scrolls a low popup, also over the slider.
        function test_the_wheel_leaves_the_amount() {
            var t = player("hall")
            t.window.width = 420
            t.window.height = 260
            wait(100)
            popup(t).openAt(part(t, "magic"))
            tryCompare(popup(t), "opened", true)
            var end = view(t).contentHeight - view(t).height
            verify(end > 0, "nothing to scroll")
            view(t).contentY = end
            var slider = inside(t, "magicAmount")
            mouseWheel(slider, slider.width / 2, slider.height / 2, 0, 120)
            tryVerify(function () { return view(t).contentY < end })
            compare(slider.value, 0.25)
            compare(asked(t.app).length, 0)
            t.window.destroy()
        }

        function test_keys_reach_and_choose_a_card() {
            var t = open(null)
            inside(t, "magic-dream").forceActiveFocus(Qt.TabFocusReason)

            keyClick(Qt.Key_Space)
            keyClick(Qt.Key_Return)

            compare(asked(t.app), ['dsp.magic.variant "dream"', 'dsp.magic.variant "dream"'])
            compare(t.app.count("pause"), 0)
            t.window.destroy()
        }

        function test_escape_closes_it() {
            var t = open(null)
            keyClick(Qt.Key_Escape)
            tryCompare(popup(t), "visible", false)
            compare(page(t).objectName !== "settings", true)
            t.window.destroy()
        }

        function test_a_press_beside_closes_it() {
            var t = open(null)
            mouseClick(t.window.contentItem, t.window.width - 5, 5)
            tryCompare(popup(t), "visible", false)
            t.window.destroy()
        }

        function test_the_button_beside_the_song_shows_it_is_on_and_opens_it() {
            var t = player(null)
            var button = part(t, "magic")
            verify(!button.checked)

            t.app.settings = magic("dream")
            verify(button.checked)
            verify(button.text.indexOf("Traum") >= 0 || button.text.indexOf("Dream") >= 0, button.text)

            mouseClick(button)
            tryCompare(popup(t), "opened", true)
            t.window.destroy()
        }

        function test_the_equalizer_is_one_click_away() {
            var t = open("room")
            mouseClick(inside(t, "magicEqualizer"))
            settings(t)
            tryVerify(function () { return page(t).flickable.contentY > 0 }, 5000)

            // And from there Klangzauber again, over the settings.
            var deep = t.window.pageStack.depth
            wait(500)
            mouseClick(part(t, "openMagic"))
            tryCompare(popup(t), "opened", true)
            mouseClick(inside(t, "magic-hall"))
            compare(asked(t.app).pop(), 'dsp.magic.variant "hall"')
            mouseClick(inside(t, "magicEqualizer"))
            tryCompare(popup(t), "visible", false)
            compare(t.window.pageStack.depth, deep)
            t.window.destroy()
        }

        function test_escape_in_the_settings_closes_the_popup_alone() {
            var t = player(null)
            t.window.openSettings("equalizer")
            settings(t)
            wait(500)
            mouseClick(part(t, "openMagic"))
            tryCompare(popup(t), "opened", true)
            keyClick(Qt.Key_Escape)
            tryCompare(popup(t), "visible", false)
            compare(page(t).objectName, "settings")
            t.window.destroy()
        }

        function test_the_palette_opens_it_data() {
            return [{ tag: "jetzt", tab: 0 }, { tag: "modes", tab: 4 }]
        }
        function test_the_palette_opens_it(data) {
            var t = player(null)
            page(t).tab = data.tab
            keyClick(Qt.Key_K, Qt.ControlModifier)
            var palette = findChild(page(t), "palette")
            tryVerify(function () { return palette.opened })
            palette.triggered("magic")
            palette.close()
            tryCompare(popup(t), "opened", true)
            t.window.destroy()
        }
    }
}
