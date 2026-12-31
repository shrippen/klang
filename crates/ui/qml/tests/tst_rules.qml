import QtQuick
import QtTest
import "../lang.js" as Lang

// Smart playlists: where the rules editor opens from, what it shows, what it sends and that it
// does not drop unsaved work.
Item {
    id: root
    width: 700
    height: 900

    TestCase {
        name: "Rules"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component editorMaker: Qt.createComponent(Qt.resolvedUrl("../PlaylistRules.qml"))
        property Component viewMaker: Qt.createComponent(Qt.resolvedUrl("../PlaylistView.qml"))
        property Component listMaker: Qt.createComponent(Qt.resolvedUrl("../PlaylistList.qml"))
        property Component pagesMaker: Qt.createComponent(Qt.resolvedUrl("../TabPages.qml"))
        property Component blank: Component { Item {} }

        readonly property var jazz: ({
            match: "any",
            conditions: [
                { field: "genre", op: "is", value: "Jazz" },
                { field: "year", op: "range", value: 1990, to: 1999 },
                { field: "lastPlayed", op: "notInTheLast", value: 365 }
            ],
            sort: "random", order: "asc", limit: 50
        })

        function app(settings) {
            return createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: null }),
                                                            settings: JSON.stringify(settings || {}) })
        }
        function editor(app, id, width) {
            var view = createTemporaryObject(editorMaker, root, { app: app, playlistId: id, width: width || root.width, height: root.height })
            verify(view, editorMaker.errorString())
            return view
        }
        function loadedWith(fake, rules, editable) {
            fake.genres = JSON.stringify([{ name: "Jazz", albums: 2 }, { name: "Soul", albums: 1 }])
            fake.end("genres", "ok")
            fake.rules = JSON.stringify({ id: "p1", name: "Old", editable: editable !== false, bpm: false, rules: rules })
            fake.end("rules", "ok")
        }
        function sent(fake) {
            var calls = fake.calls.filter(function (call) { return call.kind === "saveRules" })
            compare(calls.length, 1)
            return { id: calls[0].args[0], name: calls[0].args[1], rules: JSON.parse(calls[0].args[2]) }
        }

        function test_a_new_list_is_saved_once_complete() {
            var fake = app()
            var view = editor(fake, "")
            compare(fake.calls[0].kind, "rules")
            compare(fake.calls[0].args[0], "")
            loadedWith(fake, null)
            var save = findChild(view, "save")
            verify(!save.enabled)

            findChild(view, "rulesName").text = "Jazz"
            var row = findChild(view, "rule0")
            row.edited("text", "Jazz")
            tryVerify(function () { return save.enabled })
            var saved = 0
            view.saved.connect(function () { saved++ })
            mouseClick(save)

            var one = sent(fake)
            compare(one.id, "")
            compare(one.name, "Jazz")
            compare(one.rules.match, "all")
            compare(one.rules.conditions, [{ field: "genre", op: "is", value: "Jazz" }])
            fake.end("toPlaylist", "ok")
            compare(saved, 1)
        }

        function test_rules_are_shown_and_sent_back_as_they_were() {
            var fake = app()
            var view = editor(fake, "p1")
            loadedWith(fake, jazz)

            compare(findChild(view, "rulesName").text, "Old")
            verify(findChild(view, "rule2"))
            var said = findChild(view, "sentence").text
            verify(said.indexOf("Jazz") >= 0 && said.indexOf("1990") >= 0 && said.indexOf("50") >= 0, said)

            findChild(view, "rulesName").text = "New"
            mouseClick(findChild(view, "save"))
            var one = sent(fake)
            compare(one.id, "p1")
            compare(one.rules, jazz)
        }

        // A number beyond four digits is held, not cut to what a field shows.
        function test_large_numbers_are_kept() {
            var fake = app()
            var view = editor(fake, "p1")
            var large = { match: "all", conditions: [{ field: "playCount", op: "moreThan", value: 20000 }],
                          sort: "title", order: "asc", limit: 20000 }
            loadedWith(fake, large)
            compare(findChild(findChild(view, "rule0"), "number").value, 20000)

            findChild(view, "rulesName").text = "New"
            mouseClick(findChild(view, "save"))
            compare(sent(fake).rules, large)
        }

        // "More than 0" turned to "less than": 0 would hold nothing.
        function test_a_comparison_lifts_a_number_it_cannot_take() {
            var fake = app()
            var view = editor(fake, "p1")
            loadedWith(fake, { match: "all", conditions: [{ field: "playCount", op: "moreThan", value: 0 }],
                               sort: "title", order: "asc", limit: null })
            findChild(view, "rule0").edited("op", "lessThan")
            compare(findChild(findChild(view, "rule0"), "number").value, 1)
            compare(view.rules.conditions[0].value, 1)
        }

        function test_a_range_that_ends_before_it_starts_says_so() {
            var fake = app()
            var view = editor(fake, "p1")
            loadedWith(fake, jazz)
            var row = findChild(view, "rule1")
            verify(!findChild(row, "backwards").visible)
            row.edited("number", 2005)
            verify(findChild(row, "backwards").visible)
            verify(findChild(row, "end").invalid)
            verify(!findChild(view, "save").enabled)
        }

        // Typed, not yet confirmed: it counts already.
        function test_a_typed_number_counts_at_once() {
            var fake = app()
            var view = editor(fake, "p1")
            loadedWith(fake, { match: "all", conditions: [{ field: "year", op: "atLeast", value: 1990 }],
                               sort: "title", order: "asc", limit: null })
            var number = findChild(findChild(view, "rule0"), "number")
            number.contentItem.forceActiveFocus()
            number.contentItem.selectAll()
            "2005".split("").forEach(function (digit) { keyClick(digit) })
            compare(view.rules.conditions[0].value, 2005)

            var limit = findChild(view, "limit")
            limit.contentItem.forceActiveFocus()
            limit.contentItem.selectAll()
            "30".split("").forEach(function (digit) { keyClick(digit) })
            compare(view.rules.limit, 30)
            verify(findChild(view, "save").enabled)
        }

        // The first digit changed: what stands behind it stays as it is while typing.
        function test_a_first_digit_can_be_changed() {
            var fake = app()
            var view = editor(fake, "p1")
            loadedWith(fake, { match: "all", conditions: [{ field: "year", op: "atLeast", value: 2005 }],
                               sort: "title", order: "asc", limit: 100 })
            var change = function (field, digit) {
                field.contentItem.forceActiveFocus()
                field.contentItem.cursorPosition = 0
                keyClick(Qt.Key_Delete)
                keyClick(digit)
            }
            change(findChild(view, "limit"), "2")
            compare(view.rules.limit, 200)
            change(findChild(findChild(view, "rule0"), "number"), "1")
            compare(view.rules.conditions[0].value, 1005)

            // Left behind, a number stands as usual.
            var limit = findChild(view, "limit")
            limit.contentItem.forceActiveFocus()
            limit.contentItem.cursorPosition = 0
            keyClick(Qt.Key_Delete)
            compare(view.rules.limit, null)
            findChild(view, "rulesName").forceActiveFocus()
            compare(limit.contentItem.text, Lang.t("alle Songs", "all songs"))
        }

        // "All songs" steps aside for what is typed, however the field was reached.
        function test_a_limit_is_typed_where_there_was_none_data() {
            return [{ tag: "click" }, { tag: "tab" }]
        }
        function test_a_limit_is_typed_where_there_was_none(data) {
            var fake = app()
            var view = editor(fake, "p1")
            loadedWith(fake, { match: "all", conditions: [{ field: "genre", op: "is", value: "Jazz" }],
                               sort: "title", order: "asc", limit: null })
            var limit = findChild(view, "limit")
            var words = Lang.t("alle Songs", "all songs")
            compare(limit.contentItem.text, words)
            if (data.tag === "click") {
                mouseClick(limit.contentItem, 30)
            } else {
                limit.contentItem.forceActiveFocus(Qt.TabFocusReason)
            }
            "50".split("").forEach(function (digit) { keyClick(digit) })
            compare(view.rules.limit, 50)

            limit.contentItem.selectAll()
            keyClick(Qt.Key_Delete)
            findChild(view, "rulesName").forceActiveFocus()
            compare(view.rules.limit, null)
            compare(limit.contentItem.text, words)

            limit.contentItem.forceActiveFocus()
            keyClick("0")
            findChild(view, "rulesName").forceActiveFocus()
            compare(limit.contentItem.text, words)
        }

        // A field picked after typing starts with its own number.
        function test_a_new_field_shows_its_own_number() {
            var fake = app()
            var view = editor(fake, "p1")
            loadedWith(fake, { match: "all", conditions: [{ field: "stars", op: "atLeast", value: 4 }],
                               sort: "title", order: "asc", limit: null })
            var row = findChild(view, "rule0")
            var number = findChild(row, "number")
            number.contentItem.forceActiveFocus()
            number.contentItem.selectAll()
            keyClick("3")
            compare(view.rules.conditions[0].value, 3)
            row.fieldPicked("year")
            compare(number.value, view.rules.conditions[0].value)
            compare(number.contentItem.text, "1990")
            row.fieldPicked("playCount")
            compare(number.value, 5)
        }

        function test_conditions_are_added_and_removed() {
            var fake = app()
            var view = editor(fake, "p1")
            loadedWith(fake, jazz)

            mouseClick(findChild(view, "addCondition"))
            verify(findChild(view, "rule3"))
            findChild(findChild(view, "rule0"), "remove").clicked()
            tryVerify(function () { return findChild(view, "rule3") === null })
        }

        // Without https the password would be readable: asked once, before it goes out. The yes is
        // for the server warned of, not for an address typed since and not connected yet.
        function test_a_plain_sign_in_is_asked_about() {
            var fake = app({ navidrome: { url: "http://typed.lan", user: "ada" } })
            var view = editor(fake, "p1")
            fake.rules = JSON.stringify({ id: "p1", name: "", editable: false, bpm: false, plain: "http://navi.lan", rules: null })
            fake.end("rules", "ok")

            verify(findChild(view, "plain").visible)
            verify(!findChild(view, "foreign").visible)
            verify(!findChild(view, "save").visible)
            verify(findChild(view, "plainText").text.indexOf("http://navi.lan") >= 0)
            var only = Lang.t("nur für Regeln", "for rules only")
            verify(findChild(view, "plainText").text.indexOf(only) >= 0, findChild(view, "plainText").text)
            compare(fake.count("setSetting"), 0)

            mouseClick(findChild(view, "signInAnyway"))
            var set = fake.calls.filter(function (call) { return call.kind === "setSetting" })
            compare(set.length, 1)
            compare(set[0].args, ["navidrome.plain-login", JSON.stringify("http://navi.lan")])
            compare(fake.count("rules"), 2)

            loadedWith(fake, jazz)
            verify(!findChild(view, "plain").visible)
            verify(findChild(view, "save").visible)
        }

        function test_foreign_rules_are_not_offered_to_change() {
            var fake = app()
            var view = editor(fake, "p1")
            loadedWith(fake, null, false)

            verify(findChild(view, "foreign").visible)
            verify(!findChild(view, "save").visible)
        }

        function test_a_refused_save_stays_and_says_why() {
            var fake = app()
            var view = editor(fake, "p1")
            loadedWith(fake, jazz)
            var saved = 0
            view.saved.connect(function () { saved++ })

            findChild(view, "rulesName").text = "New"
            mouseClick(findChild(view, "save"))
            fake.end("toPlaylist", "failed", "Navidrome: no")

            compare(saved, 0)
            compare(findChild(view, "saveError").text, "Navidrome: no")
            verify(findChild(view, "save").enabled)
        }

        function test_only_unsaved_work_asks_before_leaving() {
            var fake = app()
            var pages = createTemporaryObject(pagesMaker, root, { app: fake, first: blank, width: root.width, height: root.height })
            verify(pages, pagesMaker.errorString())
            pages.openRules("p1")
            loadedWith(fake, jazz)
            pages.back()
            tryCompare(pages, "depth", 1)

            pages.openRules("p1")
            tryCompare(pages, "depth", 2)
            loadedWith(fake, jazz)
            // Not by name: the page left before may not be gone yet.
            var view = findChild(pages, "pages").currentItem
            findChild(view, "rulesName").text = "Other"

            pages.back()
            var dialog = findChild(view, "discard")
            tryCompare(dialog, "visible", true)
            compare(pages.depth, 2)
            dialog.reject()
            compare(pages.depth, 2)

            pages.home()
            tryCompare(dialog, "visible", true)
            dialog.accept()
            tryCompare(pages, "depth", 1)
        }

        // Left while the answer was on its way: only the editor goes, not the page below.
        function test_a_late_answer_takes_no_other_page() {
            var fake = app()
            var pages = createTemporaryObject(pagesMaker, root, { app: fake, first: blank, width: root.width, height: root.height })
            pages.openPlaylist("p1")
            pages.openRules("p1")
            loadedWith(fake, jazz)
            var view = findChild(pages, "pages").currentItem
            findChild(view, "rulesName").text = "Other"
            view.save()
            pages.back()
            compare(pages.depth, 2)
            fake.end("toPlaylist", "ok")
            wait(400)
            compare(pages.depth, 2)
        }

        function test_the_list_offers_rules_even_while_empty() {
            var fake = app()
            var list = createTemporaryObject(listMaker, root, { app: fake, width: root.width })
            var wanted = 0
            list.rulesWanted.connect(function () { wanted++ })
            verify(!list.visible)
            fake.end("playlists", "empty")
            verify(list.visible)

            mouseClick(findChild(list, "byRules"))
            compare(wanted, 1)
        }

        function test_an_own_smart_list_offers_its_rules() {
            var fake = app({ navidrome: { user: "ada" } })
            var view = createTemporaryObject(viewMaker, root, { app: fake, playlistId: "p2", width: root.width, height: root.height })
            var list = { id: "p2", name: "Smart", comment: "", owner: "ada", count: 0, duration: 0, cover: null, readonly: true, songs: [] }
            fake.playlist = JSON.stringify(list)
            fake.end("playlist", "empty")
            var button = findChild(view, "rulesButton")
            verify(button.visible)
            verify(findChild(view, "rename").visible)
            var wanted = 0
            view.rulesWanted.connect(function () { wanted++ })
            button.clicked()
            compare(wanted, 1)

            list.owner = "bob"
            fake.playlist = JSON.stringify(list)
            fake.end("playlist", "empty")
            verify(!button.visible)
        }

        // Everything lies within a narrow window: nothing is cut off at the side.
        function test_a_narrow_window_cuts_nothing_off() {
            var fake = app()
            var view = editor(fake, "p1", 380)
            loadedWith(fake, jazz)
            wait(50)
            var names = ["rulesName", "rule0", "rule1", "rule2", "addCondition", "save", "sentence"]
            names.forEach(function (name) {
                var item = findChild(view, name)
                var at = item.mapToItem(view, 0, 0)
                verify(at.x >= 0 && at.x + item.width <= 380, name + " " + at.x + " " + item.width)
            })
            var row = findChild(view, "rule1")
            for (var i = 0; i < row.children.length; i++) {
                var part = row.children[i]
                verify(!part.visible || part.x + part.width <= row.width + 1, "part " + i + " " + part.x + " " + part.width)
            }
        }
    }
}
