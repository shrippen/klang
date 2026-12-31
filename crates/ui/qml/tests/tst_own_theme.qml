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
            property string uiDisplay: "wave"
            property string uiVisual: "night"
            property var modes: []
            function arg(name, fallback) { return fallback }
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
            var app = createTemporaryObject(fakeMaker, root, { settings: settings({ style: "own" }) })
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

            app.settings = settings({ style: "kante" })
            tryCompare(light, "visible", false)
        }

        function over(top, ground) { return Qt.tint(ground, top) }

        // The cover tints the player's card as far as everything on it stays readable.
        readonly property var covers: ["#ffffff", "#000000", "#808080", "#ff0000", "#00ff00", "#0000ff", "#ffff00", "#00ffff"]
        readonly property real most: 0.16

        // What the card's inks miss on `fill`: 4.5 for text, the accent's fill 3, on a light
        // card as much as Kante's yellow on Leinen; never more than the untinted card gives.
        // The same wherever the colours come from.
        function misses(what, fill, found) {
            var base = over(KanteStyle.cardColor, KanteStyle.backgroundColor)
            var ground = over(fill, KanteStyle.backgroundColor)
            var light = KanteStyle.relLum(base) > 0.18
            var leinen = KantePalette.light
            // Kante's rule: on the faintest of its own light grounds.
            var floor = light ? 0.99 * Math.min(...[leinen.ground, over(leinen.card, leinen.ground),
                over(leinen.sunken, leinen.ground), over(leinen.dialog, leinen.ground)]
                .map(function (g) { return KanteStyle.contrastOf(leinen.accent, g) })) : 3
            var inks = [["text", KanteStyle.textColor, 4.5], ["muted", KanteStyle.mutedTextColor, 4.5],
                        ["accent text", KanteStyle.accentTextColor, 4.5], ["accent", KanteStyle.accentColor, floor]]
            for (const ink of inks) {
                var least = Math.min(ink[2], KanteStyle.contrastOf(over(ink[1], base), base)) - 0.005
                var ratio = KanteStyle.contrastOf(over(ink[1], ground), ground)
                if (ratio < least) {
                    found.push(what + " " + ink[0] + " " + ratio.toFixed(2) + " < " + least.toFixed(2))
                }
            }
        }
        function readable(what, found) {
            for (const cover of covers) {
                misses(what + " " + cover, Theme.cardFill(KanteStyle, KantePalette.light, Qt.color(cover), most), found)
            }
        }

        function test_the_card_fill_stays_readable_with_own_colours() {
            var found = []
            for (const brightness of [KanteStyle.Brightness.Dark, KanteStyle.Brightness.Light]) {
                for (const accent of KanteStyle.accentNames) {
                    for (const tone of KanteStyle.toneNames) {
                        KanteStyle.ownPalette = KanteStyle.makePalette(brightness, accent, tone)
                        readable(brightness + " " + accent + " " + tone, found)
                    }
                }
            }
            compare(found.slice(0, 12).join("\n"), "")
        }

        function test_the_card_fill_stays_readable_in_the_other_styles() {
            var found = []
            for (const kind of [KanteStyle.Kind.Kante, KanteStyle.Kind.KanteLight, KanteStyle.Kind.System]) {
                KanteStyle.kind = kind
                for (const light of [false, true]) {
                    KanteStyle.preferDark = !light
                    KanteStyle.preferLight = light
                    readable("kind " + kind + (light ? " light" : " dark"), found)
                }
            }
            KanteStyle.kind = KanteStyle.Kind.Kante
            KanteStyle.preferDark = false
            KanteStyle.preferLight = false
            compare(found.slice(0, 12).join("\n"), "")
        }

        // Every ready scheme reads: its own text on its ground, and what klang wears of it
        // on every card.
        function test_every_scheme_reads() {
            var found = []
            for (const scheme of Theme.SCHEMES) {
                var raw = KanteStyle.contrastOf(Qt.color(scheme.text), Qt.color(scheme.ground))
                if (raw < 4.5) {
                    found.push(scheme.id + " raw text " + raw.toFixed(2))
                }
                var brightness = scheme.light ? KanteStyle.Brightness.Light : KanteStyle.Brightness.Dark
                KanteStyle.ownPalette = Theme.dress(KanteStyle,
                    KanteStyle.makePalette(brightness, scheme.accent, "warm"), scheme.id)
                compare(String(KanteStyle.backgroundColor), scheme.ground, scheme.id)
                readable(scheme.id, found)
                // The signal colours are words too, on the ground and on a card.
                var ground = KanteStyle.backgroundColor
                var card = Qt.tint(ground, KanteStyle.cardColor)
                for (const role of ["positive", "neutral", "negative", "info", "warning", "tag"]) {
                    var signal = KanteStyle.ownPalette[role]
                    var least = Math.min(KanteStyle.contrastOf(signal, ground), KanteStyle.contrastOf(signal, card))
                    if (least < 4.5) {
                        found.push(scheme.id + " " + role + " " + least.toFixed(2))
                    }
                }
                for (const ink of [KanteStyle.textColor, KanteStyle.mutedTextColor, KanteStyle.accentTextColor]) {
                    var ratio = KanteStyle.contrastOf(ink, KanteStyle.backgroundColor)
                    if (ratio < 4.5) {
                        found.push(scheme.id + " " + ink + " on the ground " + ratio.toFixed(2))
                    }
                }
            }
            compare(found.slice(0, 12).join("\n"), "")
        }

        // The scheme's accent is a hex one, not one of Kante's names.
        function test_a_scheme_keeps_its_accent_without_a_covers() {
            var t = make({ from: "cover", scheme: "nord", accent: "#88c0d0" })
            var nords = String(Theme.dress(KanteStyle,
                KanteStyle.makePalette(KanteStyle.Brightness.Dark, "#88c0d0", "cool"), "nord").accent)
            compare(worn(), nords, "nothing known yet")
            told(t, "a", "grey")
            wait(100)
            compare(worn(), nords, "grey cover")
            t.app.status = playing("")
            wait(800)
            compare(worn(), nords, "silence")
        }

        function test_a_scheme_is_worn_only_in_its_brightness() {
            var t = make({ scheme: "nord" })
            compare(String(KanteStyle.backgroundColor), "#2e3440")
            t.app.settings = settings({ scheme: "nord", brightness: "light" })
            verify(String(KanteStyle.backgroundColor) !== "#2e3440")
            t.app.settings = settings({ scheme: "a-later-one" })
            verify(String(KanteStyle.backgroundColor) !== "#2e3440")
        }

        function test_the_settings_fill_in_a_scheme() {
            var app = createTemporaryObject(fakeMaker, root, { settings: settings({ style: "own" }) })
            var page = createTemporaryObject(pageMaker, root, { app: app, window: fakeWindow, width: 360, height: 2000 })
            verify(page, pageMaker.errorString())
            wait(50)
            var choice = findChild(page, "themeScheme")
            compare(choice.currentIndex, 0)
            verify(choice.mapToItem(page, choice.width, 0).x <= 360, "narrow")
            choice.activated(1 + Theme.SCHEMES.indexOf(Theme.scheme("catppuccin-latte")))
            var call = app.calls.filter(function (c) { return c.kind === "setSetting" }).pop()
            compare(call.args[0], "theme")
            var theme = JSON.parse(call.args[1])
            compare([theme.style, theme.scheme, theme.brightness, theme.accent].join(), "own,catppuccin-latte,light,#8839ef")

            app.settings = settings(theme)
            compare(choice.currentIndex, 2)
            compare(findChild(page, "themeTone").currentIndex, -1)
            findChild(page, "themeTone").activated(0)
            compare(sets(app).slice(-2).join(" "), 'theme.scheme="" theme.tone="warm"')
        }

        // An ordinary cover on Kante's own colours: the full share, as before.
        function test_an_ordinary_cover_tints_as_before() {
            KanteStyle.preferDark = true
            var cover = Qt.color("#5a4a6a")
            var fill = Theme.cardFill(KanteStyle, KantePalette.light, cover, most)
            compare(String(fill), String(Qt.tint(KanteStyle.cardColor, Qt.alpha(cover, most))))
            KanteStyle.preferDark = false
            KanteStyle.preferLight = true
            var warm = Qt.color("#be8b6b")
            var light = Theme.cardFill(KanteStyle, KantePalette.light, warm, most)
            compare(String(light), String(Qt.tint(KanteStyle.cardColor, Qt.alpha(warm, most))), "Leinen")
            KanteStyle.preferLight = false
        }

        // The desktop's colours: a cover that only helps the text still tints in full.
        function test_the_desktops_styles_still_tint_data() {
            return [{ tag: "Kante Light", kind: KanteStyle.Kind.KanteLight },
                    { tag: "System", kind: KanteStyle.Kind.System }]
        }
        function test_the_desktops_styles_still_tint(data) {
            KanteStyle.kind = data.kind
            var light = KanteStyle.relLum(over(KanteStyle.cardColor, KanteStyle.backgroundColor)) > 0.18
            var cover = Qt.color(light ? "#ffffff" : "#000000")
            var base = over(KanteStyle.cardColor, KanteStyle.backgroundColor)
            var fill = Theme.cardFill(KanteStyle, KantePalette.light, cover, most)
            var seen = over(fill, KanteStyle.backgroundColor)
            var full = String(over(Qt.alpha(cover, most), base))
            // Towards the cover's colour: a white one brightens the card, a black one darkens it.
            var towards = (KanteStyle.relLum(seen) - KanteStyle.relLum(base)) * (light ? 1 : -1)
            KanteStyle.kind = KanteStyle.Kind.Kante
            verify(towards > 0, towards)
            compare(String(fill), full)
        }

        // The page puts the rule to work. The software renderer cannot read a cover's colour, so
        // it is set here.
        function test_the_players_card_takes_the_rule_data() {
            return [{ tag: "dark white", brightness: "dark", cover: "#ffffff" },
                    { tag: "light black", brightness: "light", cover: "#000000" }]
        }
        function test_the_players_card_takes_the_rule(data) {
            var t = make({ brightness: data.brightness, accent: "blue" })
            t.app.status = playing("")
            var page = createTemporaryObject(playerMaker, root, { app: t.app, window: fakeWindow, width: 460, height: 700 })
            verify(page, playerMaker.errorString())
            wait(50)
            page.coverTint = data.cover
            page.coloured = true
            var card = findChild(page, "card")
            var wanted = Theme.cardFill(KanteStyle, KantePalette.light, Qt.color(data.cover), most)
            tryVerify(function () { return String(card.fillColor) === String(wanted) }, 3000, String(card.fillColor))
            var found = []
            misses(data.tag, card.fillColor, found)
            compare(found.join("\n"), "")
        }

        // The card's tint is what was read from the cover (`NowTab` gets the same colour). The
        // software renderer reads one colour from any picture, so the binding is checked.
        function test_the_card_takes_its_tint_from_the_cover() {
            var t = make({})
            var page = createTemporaryObject(playerMaker, root, { app: t.app, window: fakeWindow, width: 460, height: 700 })
            verify(page, playerMaker.errorString())
            wait(50)
            t.app.calls.filter(function (c) { return c.kind === "cover" }).forEach(function (c) {
                t.app.coverReady("al-a", c.args[1], String(Qt.resolvedUrl("theme-red.png")))
            })
            tryCompare(page, "coloured", true)
            var now = findChild(page, "now")
            tryVerify(function () { return String(page.coverTint) === String(now.coverColor) }, 3000,
                      page.coverTint + " is not the cover's " + now.coverColor)
        }

        function test_a_late_look_at_a_cover_is_dropped() {
            var t = make({ from: "cover" })
            told(t, "a", "red")
            // At once: the next song, whose cover fails, before the red one was looked at.
            t.app.status = playing("b")
            told(t, "b", "")
            wait(800)
            compare(worn(), accentFor("violet"))
        }

        property Component fahrzeitMaker: Qt.createComponent(Qt.resolvedUrl("../modes/Fahrzeit.qml"))
        property Component gartenMaker: Qt.createComponent(Qt.resolvedUrl("../modes/Garten.qml"))
        property Component hautMaker: Qt.createComponent(Qt.resolvedUrl("../modes/Haut.qml"))
        property Component ringMaker: Qt.createComponent(Qt.resolvedUrl("../ClockRing.qml"))

        // Colours that tell things apart stay apart, whatever the accent.
        function test_telling_colours_stay_apart() {
            var app = createTemporaryObject(fakeMaker, root, {})
            var given = { app: app, window: fakeWindow, width: 900, height: 700 }
            var haut = createTemporaryObject(hautMaker, root, given)
            var fahrzeit = createTemporaryObject(fahrzeitMaker, root, given)
            var garten = createTemporaryObject(gartenMaker, root, given)
            var ring = createTemporaryObject(ringMaker, root, { hours: [1, 2], width: 200, height: 200 })
            verify(haut && fahrzeit && garten && ring)
            var found = []
            function apart(what, colours) {
                var seen = colours.map(String)
                if (new Set(seen).size !== seen.length) {
                    found.push(what + " " + seen.join(" "))
                }
            }
            for (const brightness of [KanteStyle.Brightness.Dark, KanteStyle.Brightness.Light]) {
                for (const accent of KanteStyle.accentNames) {
                    KanteStyle.ownPalette = KanteStyle.makePalette(brightness, accent, "warm")
                    var at = brightness + " " + accent
                    apart("Haut " + at, haut.bands.map(function (b) { return b.color }))
                    apart("Fahrzeit " + at, [fahrzeit.songColor, fahrzeit.liveColor, fahrzeit.arcColor])
                    apart("Garten " + at, [garten.playingColor, garten.queuedColor])
                    apart("ClockRing " + at, [ring.hourColor, ring.namedColor])
                }
            }
            // The arc lies over the bars, in every other style too.
            KanteStyle.ownPalette = null
            for (const kind of [KanteStyle.Kind.Kante, KanteStyle.Kind.KanteLight, KanteStyle.Kind.System]) {
                for (const light of [false, true]) {
                    KanteStyle.kind = kind
                    KanteStyle.preferDark = !light
                    KanteStyle.preferLight = light
                    apart("Fahrzeit kind " + kind + " " + light,
                          [fahrzeit.songColor, fahrzeit.liveColor, fahrzeit.arcColor])
                }
            }
            KanteStyle.kind = KanteStyle.Kind.Kante
            KanteStyle.preferDark = false
            KanteStyle.preferLight = false
            compare(found.slice(0, 8).join("\n"), "")
        }

        // In Kante's own colours they look as before.
        function test_telling_colours_keep_kantes_look() {
            KanteStyle.preferDark = true
            var app = createTemporaryObject(fakeMaker, root, {})
            var given = { app: app, window: fakeWindow, width: 900, height: 700 }
            var haut = createTemporaryObject(hautMaker, root, given)
            var fahrzeit = createTemporaryObject(fahrzeitMaker, root, given)
            var garten = createTemporaryObject(gartenMaker, root, given)
            var ring = createTemporaryObject(ringMaker, root, { hours: [1, 2], width: 200, height: 200 })
            var same = function (a, b) { compare(String(a), String(b)) }
            same(haut.bands[0].color, KanteStyle.warningColor)
            same(haut.bands[1].color, KanteStyle.accentColor)
            same(haut.bands[2].color, KanteStyle.infoColor)
            same(fahrzeit.liveColor, KanteStyle.accentColor)
            same(garten.playingColor, KanteStyle.focusColor)
            same(garten.queuedColor, KanteStyle.accentColor)
            same(ring.hourColor, KanteStyle.accentColor)
            same(ring.namedColor, KanteStyle.focusColor)
            KanteStyle.preferDark = false
        }
    }
}
