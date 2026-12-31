import QtQuick
import QtTest
import QtQuick.Controls as QQC2

// Milkdrop in the cover's square, the miniplayer and full screen, against the fake app and
// a stand-in for the picture. Its settings card: tst_milkdrop_settings.qml.
Item {
    id: root
    width: 420
    height: 900

    MilkCase {
        name: "Milkdrop"
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../MilkdropDisplay.qml"))
        property Component coverMaker: Qt.createComponent(Qt.resolvedUrl("../CoverDisplay.qml"))
        property Component nowMaker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))
        property Component miniMaker: Qt.createComponent(Qt.resolvedUrl("../MiniPlayer.qml"))

        // As MilkdropDisplay.Role and .Status.
        readonly property int big: 0
        readonly property int mini: 1
        readonly property int preview: 2
        readonly property int full: 3

        property Component fullMaker: Qt.createComponent(Qt.resolvedUrl("../MilkdropFull.qml"))
        property Component asks: Component { SignalSpy { signalName: "fullAsked" } }

        function open(milk, props) {
            var app = createTemporaryObject(fakeMaker, root)
            var all = Object.assign({ app: app, milk: milk, width: 300, height: 300, live: true, songId: "a" }, props || {})
            var display = createTemporaryObject(maker, root, all)
            verify(display, maker.errorString())
            waitForRendering(display)
            return { app: app, display: display, milk: milk }
        }

        function test_the_picture_is_told_the_frame_rate() {
            var o = open(state())
            compare(o.display.rate, 60)
            o.app.settings = JSON.stringify({ "frame-rate": "120" })
            compare(o.display.rate, 120)
        }

        function test_nothing_is_drawn_before_the_word_on_flashing() {
            var milk = state()
            milk.hintSeen = false
            var o = open(milk)
            compare(o.display.stage, null)
            compare(o.app.watchers, 0)
            find(o.display, "milkHint")

            mouseClick(find(o.display, "milkHintDamp"))
            compare(milk.damped, true)
            mouseClick(find(o.display, "milkHintOk"))
            compare(milk.hintSeen, true)
            verify(o.display.stage)
            tryCompare(o.display, "watching", true)
            tryVerify(function () { return !findChild(o.display, "milkHint") })
        }

        function test_a_preview_neither_asks_nor_draws_before() {
            var milk = state()
            milk.hintSeen = false
            var o = open(milk, { role: preview })
            compare(o.display.stage, null)
            compare(findChild(o.display, "milkHint"), null)
            verify(find(o.display, "milkWord").visible)
        }

        function test_samples_and_bars_are_asked_only_while_it_draws() {
            var o = open(state())
            compare(o.app.watchers, 1)
            compare(o.app.count("grid"), 1)
            o.display.live = false
            compare(o.app.watchers, 0)
            o.display.live = true
            compare(o.app.watchers, 1)
            o.display.destroy()
            tryCompare(o.app, "watchers", 0)
        }

        function test_why_there_is_no_picture_data() {
            return [
                { tag: "loading", status: 3, failed: false, says: "lädt|Loading" },
                { tag: "no folder", status: 1, failed: false, says: "Ordner gibt es nicht|folder does not exist" },
                { tag: "empty", status: 2, failed: false, says: "keine Presets|no presets" },
                { tag: "failed", status: 5, failed: true, says: "Kein Preset lädt|No preset loads" },
                { tag: "no Vulkan", status: 6, failed: true, says: "Vulkan" }
            ]
        }
        function test_why_there_is_no_picture(data) {
            var o = open(state())
            o.display.stage.ready = false
            o.display.stage.status = data.status
            o.display.stage.failed = data.failed
            var words = find(o.display, "milkTrouble")
            tryCompare(words, "visible", true)
            verify(new RegExp(data.says).test(words.text), words.text)
            verify(!find(o.display, "milkBar").visible)
        }

        function test_the_bar_is_seen_under_the_pointer_and_with_the_focus() {
            var o = open(state())
            var bar = find(o.display, "milkBar")
            compare(bar.opacity, 0)
            mouseMove(o.display, 150, 150)
            tryCompare(bar, "opacity", 1)
            mouseMove(root, root.width - 1, root.height - 1)
            tryCompare(bar, "opacity", 0)
            find(bar, "milkPrevious").forceActiveFocus(Qt.TabFocusReason)
            tryCompare(bar, "opacity", 1)
        }

        function test_a_black_paused_picture_gives_way_to_the_cover() {
            var o = open(state(), { live: false, art: "al-1" })
            compare(findChild(o.display, "milkCover").item, null)
            o.display.stage.dark = true
            verify(find(o.display, "milkCover").item)
            verify(find(o.display, "milkBar").visible, "the buttons stay")
            o.display.stage.dark = false
            compare(find(o.display, "milkCover").item, null)

            // without a picture to show, the black one stays
            o.display.art = null
            o.display.stage.dark = true
            compare(find(o.display, "milkCover").item, null)
        }

        function test_the_miniplayers_buttons_fit_its_cover() {
            var o = open(state(), { role: mini, width: 96, height: 96 })
            var bar = find(o.display, "milkBar")
            // Only what fits: the others stay in the big window.
            compare(find(bar, "milkPrevious").visible, false)
            compare(find(bar, "milkFavorite").visible, false)
            compare(find(bar, "milkName").visible, false)
            if (find(bar, "milkNext").iconMissing) {
                // Without an icon theme (Fusion here) every button shows its words instead.
                skip("no icon theme in this style")
            }
            waitForRendering(o.display)
            tryVerify(function () { return Math.abs(2 * bar.x + bar.width - o.display.width) <= 1 })
            var names = ["milkNext", "milkHold"]
            names.forEach(function (name) {
                var button = find(bar, name)
                var at = button.mapToItem(o.display, 0, 0)
                verify(button.visible, name)
                verify(at.x >= 0 && at.x + button.width <= o.display.width, name + " across " + at.x)
                verify(at.y >= 0 && at.y + button.height <= o.display.height, name + " down " + at.y)
            })
        }

        // The reason why the star does nothing is in its tip: the keyboard must get it too.
        function test_the_keyboard_reads_why_the_star_does_nothing() {
            var milk = state()
            milk.favorites = "[broken"
            var o = open(milk)
            var star = find(find(o.display, "milkBar"), "milkFavorite")
            tryCompare(star, "enabled", true)
            star.forceActiveFocus(Qt.TabFocusReason)
            verify(star.unreadable && star.visualFocus)
            tryCompare(star.QQC2.ToolTip, "visible", true)
        }

        function test_an_entry_that_is_no_text_stays_in_the_list() {
            var milk = state()
            milk.favorites = '["3a05277e5f4f85a7",5]'
            var o = open(milk)
            tryVerify(function () { return milk.fingerprint !== "" })
            milk.toggleFavorite()
            compare(milk.favoriteList, ["3a05277e5f4f85a7", 5, milk.fingerprint])
        }

        function test_every_button_works_by_key_and_is_named() {
            var o = open(state())
            var bar = find(o.display, "milkBar")
            var names = ["milkPrevious", "milkNext", "milkHold", "milkFavorite"]
            names.forEach(function (name) {
                verify(find(bar, name).Accessible.name !== "", name)
            })
            find(bar, "milkPrevious").forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            tryCompare(o.display.stage, "asked", ["previous"])
            keyClick(Qt.Key_Tab)
            verify(find(bar, "milkNext").activeFocus)
            keyClick(Qt.Key_Space)
            tryCompare(o.display.stage, "asked", ["previous", "next"])
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Return)
            tryCompare(o.milk, "held", true)
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Return)
            tryCompare(o.milk, "favorite", true)
            compare(o.milk.favoriteList, [o.display.stage.fingerprint])
            keyClick(Qt.Key_Return)
            tryCompare(o.milk, "favorite", false)
            compare(find(bar, "milkName").text, o.display.stage.presetName)
        }

        // Kept by content: the same preset in another folder is the favorite it was.
        function test_a_favorite_is_the_content_not_the_path() {
            var o = open(state())
            o.milk.toggleFavorite()
            compare(o.milk.favoriteList, ["print of first.milk"])
            o.milk.chosenFolder = "/q"
            o.display.stage.preset = "/q/other/first.milk"
            tryCompare(o.milk, "favorite", true)
        }

        function test_a_list_that_cannot_be_read_is_not_written_over_data() {
            return [{ tag: "cut", text: "[\"a" }, { tag: "no list", text: "{}" }, { tag: "word", text: "x" }]
        }
        function test_a_list_that_cannot_be_read_is_not_written_over(data) {
            var milk = state()
            milk.favorites = data.text
            var o = open(milk)
            compare(o.milk.favorite, false)
            o.milk.toggleFavorite()
            compare(o.milk.favorites, data.text)
        }

        function press(star, how) {
            if (how === "click") {
                mouseClick(star)
                return
            }
            star.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
        }

        function test_the_star_shows_what_is_kept_data() {
            return [{ tag: "click" }, { tag: "space" }]
        }
        function test_the_star_shows_what_is_kept(data) {
            var o = open(state())
            var star = find(o.display, "milkFavorite")
            star.forceActiveFocus(Qt.TabFocusReason)
            waitForRendering(o.display)
            press(star, data.tag)
            tryCompare(o.milk, "favorite", true)
            compare(star.checked, true)
            // gone by another way, e.g. the other window
            o.milk.favorites = "[]"
            compare(star.checked, false)
            press(star, data.tag)
            compare(star.checked, true)
        }

        function test_the_star_says_why_it_cannot_keep_data() {
            return [{ tag: "click" }, { tag: "space" }]
        }
        function test_the_star_says_why_it_cannot_keep(data) {
            var milk = state()
            milk.favorites = "[\"a"
            var o = open(milk)
            var star = find(o.display, "milkFavorite")
            star.forceActiveFocus(Qt.TabFocusReason)
            waitForRendering(o.display)
            press(star, data.tag)
            compare(star.checked, false)
            compare(star.icon.name, "non-starred-symbolic")
            compare(milk.favorites, "[\"a")
            verify(/window\.conf/.test(star.text), star.text)
            verify(/nicht lesen|cannot read/.test(star.text), star.text)
        }

        function test_without_a_fingerprint_the_star_cannot_be_pressed() {
            var o = open(state())
            var star = find(o.display, "milkFavorite")
            compare(star.enabled, true)
            o.display.stage.fingerprint = ""
            tryCompare(star, "enabled", false)
        }

        function test_only_favorites_without_one_here_says_so() {
            var o = open(state())
            var word = findChild(o.display, "milkNoFavorite")
            verify(word, "the word")
            compare(word.visible, false)
            o.display.stage.noFavorite = true
            compare(word.visible, true)
            verify(/Favorit|favourite/i.test(word.text), word.text)
            compare(word.textFormat, Text.PlainText)
            // above the bar, away from what names the visualizer at the top
            waitForRendering(o.display)
            var bar = find(o.display, "milkBar")
            verify(word.y > o.display.height / 2, "at " + word.y)
            verify(word.y + word.height <= bar.y, word.y + word.height + " under the bar at " + bar.y)
        }

        function test_the_miniplayers_picture_stays_free() {
            var o = open(state(), { role: mini, width: 96, height: 96 })
            o.display.stage.noFavorite = true
            compare(findChild(o.display, "milkNoFavorite").visible, false)
        }

        function test_both_windows_show_one_preset() {
            var milk = state()
            var a = open(milk)
            var b = open(milk, { role: mini, width: 96, height: 96 })
            compare(a.display.follow, "")
            compare(b.display.stage.preset, a.display.stage.preset)

            // the miniplayer's buttons ask the big window's, which chooses
            milk.ask("next")
            compare(a.display.stage.asked, ["next"])
            compare(b.display.stage.asked, [])
            tryCompare(b.display.stage, "preset", "/p/next1.milk")

            // the big one gone, the other goes on with the same and chooses from there
            a.display.visible = false
            tryCompare(b.display, "follow", "")
            compare(b.display.stage.preset, "/p/next1.milk")
            milk.ask("previous")
            compare(b.display.stage.asked, ["previous"])
            compare(milk.preset, "/p/previous1.milk")

            // back again, it first takes up what the other shows
            a.display.visible = true
            tryCompare(a.display.stage, "preset", "/p/previous1.milk")
            tryCompare(a.display, "follow", "")
            compare(milk.preset, "/p/previous1.milk")

            a.display.destroy()
            tryCompare(b.display, "follow", "")
            compare(b.display.stage.preset, "/p/previous1.milk")
        }

        // Minimized under Wayland: the window says it is there, but gets no frames.
        function test_a_window_that_is_not_drawn_does_not_lead() {
            var milk = state()
            var a = open(milk)
            var b = open(milk, { role: mini, width: 96, height: 96 })
            a.display.stage.exposed = false
            tryCompare(b.display, "follow", "")
            milk.ask("next")
            compare(a.display.stage.asked, [])
            compare(b.display.stage.asked, ["next"])

            // nobody drawn: the wish is not kept anywhere
            b.display.stage.exposed = false
            milk.ask("next")
            compare(a.display.stage.asked, [])
            compare(b.display.stage.asked, ["next"])
        }

        function test_a_preset_of_the_old_folder_does_not_come_back() {
            var milk = state()
            var o = open(milk)
            tryCompare(milk, "preset", "/p/first.milk")
            milk.chosenFolder = "/q"
            wait(50)
            compare(milk.preset, "")
            o.display.stage.preset = "/q/one.milk"
            tryCompare(milk, "preset", "/q/one.milk")
        }

        function test_a_kept_preset_that_is_gone_gives_way() {
            var milk = state()
            milk.preset = "/p/gone.milk"
            var o = open(milk)
            tryCompare(milk, "preset", "/p/first.milk")
            compare(o.display.follow, "")
        }

        function test_words_on_why_do_not_lie_on_an_old_picture() {
            var o = open(state())
            var picture = find(o.display, "milkPicture")
            compare(picture.opacity, 1)
            o.display.stage.status = 2
            compare(picture.opacity, 0)
            verify(o.display.stage.visible, "still asked to draw")
        }

        function test_the_miniplayer_shows_it_where_the_window_does() {
            var milk = state()
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({
                song: { id: "a", title: "T", artist: "A", duration: 200 }, position: 5, length: 200, paused: false }) })
            var card = createTemporaryObject(miniMaker, root, { app: app, milk: milk, width: 300, height: 400 })
            verify(card, miniMaker.errorString())
            milk.visual = "night"
            tryVerify(function () { return !findChild(card, "milkdropDisplay") })
            verify(find(card, "cover").visible)
            milk.visual = "milkdrop"
            var shown = find(card, "milkdropDisplay")
            compare(milk.mini, shown)
            verify(!find(card, "cover").visible)
            verify(!find(shown, "milkName").visible)

        }

        function onAir(state, title, cover) {
            return JSON.stringify({ song: null, position: 5, length: null, paused: state === "paused",
                onAir: { id: "r", name: "Funk", cover: cover || null, homePage: null, state: state, title: title || "",
                         song: null, why: "" } })
        }

        function test_the_miniplayer_shows_it_on_a_station_data() {
            return [
                { tag: "playing", state: "playing", live: true },
                { tag: "connecting", state: "connecting", live: false },
                { tag: "buffering", state: "buffering", live: false },
                { tag: "retrying", state: "retrying", live: false },
                { tag: "paused", state: "paused", live: false },
                { tag: "failed", state: "failed", live: false }
            ]
        }
        function test_the_miniplayer_shows_it_on_a_station(data) {
            var milk = state({ visual: "milkdrop" })
            var app = createTemporaryObject(fakeMaker, root, { status: onAir(data.state, "Ada - Eins") })
            var card = createTemporaryObject(miniMaker, root, { app: app, milk: milk, width: 300, height: 400 })
            verify(card, miniMaker.errorString())
            var shown = find(card, "milkdropDisplay")
            compare(shown.stage.live, data.live)
            compare(shown.stage.title, "Ada - Eins")
            compare(app.count("grid"), 0)

            // at rest on a black picture: the station's sign, it has no picture of its own
            shown.stage.dark = true
            var black = find(shown, "milkCover")
            compare(!!black.item, true)
            compare(find(black.item, "coverNote").source.toString(), "radio")
        }

        function test_now_shows_it_on_a_station() {
            var milk = state({ visual: "milkdrop" })
            var app = createTemporaryObject(fakeMaker, root, { status: onAir("playing") })
            var now = createTemporaryObject(nowMaker, root, { app: app, milk: milk, visual: "milkdrop",
                                                             width: 420, height: 780 })
            verify(now, nowMaker.errorString())
            waitForRendering(now)
            var turn = find(now, "read")
            verify(turn.enabled, "cover and Milkdrop can be turned")
            compare(findChild(now, "milkdropDisplay"), null)
            turn.clicked()
            var shown = find(now, "milkdropDisplay")
            verify(shown.stage.live)
            verify(find(now, "visualName").visible, "another one can be chosen here")
            app.status = onAir("playing", "Ada - Zwei")
            compare(shown.stage.title, "Ada - Zwei")
            verify(find(now, "airState").visible)
            // at rest on a black picture: the station's own
            app.status = onAir("playing", "Ada - Zwei", { id: "c" })
            shown.stage.dark = true
            compare(find(shown, "milkCover").item.art.id, "c")
            // another can be chosen here, and the words say so
            shown.stage.failed = true
            compare(shown.trouble.indexOf("Vulkan") > 0, true)
            verify(/visualizer/i.test(shown.trouble), shown.trouble)
            turn.clicked()
            tryVerify(function () { return !findChild(now, "milkdropDisplay") })
            verify(find(now, "cover").visible)

            // another visualizer is shown on a station too
            now.visual = "night"
            verify(turn.enabled)
            turn.clicked()
            find(now, "nightDisplay")
        }

        function test_the_word_on_flashing_fits_a_small_square() {
            var milk = state()
            milk.hintSeen = false
            var o = open(milk, { width: 120, height: 120 })
            var card = find(o.display, "milkHint")
            waitForRendering(card)
            var at = card.mapToItem(o.display, Qt.rect(0, 0, card.width, card.height))
            verify(at.x >= 0 && at.y >= 0 && at.right <= 120 && at.bottom <= 120, "card at " + at)
            var word = find(card, "milkHintDamp").parent
            verify(word.implicitWidth <= word.width + 1, word.implicitWidth + " in " + word.width)
        }

        function test_the_cover_chooses_it_like_any_visualizer() {
            var milk = state()
            var app = createTemporaryObject(fakeMaker, root)
            var square = createTemporaryObject(coverMaker, root, {
                app: app, milk: milk, chosen: "milkdrop", width: 320, height: 320 })
            verify(square, coverMaker.errorString())
            verify(square.picture)
            compare(milk.big, find(square, "milkdropDisplay"))
            compare(find(square, "visualName").text, "Milkdrop")
        }

        property Component windowMaker: Component { Window { width: 200; height: 200; visible: true } }

        // Only what shares a window with the chooser keeps still.
        function test_only_the_preview_of_the_choosers_window_is_mute() {
            var milk = state()
            var app = createTemporaryObject(fakeMaker, root)
            var square = createTemporaryObject(coverMaker, root, {
                app: app, milk: milk, chosen: "milkdrop", live: true, songId: "a", width: 320, height: 320 })
            verify(square, coverMaker.errorString())
            var other = createTemporaryObject(windowMaker, root)
            var small = createTemporaryObject(maker, other.contentItem, {
                app: app, milk: milk, role: mini, live: true, songId: "a", width: 96, height: 96 })
            verify(small, maker.errorString())
            var big = find(square, "milkdropDisplay")
            mouseClick(find(square, "visualName"))
            var choice = findChild(square, "visualChoice")
            tryCompare(choice, "opened", true)
            var preview = null
            tryVerify(function () {
                preview = findChild(choice.contentItem, "milkdropDisplay")
                return preview !== null
            })
            compare(milk.leader, big)
            compare(big.stage.mute, false)
            compare(preview.stage.mute, true)
            compare(small.stage.mute, false)
            choice.close()
        }

        function onSong() {
            return JSON.stringify({ song: { id: "a", title: "T", artist: "A", duration: 200 }, position: 5, length: 200,
                                    paused: false })
        }
        function test_the_picture_stays_from_song_to_station_and_back_data() {
            return [{ tag: "now", maker: nowMaker }, { tag: "miniplayer", maker: miniMaker }]
        }
        // Made anew it would start over, with a stall.
        function test_the_picture_stays_from_song_to_station_and_back(data) {
            var milk = state({ visual: "milkdrop" })
            var app = createTemporaryObject(fakeMaker, root, { status: onSong() })
            var page = createTemporaryObject(data.maker, root, Object.assign({ app: app, milk: milk, width: 420,
                height: 780 }, data.tag === "now" ? { visual: "milkdrop", face: 2 } : {}))
            verify(page, data.maker.errorString())
            var shown = find(page, "milkdropDisplay")
            shown.objectName = "milkdropDisplay"
            var made = 0
            shown.Component.destruction.connect(function () { made++ })
            app.status = onAir("playing")
            wait(50)
            compare(made, 0, "made anew for the station")
            app.status = onSong()
            wait(50)
            compare(made, 0, "made anew for the song")
        }

        function asked(milk) {
            return createTemporaryObject(asks, root, { target: milk })
        }

        function test_the_big_picture_asks_for_full_screen() {
            var milk = state()
            var spy = asked(milk)
            var o = open(milk)
            mouseClick(find(o.display, "milkFull"))
            compare(spy.count, 1)
            mouseDoubleClickSequence(o.display, 150, 100)
            compare(spy.count, 2)
            // two quick clicks on a button are not one on the picture
            mouseDoubleClickSequence(find(o.display, "milkNext"))
            compare(spy.count, 2)
        }

        function test_only_the_big_picture_asks_for_full_screen_data() {
            return [{ tag: "mini", role: mini }, { tag: "preview", role: preview }]
        }
        function test_only_the_big_picture_asks_for_full_screen(data) {
            var milk = state()
            var spy = asked(milk)
            var o = open(milk, { role: data.role })
            verify(!find(o.display, "milkFull").visible)
            mouseDoubleClickSequence(o.display, 150, 100)
            compare(spy.count, 0)
        }

        function test_full_screen_leads_and_the_others_follow() {
            var milk = state()
            var a = open(milk)
            var b = open(milk, { role: full })
            compare(milk.leader, b.display)
            tryCompare(b.display, "follow", "")
            compare(b.display.stage.preset, a.display.stage.preset)
            milk.ask("next")
            compare(b.display.stage.asked, ["next"])
            compare(a.display.stage.asked, [])
            tryCompare(a.display.stage, "preset", "/p/next1.milk")
            b.display.destroy()
            tryCompare(a.display, "follow", "")
            compare(milk.leader, a.display)
        }

        function screen(props) {
            var milk = state()
            var app = createTemporaryObject(fakeMaker, root, { status: onSong() })
            var view = createTemporaryObject(fullMaker, root, Object.assign(
                { app: app, milk: milk, width: 400, height: 300, restMs: 60, titleMs: 250 }, props || {}))
            verify(view, fullMaker.errorString())
            view.forceActiveFocus()
            waitForRendering(view)
            return { app: app, view: view, milk: milk, spy: asked(milk) }
        }

        function test_full_screen_shows_only_the_picture_at_rest() {
            var t = screen()
            var title = find(t.view, "fullTitle")
            var keys = find(t.view, "fullKeys")
            tryCompare(keys, "visible", false)
            tryCompare(title, "visible", false)
            compare(find(t.view, "fullPointer").cursorShape, Qt.BlankCursor)

            mouseMove(t.view, 20, 100)
            mouseMove(t.view, 60, 110)
            tryCompare(keys, "visible", true)
            tryCompare(title, "visible", true)
            compare(find(t.view, "fullPointer").cursorShape, Qt.ArrowCursor)
            tryCompare(keys, "visible", false)

            keyClick(Qt.Key_Shift)
            tryCompare(keys, "visible", true)
        }

        function test_full_screen_names_a_new_song_or_title() {
            var t = screen()
            var title = find(t.view, "fullTitle")
            tryCompare(title, "visible", false)
            t.app.status = JSON.stringify({ song: { id: "b", title: "Next", artist: "B", duration: 9 }, position: 0,
                                            length: 9, paused: false })
            tryCompare(title, "visible", true)
            compare(find(t.view, "fullName").text, "Next")
            // the title alone: no buttons over the picture
            verify(!find(t.view, "fullKeys").visible)
            tryCompare(title, "visible", false)
            t.app.status = onAir("playing", "Ada - Eins")
            tryCompare(title, "visible", true)
            compare(find(t.view, "fullName").text, "Ada - Eins")
        }

        function test_full_screen_is_left_by_key_and_double_click_data() {
            return [{ tag: "escape", key: Qt.Key_Escape }, { tag: "F11", key: Qt.Key_F11 }, { tag: "double", key: 0 }]
        }
        function test_full_screen_is_left_by_key_and_double_click(data) {
            var t = screen()
            if (data.key) {
                keyClick(data.key)
            } else {
                mouseDoubleClickSequence(t.view, 200, 120)
            }
            compare(t.spy.count, 1)
        }

        // WCAG's relative luminance and contrast.
        function luminance(c) {
            function part(v) {
                return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)
            }
            return 0.2126 * part(c.r) + 0.7152 * part(c.g) + 0.0722 * part(c.b)
        }
        function contrast(a, b) {
            var high = Math.max(luminance(a), luminance(b)), low = Math.min(luminance(a), luminance(b))
            return (high + 0.05) / (low + 0.05)
        }

        function test_full_screen_says_readably_why_there_is_no_picture_data() {
            return [{ tag: "loading", status: 3, failed: false }, { tag: "failed", status: 5, failed: true },
                    { tag: "no Vulkan", status: 6, failed: true }]
        }
        function test_full_screen_says_readably_why_there_is_no_picture(data) {
            var t = screen()
            var display = find(t.view, "milkdropDisplay")
            display.stage.ready = false
            display.stage.status = data.status
            display.stage.failed = data.failed
            var words = find(display, "milkTrouble")
            tryCompare(words, "visible", true)
            var ground = find(display, "milkTroubleGround")
            verify(ground.visible)
            compare(ground.color.a, 1)
            compare(words.color.a, 1)
            // light on dark in every theme
            verify(luminance(ground.color) < 0.05, ground.color)
            verify(contrast(words.color, ground.color) >= 7, words.color + " on " + ground.color)
        }

        // 3: a button that was clicked must not keep the keys once it is gone
        function test_space_pauses_after_the_buttons_are_gone() {
            var t = screen({ restMs: 300 })
            // shortcuts are heard by the active window only
            t.view.Window.window.requestActivate()
            tryCompare(t.view.Window, "active", true)
            mouseMove(t.view, 20, 100)
            mouseMove(t.view, 60, 110)
            var keys = find(t.view, "fullKeys")
            tryCompare(keys, "visible", true)
            waitForRendering(t.view)
            mouseClick(find(keys, "skip"))
            compare(t.app.count("skip"), 1)
            tryCompare(keys, "visible", false)
            keyClick(Qt.Key_Space)
            compare([t.app.count("skip"), t.app.count("pause")], [1, 1])
            tryCompare(keys, "visible", true)
        }

        // Used without a move of the mouse, the buttons must not leave from under it.
        function test_the_buttons_stay_while_they_are_used_data() {
            return [{ tag: "clicks" }, { tag: "Space", key: Qt.Key_Space }, { tag: "Return", key: Qt.Key_Return },
                    { tag: "Tab", key: Qt.Key_Tab }]
        }
        function test_the_buttons_stay_while_they_are_used(data) {
            var t = screen({ restMs: 400 })
            t.view.Window.window.requestActivate()
            tryCompare(t.view.Window, "active", true)
            mouseMove(t.view, 20, 100)
            mouseMove(t.view, 60, 110)
            var keys = find(t.view, "fullKeys")
            tryCompare(keys, "visible", true)
            waitForRendering(t.view)
            var next = find(keys, "milkNext")
            if (data.key) {
                // as a keyboard comes to it
                next.forceActiveFocus(Qt.TabFocusReason)
                keyClick(Qt.Key_Shift)
            } else {
                mouseClick(next)
            }
            for (var i = 0; i < 6; i++) {
                wait(150)
                verify(keys.shown && keys.visible, "gone after " + i)
                if (data.key) {
                    keyClick(data.key)
                } else {
                    mouseClick(next)
                }
            }
            compare(t.spy.count, 0)
            compare(t.app.count("pause"), 0)
            // every one of them arrived
            var stage = find(t.view, "milkdropDisplay").stage
            if (data.key !== Qt.Key_Tab) {
                // Return lets go a moment after it pressed
                tryVerify(function () { return stage.asked.length === (data.key ? 6 : 7) })
            }
            // and they still rest afterwards
            tryCompare(keys, "visible", false)
        }

        // Beside the buttons too: a miss is no wish to leave.
        function test_a_double_click_on_the_bar_stays() {
            var t = screen({ restMs: 60000 })
            mouseMove(t.view, 20, 100)
            mouseMove(t.view, 60, 110)
            var keys = find(t.view, "fullKeys")
            tryCompare(keys, "visible", true)
            waitForRendering(t.view)
            for (var x = 2; x < keys.width; x += 6) {
                mouseDoubleClickSequence(keys, x, 2)
            }
            compare(t.spy.count, 0)
        }

        function test_full_screen_has_the_transport_and_the_presets() {
            var t = screen({ restMs: 60000 })
            mouseMove(t.view, 20, 100)
            mouseMove(t.view, 60, 110)
            var keys = find(t.view, "fullKeys")
            tryCompare(keys, "visible", true)
            waitForRendering(t.view)
            mouseClick(find(keys, "play"))
            mouseClick(find(keys, "skip"))
            mouseClick(find(keys, "back"))
            compare([t.app.count("pause"), t.app.count("skip"), t.app.count("back")], [1, 1, 1])
            keyClick(Qt.Key_Right, Qt.ControlModifier)
            compare(t.app.count("skip"), 2)
            var display = find(t.view, "milkdropDisplay")
            mouseClick(find(keys, "milkNext"))
            compare(display.stage.asked, ["next"])
            find(keys, "milkPrevious")
            find(keys, "milkHold")
            find(keys, "milkFavorite")
            mouseClick(find(keys, "milkFull"))
            compare(t.spy.count, 1)
            // one bar, not the picture's own too
            verify(!find(display, "milkBar").visible)
        }
    }
}
