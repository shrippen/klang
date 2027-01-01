import QtQuick
import QtTest
import org.kde.kirigami as Kirigami
import Kante
import "../eq.js" as Eq

// "Find a profile" for the headphones' curve: the yes to OPRA, the search, the preview and
// applying a profile.
Item {
    id: root
    width: 600
    height: 2400

    QtObject {
        id: fakeWindow
        function closeSettings() {}
        function quit() {}
    }

    TestCase {
        name: "HeadphoneProfiles"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../SettingsPage.qml"))

        readonly property var mine: [{ kind: "peak", hz: 1000, "gain-db": 0, q: 1 }]
        readonly property var theirs: [
            { kind: "low-shelf", hz: 105, "gain-db": 4, q: 0.7 },
            { kind: "peak", hz: 2000, "gain-db": -3, q: 1.5 }]

        function profile(more) {
            return Object.assign({ author: "Anna Muster", details: "Measured by Lab A • Example Target",
                                   preamp: -4.5, bands: theirs, cut: 0, unknown: [] }, more || {})
        }
        function hits(text, profiles) {
            return JSON.stringify({ text: text, hits: [
                { id: "example::studio", vendor: "Example Audio", model: "Studio 400", profiles: profiles }] })
        }

        function make(more) {
            var app = createTemporaryObject(fakeMaker, root)
            var settings = Object.assign({ "sound-of": { id: "a" }, dsp: { hearing: "headphones", "preamp-db": 0, eq: { enabled: false, bands: mine } } }, more || {})
            app.settings = JSON.stringify(settings)
            app.status = JSON.stringify({ eqFor: { id: "a", name: "a" } })
            var page = createTemporaryObject(pageMaker, root, { app: app, window: fakeWindow, width: root.width, height: root.height })
            verify(page, pageMaker.errorString())
            waitForRendering(page)
            return { app: app, page: page, editor: findChild(page, "eqEditor"), rows: findChild(page, "headphoneCurve") }
        }
        function change(t, key, value) {
            var settings = JSON.parse(t.app.settings)
            settings[key] = value
            t.app.settings = JSON.stringify(settings)
        }
        // The curve as the service would tell it.
        function has(t, curve) {
            var dsp = JSON.parse(t.app.settings).dsp
            dsp["headphone-curve"] = curve
            change(t, "dsp", dsp)
        }
        function named(name, more) {
            return Object.assign({ name: name, "preamp-db": 0, enabled: true, bands: mine }, more || {})
        }
        function made(t, kind) {
            return t.app.calls.filter(function (c) { return c.kind === kind })
        }
        function child(t, name) {
            var item = findChild(t.page, name)
            verify(item, "no " + name)
            return item
        }
        function open(t) {
            child(t, "curveSearch").clicked()
            return child(t, "headphoneSearch")
        }
        // Types `text` and answers the search with `profiles`.
        function search(t, text, profiles) {
            var field = child(t, "headphoneQuery")
            field.text = text
            field.textEdited()
            tryVerify(function () { return made(t, "findHeadphones").some(function (c) { return c.args[0] === text }) })
            t.app.headphones = hits(text, profiles || [profile()])
            t.app.end("findHeadphones", "ok")
        }
        function pick(t, i) {
            tryVerify(function () { return findChild(t.page, "profile-0-" + (i || 0)) })
            child(t, "profile-0-" + (i || 0)).clicked()
        }

        // Also after a test that failed.
        function cleanup() { KanteStyle.kind = KanteStyle.Kind.System }

        function test_nothing_is_asked_without_the_yes() {
            var t = make()
            open(t)
            verify(child(t, "eqOpraText").visible)
            verify(child(t, "eqOpraText").text.indexOf("OPRA") >= 0)
            compare(made(t, "findHeadphones").length, 0)
            verify(!findChild(t.page, "headphoneQuery") || !findChild(t.page, "headphoneQuery").visible)

            child(t, "eqOpraAgree").clicked()
            compare(made(t, "setSetting")[0].args, ["opra", "true"])
            compare(made(t, "findHeadphones").length, 0)
            // As the service answers: the list is asked for.
            change(t, "opra", true)
            compare(made(t, "findHeadphones").map(function (c) { return c.args[0] }), [""])
        }

        function test_hits_show_vendor_model_and_who_made_the_profile() {
            var t = make({ opra: true })
            open(t)
            search(t, "studio", [profile(), profile({ author: "Ben Beispiel", details: "" })])
            tryVerify(function () { return findChild(t.page, "profile-0-1") })
            compare(child(t, "hit-0").text, "Example Audio Studio 400")
            compare(child(t, "author-0-0").text, "Anna Muster")
            compare(child(t, "details-0-0").text, "Measured by Lab A • Example Target")
            compare(child(t, "author-0-1").text, "Ben Beispiel")
            verify(!child(t, "details-0-1").visible)
            // OPRA and its licence stand beside what it gave.
            verify(child(t, "opraCredit").text.indexOf("CC BY-SA 4.0") >= 0)
        }

        // Kante's own headings: letters apart by a share of the size, which must be given.
        function test_the_name_of_the_headphones_is_one_word_after_another() {
            KanteStyle.kind = KanteStyle.Kind.Kante
            var t = make({ opra: true })
            open(t)
            search(t, "studio")
            tryVerify(function () { return findChild(t.page, "hit-0") })
            var name = child(t, "hit-0")
            var apart = name.font.letterSpacing, size = name.font.pointSize, wide = name.contentWidth

            verify(size > Kirigami.Theme.defaultFont.pointSize, "size " + size)
            verify(apart >= 0 && apart < size / 4, "apart " + apart)
            verify(wide < name.text.length * size * 2, "width " + wide)
        }

        /** Found, the load state leaves no gap over the headphones. */
        function test_the_hits_follow_the_field_without_a_gap() {
            var t = make()
            open(t)
            waitForRendering(t.page)
            change(t, "opra", true)
            var field = child(t, "headphoneQuery")
            // The loading state is drawn first, as in the window.
            wait(200)
            search(t, "studio")
            var title = child(t, "hit-0")
            var panel = child(t, "headphoneSearch")
            // Only once the layout has placed it.
            wait(200)
            var at = title.mapToItem(panel, 0, 0).y
            verify(at > field.y + field.height && at < field.y + field.height + 40, "title at " + at)
        }

        function test_a_preview_changes_nothing_and_applying_sends_one_piece() {
            var t = make({ opra: true })
            open(t)
            search(t, "studio")
            pick(t)
            var graph = child(t, "previewGraph")
            verify(graph.visible)
            verify(graph.curve.length > 0)
            compare(graph.bands.length, 0)
            compare(made(t, "setSound").length, 0)
            compare(t.editor.bands, mine)

            child(t, "profileApply").clicked()
            compare(made(t, "setSound").length, 1)
            var args = made(t, "setSound")[0].args
            compare(args[0], "a")
            var changes = JSON.parse(args[1])
            compare(Object.keys(changes), ["dsp.headphone-curve"])
            compare(changes["dsp.headphone-curve"],
                    { name: "Example Audio Studio 400 · Anna Muster (Measured by Lab A • Example Target)",
                      "preamp-db": -4.5, enabled: true, bands: theirs })
            verify(child(t, "curveUndo").visible)
        }

        function test_the_name_stands_in_the_row_and_goes_without_it() {
            var t = make({ opra: true })
            has(t, named("Example Audio Studio 400 · Anna Muster"))
            var row = child(t, "curveRow")
            var line = child(t, "curveOpraText")
            verify(row.hint.indexOf("Anna Muster") >= 0, row.hint)
            verify(line.visible && line.text.indexOf("CC BY-SA 4.0") >= 0, line.text)
            has(t, named(""))
            verify(!line.visible)
        }

        /** +10 twice against -20: limited to -12 the sum would stand 8 dB higher. */
        readonly property var cut20: [{ kind: "peak", hz: 1000, "gain-db": 10, q: 1 },
                                      { kind: "peak", hz: 1000, "gain-db": 10, q: 1 },
                                      { kind: "peak", hz: 1000, "gain-db": -20, q: 1 }]

        function test_the_preamp_is_lowered_where_limiting_would_make_it_louder() {
            var t = make({ opra: true })
            open(t)
            search(t, "studio", [profile({ preamp: -1, bands: cut20 })])
            pick(t)
            var note = child(t, "profileNote")
            verify(note.text.indexOf("um 8 dB gesenkt") >= 0 || note.text.indexOf("by 8 dB") >= 0, note.text)
            child(t, "profileApply").clicked()
            compare(JSON.parse(made(t, "setSound").pop().args[1])["dsp.headphone-curve"]["preamp-db"], -9)
        }

        function test_a_curve_from_elsewhere_ends_undo() {
            var t = make({ opra: true })
            open(t)
            search(t, "studio")
            pick(t)
            child(t, "profileApply").clicked()
            has(t, named("Example Audio Studio 400 · Anna Muster (Measured by Lab A • Example Target)"))
            verify(child(t, "curveUndo").visible, "the echo of the own change")
            has(t, named("Another · Ben"))
            verify(!child(t, "curveUndo").visible)
        }

        function test_a_file_read_meanwhile_does_not_forget_the_preview_s_device() {
            var t = make({ opra: true })
            open(t)
            search(t, "studio")
            pick(t)
            t.app.profile = { preamp: -2, bands: mine }
            t.rows.read("file:///x")
            change(t, "sound-of", { id: "b" })
            t.app.calls = []
            child(t, "profileApply").clicked()
            compare(made(t, "setSound").length, 0, JSON.stringify(t.app.calls))
            verify(child(t, "curveSaid").visible)
        }

        function test_typing_does_not_ask_again_after_a_failure() {
            var t = make({ opra: true })
            open(t)
            var asked = function () {
                return t.app.calls.filter(function (c) { return c.kind === "findHeadphones" }).length
            }
            t.app.end("findHeadphones", "failed", "OPRA did not answer")
            var before = asked()
            var field = child(t, "headphoneQuery")
            field.text = "studio"
            field.textEdited()
            wait(400)
            compare(asked(), before)
            child(t, "opraRetry").clicked()
            compare(asked(), before + 1)
        }

        function test_a_failure_of_opra_is_not_blamed_on_navidrome() {
            var t = make({ opra: true })
            t.app.connection = JSON.stringify({ navidrome: { state: "failed", problem: "missing" } })
            open(t)
            t.app.end("findHeadphones", "failed", "OPRA did not answer")
            verify(!child(t, "opraLoad").noServer)
        }

        /** A search that waited for the player is answered after the field moved on. */
        function test_late_hits_of_another_text_are_not_shown_and_the_field_is_asked() {
            var t = make({ opra: true })
            open(t)
            var field = child(t, "headphoneQuery")
            field.text = "hd"
            field.textEdited()
            wait(400)
            var old = t.app.pending.findHeadphones
            t.app.end("findHeadphones", "failed", "no player")
            field.text = "momentum"
            field.textEdited()
            wait(400)
            t.app.calls = []
            t.app.headphones = hits("hd", [profile()])
            t.app.loaded(old, "findHeadphones", "ok", "")
            wait(100)
            verify(!findChild(t.page, "hit-0"), "hits of another text")
            compare(made(t, "findHeadphones").map(function (c) { return c.args[0] }), ["momentum"])
            t.app.headphones = hits("momentum", [profile()])
            t.app.end("findHeadphones", "ok")
            tryVerify(function () { return findChild(t.page, "hit-0") })
        }

        function test_opra_beside_the_curve_is_a_button_the_keys_reach() {
            var t = make({ opra: true })
            has(t, named("Example Audio Studio 400 · Anna Muster"))
            var link = child(t, "curveOpra")
            verify(link.visible)
            compare(link.text, "OPRA")
            child(t, "curveSearch").forceActiveFocus()
            for (var i = 0; i < 4 && !link.activeFocus; i++) {
                keyClick(Qt.Key_Tab)
            }
            verify(link.activeFocus)
            has(t, named(""))
            verify(!link.visible)
        }

        function test_kinds_left_out_are_said_in_words() {
            var odd = { cut: 0, unknown: ["low_pass", "high_pass", "band_pass", "band_stop", "comb"] }
            compare(Eq.leftOut(odd, false, true),
                    "Nicht unterstützte Filterarten entfallen: Tiefpass, Hochpass, Bandpass, Kerbe, comb.")
            compare(Eq.leftOut(odd, false, false),
                    "Unsupported kinds of filter are left out: low pass, high pass, band pass, notch, comb.")
        }

        function test_undo_brings_back_the_curve_before() {
            var t = make({ opra: true })
            var old = named("Old · Carla")
            has(t, old)
            open(t)
            search(t, "studio")
            pick(t)
            child(t, "profileApply").clicked()
            has(t, JSON.parse(made(t, "setSound")[0].args[1])["dsp.headphone-curve"])
            t.app.calls = []

            child(t, "curveUndo").clicked()
            compare(JSON.parse(made(t, "setSound")[0].args[1]), { "dsp.headphone-curve": old })
        }

        function test_what_is_left_out_or_limited_is_said() {
            var t = make({ opra: true })
            open(t)
            search(t, "studio", [profile({ cut: 2, unknown: ["low_pass"],
                                           bands: [{ kind: "peak", hz: 1000, "gain-db": 20, q: 1 }] })])
            pick(t)
            var note = child(t, "profileNote")
            verify(note.visible)
            verify(note.text.indexOf("2") >= 0 && note.text.indexOf("low_pass") < 0, note.text)
            child(t, "profileApply").clicked()
            var changes = JSON.parse(made(t, "setSound")[0].args[1])
            compare(changes["dsp.headphone-curve"].bands[0]["gain-db"], 12)
        }

        function test_a_profile_chosen_for_another_device_is_not_applied() {
            var t = make({ opra: true })
            open(t)
            search(t, "studio")
            pick(t)
            var apply = child(t, "profileApply")
            change(t, "sound-of", { id: "b" })
            apply.clicked()
            compare(made(t, "setSound").length, 0, JSON.stringify(t.app.calls))
            verify(child(t, "curveSaid").visible)
        }

        function test_the_keys_reach_search_profile_and_apply() {
            var t = make({ opra: true })
            open(t)
            var field = child(t, "headphoneQuery")
            tryVerify(function () { return field.activeFocus })
            search(t, "studio")
            var row
            tryVerify(function () { row = findChild(t.page, "profile-0-0"); return row })
            verify(row.Accessible.name.indexOf("Anna Muster") >= 0 && row.Accessible.name.indexOf("Studio 400") >= 0)
            keyClick(Qt.Key_Tab)
            tryVerify(function () { return row.activeFocus })
            keyClick(Qt.Key_Space)
            var apply = child(t, "profileApply")
            keyClick(Qt.Key_Tab)
            tryVerify(function () { return apply.activeFocus })
            keyClick(Qt.Key_Space)
            compare(made(t, "setSound").length, 1)
        }

        function test_the_yes_can_be_taken_back() {
            var t = make({ opra: true })
            open(t)
            var off = child(t, "opraSwitch")
            off.toggle()
            off.toggled()
            var sets = made(t, "setSetting")
            compare(sets[sets.length - 1].args, ["opra", "false"])
            change(t, "opra", false)
            verify(child(t, "eqOpraText").visible)
        }
    }
}
