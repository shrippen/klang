import QtQuick
import QtTest
import org.kde.kirigami as Kirigami
import Kante
import "../theme.js" as Theme

// The style "own": brightness, accent and tone of the settings reach Kante, the accent from
// the cover if wanted, in every window.
Item {
    id: root
    width: 900
    height: 700

    TestCase {
        id: tc
        name: "OwnTheme"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../OwnTheme.qml"))
        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../SettingsPage.qml"))
        property Component playerMaker: Qt.createComponent(Qt.resolvedUrl("../PlayerPage.qml"))
        property Component windowsMaker: Qt.createComponent(Qt.resolvedUrl("../Windows.qml"))
        property Component bigForm: Component {
            Window {
                property var klang
                property int look: 3
                width: 100
                height: 100
                visible: true
            }
        }

        function initTestCase() {
            KanteStyle.kind = KanteStyle.Kind.Kante
        }
        function cleanup() {
            KanteStyle.ownPalette = null
            KanteStyle.motion = true
            wait(20)
        }

        function settings(theme) {
            return JSON.stringify({ theme: Object.assign(
                { brightness: "dark", accent: "violet", tone: "cool", from: "chosen" }, theme || {}) })
        }
        function playing(id) {
            return JSON.stringify({ song: id ? { id: id, title: id, artist: "Ada", duration: 9, cover: "al-" + id } : null,
                                    position: 1 })
        }
        function make(theme, values) {
            var app = createTemporaryObject(fakeMaker, root, { settings: settings(theme), status: playing("a") })
            var own = createTemporaryObject(maker, root, Object.assign({ app: app, chosen: true }, values || {}))
            verify(own, maker.errorString())
            return { app: app, own: own }
        }
        // The service says the cover of the song `id` is the picture `name` ("": none).
        function told(t, id, name) {
            var asked = t.app.calls.filter(function (c) { return c.kind === "cover" && c.args[0] === "al-" + id })
            verify(asked.length > 0, "cover of " + id + " asked")
            t.app.coverReady("al-" + id, asked[0].args[1], name ? String(Qt.resolvedUrl("theme-" + name + ".png")) : "")
        }
        function accentFor(accent, brightness) {
            return String(KanteStyle.makePalette(brightness || KanteStyle.Brightness.Dark, accent, "cool").accent)
        }
        function worn() {
            return KanteStyle.ownPalette ? String(KanteStyle.accentColor) : ""
        }

        function test_the_settings_make_the_palette() {
            var t = make({ brightness: "light", accent: "red" })
            verify(KanteStyle.ownPalette)
            compare(KanteStyle.light, true)
            compare(worn(), accentFor("red", KanteStyle.Brightness.Light))
            t.app.settings = settings({ accent: "green" })
            compare(KanteStyle.light, false)
            compare(worn(), accentFor("green"))
        }

        function test_another_style_wears_none() {
            var t = make({})
            t.own.chosen = false
            compare(KanteStyle.ownPalette, null)
        }

        function test_a_coloured_cover_gives_the_accent() {
            var t = make({ from: "cover" })
            compare(worn(), accentFor("violet"), "nothing known yet")
            told(t, "a", "red")
            tryVerify(function () { return worn() === accentFor("#c03020") }, 3000, worn())
        }

        function test_grey_black_white_and_missing_covers_leave_the_chosen_accent() {
            for (const name of ["grey", "black", "white", ""]) {
                var t = make({ from: "cover" })
                told(t, "a", "red")
                tryVerify(function () { return worn() === accentFor("#c03020") }, 3000, worn())
                t.app.status = playing("b")
                compare(worn(), accentFor("#c03020"), "until the next is known")
                told(t, "b", name)
                tryVerify(function () { return worn() === accentFor("violet") }, 3000, name + " " + worn())
                t.own.destroy()
                t.app.destroy()
                wait(20)
            }
        }

        function test_a_late_cover_and_silence_leave_the_chosen_accent() {
            var t = make({ from: "cover" })
            told(t, "a", "blue")
            tryVerify(function () { return worn() === accentFor("#2040c0") }, 3000, worn())
            t.own.waitMs = 100
            t.app.status = playing("b")
            tryVerify(function () { return worn() === accentFor("violet") }, 3000, "late: " + worn())
            t.app.status = playing("a")
            told(t, "a", "blue")
            tryVerify(function () { return worn() === accentFor("#2040c0") }, 3000, worn())
            t.app.status = playing("")
            tryVerify(function () { return worn() === accentFor("violet") }, 3000, "silence: " + worn())
        }

        function test_the_accent_fades_only_where_it_is_seen() {
            for (const look of [{ seen: false, motion: true }, { seen: true, motion: false }]) {
                KanteStyle.motion = look.motion
                var t = make({ from: "cover" }, { seen: look.seen })
                told(t, "a", "red")
                var last = ""
                tryVerify(function () {
                    var now = worn()
                    verify(now === accentFor("violet") || now === accentFor("#c03020"), "a step between: " + now)
                    return now === accentFor("#c03020")
                }, 3000)
                t.own.destroy()
                t.app.destroy()
                wait(20)
            }
            KanteStyle.motion = true
            if (!KanteStyle.animate) {
                skip("the platform does not animate")
            }
            var t = make({ from: "cover" }, { seen: true })
            told(t, "a", "red")
            var between = false
            tryVerify(function () {
                var now = worn()
                between = between || (now !== accentFor("violet") && now !== accentFor("#c03020"))
                return now === accentFor("#c03020")
            }, 3000)
            verify(between, "no fade")
        }

        function test_both_windows_and_the_mini_alone_wear_it() {
            var app = createTemporaryObject(fakeMaker, root, { settings: settings({ brightness: "light" }),
                                                              status: playing("") })
            var windows = createTemporaryObject(windowsMaker, root,
                { klang: app, bigForm: bigForm, platform: "offscreen", style: 1 })
            verify(windows, windowsMaker.errorString())
            windows.openBig()
            verify(KanteStyle.ownPalette, "the big window chose it")
            windows.openMini("")
            tryCompare(windows.mini, "visible", true)
            // The big one goes: the mini keeps the look.
            windows.big.visible = false
            tryCompare(windows, "big", null)
            verify(KanteStyle.ownPalette, "gone with the big window")
            compare(KanteStyle.light, true)
            windows.closeMini()

            KanteStyle.ownPalette = null
            var alone = createTemporaryObject(windowsMaker, root,
                { klang: app, bigForm: bigForm, platform: "offscreen", style: Theme.OWN })
            KanteStyle.kind = KanteStyle.Kind.System
            alone.openMini("")
            compare(KanteStyle.kind, KanteStyle.Kind.Kante)
            verify(KanteStyle.ownPalette, "the mini alone")
            alone.mini.visible = false
        }

        QtObject {
            id: fakeWindow
            property int uiStyle: 3
            property string uiDisplay: "wave"
            property string uiVisual: "night"
            property var modes: []
            function openSettings() {}
            function closeSettings() {}
            function quit() {}
        }

        function sets(app) {
            return app.calls.filter(function (c) { return c.kind === "setSetting" })
                .map(function (c) { return c.args[0] + "=" + c.args[1] })
        }

        function all(item, wanted, found) {
            if (wanted(item)) {
                found.push(item)
            }
            for (var i = 0; i < item.children.length; i++) {
                all(item.children[i], wanted, found)
            }
            return found
        }

        // Every slider of the settings wears the accent, not the style's own look.
        function test_the_sliders_follow_the_accent() {
            failOnWarning(/Unable to assign/)
            var t = make({ accent: "red" })
            var page = createTemporaryObject(pageMaker, root, { app: t.app, window: fakeWindow, width: 900, height: 2000 })
            verify(page, pageMaker.errorString())
            wait(50)
            var sliders = all(page.contentItem, function (i) { return i.visualPosition !== undefined && i.handle !== undefined && i.from !== undefined }, [])
            verify(sliders.length >= 4, "sliders: " + sliders.length)
            for (const slider of sliders) {
                var fill = findChild(slider, "kanteSliderFill")
                verify(fill, "skinned")
                compare(String(fill.color), accentFor("red"))
                compare(slider.handle.opacity, 0, "the style's handle hidden")
            }
        }

        function rowOf(item) {
            while (item && !item.isSetting) {
                item = item.parent
            }
            return item
        }

        function test_the_settings_offer_it_data() {
            return [{ tag: "wide", width: 900 }, { tag: "narrow", width: 460 }]
        }
        function test_the_settings_offer_it(data) {
            fakeWindow.uiStyle = 3
            var app = createTemporaryObject(fakeMaker, root, { settings: settings({}) })
            var page = createTemporaryObject(pageMaker, root, { app: app, window: fakeWindow, width: data.width, height: 2000 })
            verify(page, pageMaker.errorString())
            wait(50)
            var style = findChild(page, "styleChoice")
            compare(style.currentIndex, Theme.OWN)
            compare(style.model.length, 4)
            var light = findChild(page, "themeBrightness")
            var tone = findChild(page, "themeTone")
            var accent = findChild(page, "themeAccent")
            var cover = findChild(page, "themeCover")
            var card = findChild(page, "lookCard")
            var edge = card.mapToItem(page, card.width, 0).x
            for (const item of [style, light, tone, accent, cover]) {
                verify(item && item.visible, "offered")
                var right = item.mapToItem(page, item.width, 0).x
                verify(right <= edge, item.objectName + " ends at " + right + " of " + edge)
            }
            // All rows as wide as the card's first: their lines end at one edge.
            for (const item of [light, tone, accent, cover]) {
                compare(rowOf(item).width, rowOf(style).width, item.objectName)
            }
            compare(accent.colors.length, KanteStyle.accentNames.length)
            compare(accent.currentIndex, KanteStyle.accentNames.indexOf("violet"))
            light.activated(1)
            tone.activated(KanteStyle.toneNames.indexOf("green"))
            accent.picked(KanteStyle.accentNames.indexOf("red"))
            cover.checked = true
            cover.toggled()
            compare(sets(app).join(" "), 'theme.brightness="light" theme.tone="green" theme.accent="red" theme.from="cover"')

            fakeWindow.uiStyle = 1
            tryCompare(light, "visible", false)
        }

        function over(top, ground) { return Qt.tint(ground, top) }

        // The cover tints the card: text on it stays readable, also with a white and a black one.
        function test_the_tinted_card_stays_readable_data() {
            return [{ tag: "light black", brightness: "light", picture: "black" },
                    { tag: "light blue", brightness: "light", picture: "blue" },
                    { tag: "dark white", brightness: "dark", picture: "white" }]
        }
        function test_the_tinted_card_stays_readable(data) {
            var t = make({ brightness: data.brightness, accent: "yellow" })
            t.app.status = playing("a")
            var page = createTemporaryObject(playerMaker, root, { app: t.app, window: fakeWindow, width: 460, height: 700 })
            verify(page, playerMaker.errorString())
            wait(50)
            t.app.calls.filter(function (c) { return c.kind === "cover" }).forEach(function (c) {
                t.app.coverReady("al-a", c.args[1], String(Qt.resolvedUrl("theme-" + data.picture + ".png")))
            })
            tryCompare(page, "coloured", true)
            var card = findChild(page, "card")
            wait(600)
            var ground = over(card.fillColor, KanteStyle.backgroundColor)
            for (const ink of [KanteStyle.textColor, KanteStyle.mutedTextColor, KanteStyle.accentTextColor]) {
                var ratio = KanteStyle.contrastOf(ink, ground)
                verify(ratio >= 4.45, ink + " on " + ground + " " + ratio.toFixed(2))
            }
        }
    }
}
