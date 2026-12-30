import QtQuick
import QtTest

// Milkdrop's card in the settings: the folder and fetching the presets.
Item {
    id: root
    width: 420
    height: 900

    MilkCase {
        name: "MilkdropSettings"

        property Component settingsMaker: Qt.createComponent(Qt.resolvedUrl("../MilkdropSettings.qml"))

        function test_the_settings_say_what_the_folder_holds() {
            var milk = state()
            milk.chosenFolder = ""
            var card = createTemporaryObject(settingsMaker, root, { milk: milk, width: 400 })
            verify(card, settingsMaker.errorString())
            waitForRendering(card)
            var row = find(card, "milkFolderRow")
            compare(card.counter.folder, milk.usualFolder)
            verify(row.hint.indexOf(milk.usualFolder) >= 0)
            verify(row.hint.indexOf("12 Preset") >= 0, row.hint)
            card.counter.status = 1
            verify(/nicht|not exist/.test(row.hint), row.hint)
            card.counter.status = 2
            verify(/Keine|No presets/.test(row.hint), row.hint)

            milk.chosenFolder = card.path("file:///tmp/my%20presets")
            compare(milk.folder, "/tmp/my presets")
            compare(card.counter.folder, "/tmp/my presets")
            mouseClick(find(card, "milkFolderUsual"))
            compare(milk.folder, milk.usualFolder)

            mouseClick(find(card, "milkOnlyFavorites"))
            compare(milk.onlyFavorites, true)
            mouseClick(find(card, "milkDamped"))
            compare(milk.damped, true)
        }

        function card() {
            var milk = state()
            milk.awaits = false
            var app = createTemporaryObject(fakeMaker, root)
            var card = createTemporaryObject(settingsMaker, root, { app: app, milk: milk, width: 400 })
            verify(card, settingsMaker.errorString())
            waitForRendering(card)
            return { app: app, card: card, milk: milk }
        }

        function told(state, got, why) {
            return JSON.stringify({ state: state, got: got || 0, of: 1000, folder: "/data/milkdrop/presets",
                                    why: why || (state === "failed" ? "full" : ""), run: 1 })
        }

        function test_only_presets_kept_are_counted() {
            var t = card()
            var row = find(t.card, "milkFavoritesRow")
            t.milk.favorites = JSON.stringify(["/gone/a.milk", "/gone/b.milk"])
            verify(/Noch keine|None yet/.test(row.hint), row.hint)
            t.milk.favorites = JSON.stringify(["3a087d7e5f524da0", "/gone/a.milk"])
            verify(/^1 /.test(row.hint), row.hint)
        }

        function test_only_favorites_says_what_without_one_does() {
            var t = card()
            var row = find(t.card, "milkFavoritesRow")
            verify(!/laufen alle|all of them/.test(row.hint), row.hint)
            t.milk.onlyFavorites = true
            verify(/laufen alle|all of them/.test(row.hint), row.hint)
        }

        function test_a_list_that_cannot_be_read_is_said() {
            var t = card()
            var row = find(t.card, "milkFavoritesRow")
            t.milk.favorites = "{}"
            verify(/window\.conf/.test(row.hint), row.hint)
            verify(!/Noch keine|None yet/.test(row.hint), row.hint)
        }

        function test_nothing_is_fetched_without_a_yes() {
            var t = card()
            verify(!find(t.card, "milkFetchWords").visible)
            mouseClick(find(t.card, "milkFetch"))
            var words = find(t.card, "milkFetchWords")
            tryCompare(words, "visible", true)
            verify(/GitHub/.test(words.text), words.text)
            verify(/36 MB/.test(words.text), words.text)
            verify(/unklar|unclear/.test(words.text), words.text)
            // the demo's go elsewhere
            verify(!/Datenordner|data folder|klang\/milkdrop/.test(words.text), words.text)
            compare(t.app.count("fetchPresets"), 0)
            waitForRendering(t.card)
            mouseClick(find(t.card, "milkFetchNo"))
            tryCompare(words, "visible", false)
            compare(t.app.count("fetchPresets"), 0)

            mouseClick(find(t.card, "milkFetch"))
            waitForRendering(t.card)
            mouseClick(find(t.card, "milkFetchYes"))
            compare(t.app.count("fetchPresets"), 1)
            tryCompare(words, "visible", false)
        }

        function test_a_fetch_shows_how_far_it_is_and_can_be_stopped() {
            var t = card()
            t.milk.fetched = told("loading", 250)
            t.app.presets = told("loading", 250)
            var bar = find(t.card, "milkFetchProgress")
            tryCompare(bar, "visible", true)
            compare(bar.value, 0.25)
            verify(!find(t.card, "milkFetch").visible)
            waitForRendering(t.card)
            mouseClick(find(t.card, "milkFetchStop"))
            compare(t.app.count("stopPresets"), 1)
            t.app.presets = told("stopped")
            tryCompare(bar, "visible", false)
            verify(find(t.card, "milkFetch").visible)
        }

        function test_why_a_fetch_failed_is_said() {
            var t = card()
            t.app.presets = told("failed")
            var note = find(t.card, "milkFetchTrouble")
            tryCompare(note, "visible", true)
            verify(/Platz|space/.test(note.text), note.text)
            verify(find(t.card, "milkFetch").visible)
        }

        function test_a_collection_that_is_there_is_said_and_chosen() {
            var t = card()
            var words = find(t.card, "milkFetchWords")
            verify(/schon da|already there/.test(words.text), words.text)
            var note = find(t.card, "milkFetchThere")
            verify(!note.visible)
            t.app.presets = told("done", 0, "there")
            tryCompare(note, "visible", true)
            verify(/nichts geladen|nothing was downloaded/.test(note.text), note.text)
            // the collection's folder, not the presets' in it
            verify(/(löschen|delete).*\/data\/milkdrop$/i.test(note.text), note.text)
            verify(/\.download-/.test(words.text), words.text)

            t.milk.awaits = true
            t.milk.fetched = told("done", 0, "there")
            compare(t.milk.folder, "/data/milkdrop/presets")
        }

        // Deleted and fetched anew, the folder has the same path: it is counted again.
        function test_the_count_is_read_again_after_a_fetch() {
            var t = card()
            var looked = 0
            t.card.counter.folderChanged.connect(function () { looked++ })
            t.app.presets = told("loading")
            compare(looked, 0)
            t.app.presets = told("done")
            // as App.qml binds it
            t.milk.fetched = t.app.presets
            verify(looked > 0)
            compare(t.milk.stocked, 1)
            compare(t.card.counter.folder, t.milk.folder)
        }

        function test_what_was_asked_for_is_chosen_when_it_is_there() {
            var milk = state()
            milk.awaits = true
            milk.fetched = told("loading")
            compare(milk.folder, "/p")
            milk.fetched = told("done")
            compare(milk.folder, "/data/milkdrop/presets")
            compare(milk.awaits, false)

            // chosen once: a later choice stays though the service still says done
            milk.chosenFolder = "/mine"
            milk.fetched = ""
            milk.fetched = told("done")
            compare(milk.folder, "/mine")
        }

        function test_a_fetch_that_came_to_nothing_chooses_nothing_data() {
            return [{ tag: "failed" }, { tag: "stopped" }]
        }
        function test_a_fetch_that_came_to_nothing_chooses_nothing(data) {
            var milk = state()
            milk.awaits = true
            milk.fetched = told(data.tag)
            compare(milk.folder, "/p")
            compare(milk.awaits, false)
        }
    }
}
