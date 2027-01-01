import QtQuick
import QtTest
import "../lang.js" as Lang

// The booklet of a song: its rows, where a tap leads, and that it is only beside the player.
Item {
    id: root
    width: 1100
    height: 760

    QtObject {
        id: fakeWindow
        property var modes: [{ id: "jetzt", de: "Jetzt", en: "Now" }]
        function openMode(id) {}
    }

    TestCase {
        name: "Booklet"
        when: windowShown

        readonly property int narrow: 460
        readonly property var song: {
            "id": "s-1", "title": "Night Drive", "artist": "Ada Quill", "album": "Neon", "albumId": "al-1",
            "year": 2019, "genre": "Synthwave", "genres": ["Synthwave", "Electronic"],
            "artists": [{ id: "ar-1", name: "Ada Quill" }, { id: "ar-9", name: "Bo Vale" }],
            "albumArtists": [{ id: "ar-1", name: "Ada Quill" }],
            "contributors": [
                { role: "producer", subRole: null, id: "ar-5", name: "Cy Moss" },
                { role: "performer", subRole: "synth", id: "ar-1", name: "Ada Quill" },
                { role: "foley", subRole: null, id: "", name: "Di Noise" }
            ]
        }

        readonly property var heard: {
            "id": "s-1", "title": "Night Drive",
            "file": { format: "flac", bitrate: 900, rate: 44100, depth: 16, channels: 2 },
            "loudness": { trackGain: -7.3, trackPeak: 0.98, albumGain: null, albumPeak: null }
        }

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component bookletMaker: Qt.createComponent(Qt.resolvedUrl("../Booklet.qml"))
        property Component pagesMaker: Qt.createComponent(Qt.resolvedUrl("../TabPages.qml"))
        property Component playerMaker: Qt.createComponent(Qt.resolvedUrl("../PlayerPage.qml"))

        function booklet(data) {
            var app = createTemporaryObject(fakeMaker, root)
            var view = createTemporaryObject(bookletMaker, root, { app: app, song: data, width: 600, height: 700 })
            verify(view, bookletMaker.errorString())
            return view
        }
        function child(view, name) {
            var item = findChild(view, name)
            verify(item, name)
            return item
        }

        function test_the_rows_show_what_the_song_has() {
            var view = booklet(song)
            compare(child(view, "title").text, "Night Drive")
            child(view, "row artists")
            child(view, "row album")
            child(view, "row albumArtists")
            child(view, "row role producer")
            child(view, "row role performer")
            child(view, "row year")
            child(view, "row genres")
            child(view, "link artist ar-9")
            compare(child(view, "link artist ar-1").text, "Ada Quill")
        }

        function test_work_and_movement_are_rows() {
            var view = booklet({ id: "s", title: "T", works: ["Fifth <b>x</b>"],
                movements: [{ name: "Andante", number: 2, count: 4 }] })
            var work = findChild(child(view, "row works"), "link  ")
            compare(work.text, "Fifth <b>x</b>")
            compare(work.textFormat, Text.PlainText)
            verify(!work.enabled)
            compare(findChild(child(view, "row movements"), "link  ").text, "2/4 · Andante")
            var bare = booklet({ id: "s", title: "T", movements: [{ name: "", number: 3, count: null }, { name: "Coda", number: null, count: null }] })
            var texts = [findChild(child(bare, "row movements"), "link  ").text]
            compare(texts, ["3"])
            compare(findChild(bare, "row works"), null)
        }

        function test_the_instrument_stands_after_the_name() {
            var view = booklet(song)
            var performer = child(view, "row role performer")
            compare(findChild(performer, "link artist ar-1").text, "Ada Quill (synth)")
        }

        function test_an_unknown_role_is_shown_as_sent_and_without_id_is_no_link() {
            var view = booklet(song)
            var foley = child(view, "row role foley")
            var who = findChild(foley, "link  ")
            verify(who)
            verify(!who.enabled)
        }

        function test_what_is_empty_is_not_shown() {
            var view = booklet({ id: "s", title: "Bare", artist: "Ada" })
            compare(child(view, "title").text, "Bare")
            compare(findChild(view, "row artists"), null)
            compare(findChild(view, "row year"), null)
            compare(findChild(view, "row genres"), null)
        }

        function test_a_single_genre_is_shown_when_the_server_sends_no_list() {
            var view = booklet({ id: "s", title: "T", genre: "Pop" })
            verify(child(view, "row genres"))
        }

        function soundBooklet(data, status, settings) {
            var app = createTemporaryObject(fakeMaker, root, {
                status: JSON.stringify(status || {}), settings: JSON.stringify(settings || {}) })
            var view = createTemporaryObject(bookletMaker, root, { app: app, song: data, width: 600, height: 700 })
            verify(view, bookletMaker.errorString())
            return view
        }
        function stepText(view, key) {
            var step = findChild(view, "step " + key)
            return step ? findChild(step, "text").text : null
        }

        function test_the_sound_path_shows_the_file_and_the_loudness() {
            var view = soundBooklet(heard)
            var file = stepText(view, "file")
            verify(file.indexOf("FLAC") >= 0, file)
            verify(file.indexOf("16 bit / 44") >= 0, file)
            verify(file.indexOf("kHz") >= 0, file)
            verify(file.indexOf("900 kbit/s") >= 0, file)
            var loud = stepText(view, "loudness")
            verify(loud.indexOf("7") >= 0 && loud.indexOf("dB") >= 0, loud)
            verify(loud.indexOf("Album") < 0, "the unknown album values are hidden: " + loud)
        }

        function test_unknown_file_values_are_hidden() {
            var view = soundBooklet({ id: "s", title: "T", file: { format: "mp3", bitrate: null, rate: null, depth: null, channels: null }, loudness: null })
            compare(stepText(view, "file"), "MP3")
            compare(stepText(view, "loudness"), null)
            var bare = soundBooklet({ id: "s", title: "T", file: { format: null, bitrate: null, rate: null, depth: null, channels: null }, loudness: null })
            compare(findChild(bare, "step file"), null)
            verify(!child(bare, "soundPath").visible)
        }

        function test_only_the_song_playing_has_the_steps_of_the_player() {
            var settings = { output: { volume: 0.5, device: "alsa:null" }, loudness: "track",
                dsp: { eq: { enabled: true }, limiter: { enabled: true } } }
            var other = soundBooklet(heard, { song: { id: "s-2" } }, settings)
            compare(findChild(other, "step klang"), null)
            compare(findChild(other, "step out"), null)
            verify(findChild(other, "step file"))

            var view = soundBooklet(heard, { song: { id: "s-1" }, layout: "surround51" }, settings)
            var klang = stepText(view, "klang")
            verify(klang.indexOf("Equalizer") >= 0, klang)
            verify(klang.indexOf("Limiter") >= 0, klang)
            verify(klang.indexOf("Upmix 5.1") >= 0, klang)
            verify(klang.indexOf("50 %") >= 0, klang)
            var out = stepText(view, "out")
            verify(out.indexOf("5.1") >= 0 && out.indexOf("alsa:null") >= 0, out)
        }

        function test_the_output_says_whether_the_card_is_alone_and_at_what_rate() {
            var open = { sharing: "exclusive", rate: 44100, format: "i32" }
            var alone = soundBooklet(heard, { song: { id: "s-1" }, output: open }, {})
            var out = stepText(alone, "out")
            verify(out.indexOf(Lang.t("exklusiv, 44,1 kHz", "exclusive, 44.1 kHz")) >= 0, out)

            var shared = soundBooklet(heard, { song: { id: "s-1" }, output: { sharing: "shared", rate: 48000 } }, {})
            out = stepText(shared, "out")
            verify(out.indexOf(Lang.t("geteilt, 48 kHz", "shared, 48 kHz")) >= 0, out)
        }

        // The card at the song's own rate, or converted to another.
        function test_the_output_says_whether_the_song_is_converted_data() {
            return [ { tag: "followed", sharing: "exclusive", rate: 96000,
                       says: Lang.t("exklusiv, 96 kHz, 32 Bit, wie die Datei", "exclusive, 96 kHz, 32-bit, as the file") },
                     { tag: "fixed", sharing: "exclusive", rate: 48000,
                       says: Lang.t("exklusiv, 48 kHz, 32 Bit, umgerechnet von 96 kHz", "exclusive, 48 kHz, 32-bit, converted from 96 kHz") },
                     { tag: "shared converted", sharing: "shared", rate: 48000,
                       says: Lang.t("geteilt, 48 kHz, umgerechnet von 96 kHz", "shared, 48 kHz, converted from 96 kHz") },
                     { tag: "shared alike", sharing: "shared", rate: 96000,
                       says: Lang.t("geteilt, 96 kHz", "shared, 96 kHz") } ]
        }
        function test_the_output_says_whether_the_song_is_converted(data) {
            var song = { id: "s-1", title: "x", file: { format: "flac", rate: 96000 } }
            var view = soundBooklet(song, { song: { id: "s-1" },
                                            output: { sharing: data.sharing, rate: data.rate, format: "i32" } }, {})
            var out = stepText(view, "out")
            verify(out.endsWith(data.says), out)
        }

        // A stand-in plays: its name and its rate, not the chosen card's.
        function test_a_stand_in_device_is_named_as_what_plays() {
            var settings = { output: { device: "alsa:front:CARD=USB,DEV=0" } }
            var view = soundBooklet(heard, { song: { id: "s-1" }, output:
                { id: "alsa:default", held: "fallback", sharing: "shared", rate: 48000, format: "f32" } }, settings)
            var out = stepText(view, "out")
            verify(out.indexOf(Lang.t("Standardgerät · geteilt, 48 kHz", "Default device · shared, 48 kHz")) >= 0, out)
            verify(out.indexOf("CARD=USB") < 0, out)
        }

        function test_a_card_alone_says_its_samples() {
            var view = soundBooklet(heard, { song: { id: "s-1" }, output:
                { id: "alsa:null", held: "asked", sharing: "exclusive", rate: 96000, format: "i24" } }, {})
            var out = stepText(view, "out")
            verify(out.indexOf(Lang.t("exklusiv, 96 kHz, 24 Bit", "exclusive, 96 kHz, 24-bit")) >= 0, out)
        }

        // The engine upmixes by the output layout, not by dsp.upmix.layout.
        function test_upmix_follows_the_output_layout() {
            var wide = soundBooklet(heard, { song: { id: "s-1" }, layout: "surround51" }, {})
            verify(stepText(wide, "klang").indexOf("Upmix 5.1") >= 0)
            var stereo = soundBooklet(heard, { song: { id: "s-1" }, layout: "stereo" },
                { dsp: { upmix: { layout: "surround51" } } })
            var text = stepText(stereo, "klang")
            verify(text === null || text.indexOf("Upmix") < 0, text)
        }

        // A song is flat: headphone hearing acts on placed sources only.
        function test_headphones_are_not_listed_for_a_song() {
            var view = soundBooklet(heard, { song: { id: "s-1" }, binaural: true },
                { dsp: { hearing: "headphones", eq: { enabled: true } } })
            var text = stepText(view, "klang")
            verify(text.indexOf("binaural") < 0 && text.indexOf("HRTF") < 0, text)
        }

        function test_the_other_gain_levels_when_the_chosen_one_is_missing() {
            var song = { id: "s-1", title: "T", loudness: { trackGain: null, albumGain: -6.2, trackPeak: null, albumPeak: null } }
            var view = soundBooklet(song, { song: { id: "s-1" } }, { loudness: "track" })
            var text = stepText(view, "klang")
            verify(text.indexOf("Album") === 0 && text.indexOf("6,2") + text.indexOf("6.2") > -2, text)
            var none = soundBooklet(song, { song: { id: "s-1" } }, { loudness: "off" })
            verify(stepText(none, "klang") === null)
        }

        function test_smart_names_a_number_only_where_it_cannot_be_another_data() {
            return [ { tag: "track only", track: -7.5, album: null, says: Lang.t("Titel-Pegel", "Track level"), number: "7" },
                     { tag: "album only", track: null, album: -6.5, says: Lang.t("Album-Pegel", "Album level"), number: "6" },
                     { tag: "both the same", track: -5.5, album: -5.5, says: Lang.t("Smart-Pegel", "Smart level"), number: "5" },
                     { tag: "they differ", track: -7.5, album: -6.5, says: Lang.t("Smart-Pegel", "Smart level"), number: "" } ]
        }
        function test_smart_names_a_number_only_where_it_cannot_be_another(data) {
            var song = { id: "s-1", title: "T", loudness: { trackGain: data.track, albumGain: data.album, trackPeak: null, albumPeak: null } }
            var view = soundBooklet(song, { song: { id: "s-1" } }, { loudness: "smart" })
            var text = stepText(view, "klang")
            compare(text.indexOf(data.says), 0, text)
            compare(/[0-9]/.test(text), data.number !== "", text)
            verify(text.indexOf(data.number) >= 0, text)
        }

        function test_the_steps_stay_when_the_status_changes_but_the_path_does_not() {
            var view = soundBooklet(heard, { song: { id: "s-1" }, position: 1 }, {})
            var before = child(view, "step file")
            view.app.status = JSON.stringify({ song: { id: "s-1" }, position: 2 })
            wait(20)
            compare(child(view, "step file"), before)
        }

        function test_a_tap_leads_to_artist_album_and_decade() {
            var view = booklet(song)
            var got = []
            view.artistPicked.connect(function (id) { got.push("artist " + id) })
            view.albumPicked.connect(function (id) { got.push("album " + id) })
            view.decadePicked.connect(function (from) { got.push("decade " + from) })
            mouseClick(child(view, "link artist ar-9"))
            mouseClick(child(view, "link album al-1"))
            mouseClick(child(view, "link decade 2010"))
            compare(got, ["artist ar-9", "album al-1", "decade 2010"])
        }

        function test_the_decade_asks_for_its_albums() {
            var app = createTemporaryObject(fakeMaker, root)
            var pages = createTemporaryObject(pagesMaker, root, {
                app: app, width: 600, height: 700, first: Qt.createComponent(Qt.resolvedUrl("../ModesTab.qml"))
            })
            verify(pages)
            pages.openBooklet(song)
            wait(600)
            mouseClick(findChild(pages, "link decade 2010"))
            wait(50)
            compare(app.calls[app.calls.length - 1].kind, "albums")
            compare(app.calls[app.calls.length - 1].args[0], "years:2010:2019")
            compare(pages.depth, 3)
        }

        // More albums than a page: the list asks for the next page near its end, and stops
        // when a page comes short.
        function test_the_decade_pages_on() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = createTemporaryObject(Qt.createComponent(Qt.resolvedUrl("../DecadeView.qml")), root,
                { app: app, from: 1990, width: 600, height: 700 })
            verify(view)
            var page = function (first, count) {
                var albums = []
                for (var i = 0; i < count; i++) {
                    albums.push({ id: "al-" + (first + i), name: "A" + (first + i), artist: "X", year: 1995, cover: null, songs: [] })
                }
                return JSON.stringify(albums)
            }
            app.albums = page(0, view.pageSize)
            app.end("albums", "ok")
            wait(50)
            findChild(view, "albums").endNear()
            var call = app.calls[app.calls.length - 1]
            compare(call.args, ["years:1990:1999", view.pageSize, view.pageSize])

            app.albums = page(view.pageSize, 3)
            app.end("albums", "ok")
            wait(50)
            compare(view.albums.length, view.pageSize + 3)
            var asked = app.calls.length
            findChild(view, "albums").endNear()
            compare(app.calls.length, asked, "asked past the end")
        }

        function player(width, song) {
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: song }) })
            var page = createTemporaryObject(playerMaker, root, { app: app, window: fakeWindow, width: width, height: root.height })
            verify(page, playerMaker.errorString())
            wait(50)
            return page
        }

        function test_beside_the_player_the_button_opens_the_booklet() {
            var page = player(root.width, song)
            var button = child(page, "booklet")
            verify(button.visible)
            mouseClick(button)
            wait(50)
            compare(child(page, "title").text, "Night Drive")
        }

        function stack(page) { return findChild(findChild(page, "rest"), "pages") }
        // Clicks the button and waits for the page to settle.
        function press(page) {
            mouseClick(child(page, "booklet"))
            tryCompare(stack(page), "busy", false)
            wait(50)
        }

        function test_a_second_click_closes_the_booklet() {
            var page = player(root.width, song)
            press(page)
            compare(stack(page).depth, 2)
            verify(child(page, "booklet").checked, "the button does not show it is open")
            press(page)
            compare(stack(page).depth, 1)
            verify(!child(page, "booklet").checked)
        }

        function play(page, data) { page.app.status = JSON.stringify(data) }
        readonly property var next: Object.assign({}, song, { id: "s-2", title: "Second" })

        function test_on_top_it_closes_also_after_the_song_changed() {
            var page = player(root.width, song)
            press(page)
            play(page, { song: next })
            press(page)
            compare(stack(page).depth, 1)
        }

        function test_under_another_page_it_comes_back_with_the_song_on() {
            var page = player(root.width, song)
            press(page)
            mouseClick(child(stack(page).currentItem, "link decade 2010"))
            tryCompare(stack(page), "busy", false)
            play(page, { song: next })
            press(page)
            compare(stack(page).depth, 2)
            compare(child(stack(page).currentItem, "title").text, "Second")
        }

        function test_a_station_leaves_the_open_booklet_its_button() {
            var page = player(root.width, song)
            press(page)
            page.app.settings = "{}"
            play(page, { onAir: { id: "r", name: "Radio", state: "playing" } })
            wait(50)
            var button = child(page, "booklet")
            verify(button.visible && button.enabled, "no way to close it")
            press(page)
            compare(stack(page).depth, 1)
            verify(!button.enabled, "a station has no booklet to open")
        }

        function test_from_a_page_over_it_the_button_leads_back_to_it() {
            var page = player(root.width, song)
            press(page)
            mouseClick(child(stack(page).currentItem, "link decade 2010"))
            tryCompare(stack(page), "busy", false)
            compare(stack(page).depth, 3)
            verify(!child(page, "booklet").checked)
            press(page)
            compare(stack(page).depth, 2)
            verify(child(page, "booklet").checked)
        }

        function test_after_another_tab_the_button_shows_the_same_booklet() {
            var page = player(root.width, song)
            press(page)
            page.tab = 4
            wait(50)
            verify(!child(page, "booklet").checked, "marked while out of sight")
            press(page)
            compare(page.tab, 1)
            compare(stack(page).depth, 2)
            verify(child(page, "booklet").checked)
        }

        function test_narrow_there_is_no_booklet_button() {
            var page = player(narrow, song)
            verify(!child(page, "booklet").visible)
        }

        function test_nothing_on_there_is_no_booklet_button() {
            var page = player(root.width, null)
            verify(!child(page, "booklet").visible)
        }
    }
}
