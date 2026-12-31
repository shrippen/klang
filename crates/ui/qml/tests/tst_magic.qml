import QtQuick
import QtTest
import Kante

// Klangzauber: the page's cards and its one control, the button beside the song that leads
// there, and the ways from the settings and the palette.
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

        function open(variant) {
            var t = start("jetzt", {}, { status: playing, settings: magic(variant) })
            arrive(t, "jetzt")
            t.window.openMagic()
            tryVerify(function () { return page(t).objectName === "magic" && page(t).isCurrentPage }, 5000)
            tryVerify(function () { return page(t).mapToItem(null, 0, 0).x === 0 }, 5000)
            return t
        }

        // The calls of setSetting, as "key value".
        function asked(app) {
            return app.calls.filter(function (call) { return call.kind === "setSetting" })
                .map(function (call) { return call.args.join(" ") })
        }

        function test_a_card_sets_its_variant_at_once() {
            var t = open(null)
            verify(part(t, "magicOff").checked)
            verify(!part(t, "magicAmount").enabled)

            mouseClick(part(t, "magic-hall"))
            compare(asked(t.app), ['dsp.magic.variant "hall"'])

            t.app.settings = magic("hall")
            verify(!part(t, "magicOff").checked)
            verify(part(t, "magic-hall").Accessible.checked)
            compare(part(t, "magicPercent").text, "25 %")

            mouseClick(part(t, "magicOff"))
            compare(asked(t.app)[1], "dsp.magic.variant null")
            t.window.destroy()
        }

        function test_the_one_control_sets_the_amount_of_the_variant_chosen() {
            var t = open("hall")
            var slider = part(t, "magicAmount")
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
            var off = part(t, "magicOff")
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
            compare(part(t, "magicPercent").text, "100 %")
            t.app.settings = JSON.stringify({ dsp: { magic: { variant: "hall", hall: -1 } } })
            compare(part(t, "magicPercent").text, "0 %")
            t.window.destroy()
        }

        // A window too low for the page.
        function low(variant) {
            var t = open(variant)
            t.window.width = 420
            t.window.height = 330
            tryVerify(function () { return view(t).contentHeight > view(t).height + 100 })
            return t
        }
        function view(t) { return page(t).pager.target }

        // The wheel scrolls the page, also over the slider.
        function test_the_wheel_leaves_the_amount() {
            var t = low("hall")
            var slider = part(t, "magicAmount")
            // The end of the page: there the slider is in sight.
            var end = view(t).contentHeight - view(t).height
            view(t).contentY = end
            mouseWheel(slider, slider.width / 2, slider.height / 2, 0, 120)
            tryVerify(function () { return view(t).contentY < end })
            compare(slider.value, 0.25)
            compare(asked(t.app).length, 0)
            t.window.destroy()
        }

        function test_keys_scroll_it_as_soon_as_it_is_open() {
            var t = low("hall")
            keyClick(Qt.Key_End)
            tryVerify(function () { return view(t).contentY > 0 })
            t.window.destroy()
        }

        function test_keys_reach_and_choose_a_card() {
            var t = open(null)
            var card = part(t, "magic-dream")
            card.forceActiveFocus(Qt.TabFocusReason)

            keyClick(Qt.Key_Space)
            keyClick(Qt.Key_Return)

            compare(asked(t.app), ['dsp.magic.variant "dream"', 'dsp.magic.variant "dream"'])
            t.window.destroy()
        }

        function test_escape_leads_back_to_the_player() {
            var t = open(null)
            keyClick(Qt.Key_Escape)
            arrive(t, "jetzt")
            tryVerify(function () { return page(t).objectName !== "magic" })
            t.window.destroy()
        }

        function test_the_button_beside_the_song_shows_it_is_on_and_leads_there() {
            var t = start("jetzt", {}, { status: playing, settings: magic(null) })
            arrive(t, "jetzt")
            var button = part(t, "magic")
            verify(!button.checked)

            t.app.settings = magic("dream")
            verify(button.checked)
            verify(button.text.indexOf("Traum") >= 0 || button.text.indexOf("Dream") >= 0, button.text)

            mouseClick(button)
            tryVerify(function () { return page(t).objectName === "magic" }, 5000)
            t.window.destroy()
        }

        function test_the_equalizer_is_one_click_away_and_leads_back() {
            var t = open("room")
            mouseClick(part(t, "magicEqualizer"))
            settings(t)
            tryVerify(function () { return page(t).flickable.contentY > 0 }, 5000)

            // And from there Klangzauber again, without a second settings page.
            mouseClick(part(t, "openMagic"))
            tryVerify(function () { return page(t).objectName === "magic" && page(t).isCurrentPage }, 5000)
            tryVerify(function () { return page(t).mapToItem(null, 0, 0).x === 0 }, 5000)
            var deep = t.window.pageStack.depth
            mouseClick(part(t, "magicEqualizer"))
            settings(t)
            compare(t.window.pageStack.depth, deep - 1)
            t.window.destroy()
        }

        function test_the_palette_opens_it() {
            var t = start("jetzt", {}, { status: playing })
            arrive(t, "jetzt")
            keyClick(Qt.Key_K, Qt.ControlModifier)
            var palette = findChild(page(t), "palette")
            tryVerify(function () { return palette.opened })
            palette.triggered("magic")
            palette.close()
            tryVerify(function () { return page(t).objectName === "magic" }, 5000)
            t.window.destroy()
        }
    }
}
