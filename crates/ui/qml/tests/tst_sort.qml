import QtQuick
import QtTest
import "../radio.js" as Radio

// The person's order of the internet radios and of the stations kept: dragged or over the
// menu.
Item {
    id: root
    width: 360
    height: 700

    TestCase {
        name: "Sort"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component radioMaker: Qt.createComponent(Qt.resolvedUrl("../RadioList.qml"))
        property Component keptMaker: Qt.createComponent(Qt.resolvedUrl("../KeptList.qml"))

        readonly property var radios: [
            { id: "a", name: "Ahorn", cover: null }, { id: "b", name: "Birke", cover: null },
            { id: "c", name: "Ceder", cover: null }
        ]

        function sent(app, kind) {
            return app.calls.filter(function (c) { return c.kind === kind }).map(function (c) { return c.args[0] })
        }

        function test_moved() {
            compare(Radio.moved([1, 2, 3], 0, 2).join(), "2,3,1")
            compare(Radio.moved([1, 2, 3], 2, 0).join(), "3,1,2")
            compare(Radio.moved([1, 2, 3], 1, 9).join(), "1,3,2")
        }

        function make() {
            var app = createTemporaryObject(fakeMaker, root, { radios: JSON.stringify(radios) })
            var view = createTemporaryObject(radioMaker, root, { app: app, width: 360, height: 600 })
            verify(view, radioMaker.errorString())
            app.end("radios", "ok")
            var list = findChild(view, "radios")
            tryVerify(function () { return list.itemAtIndex(2) !== null })
            wait(50)
            return { app: app, view: view, list: list }
        }
        function names(view) {
            return view.stations.map(function (s) { return s.id }).join()
        }

        function test_the_menu_moves_and_the_keys_follow() {
            var t = make()
            var grip = t.list.itemAtIndex(0).grip
            verify(grip.mapToItem(t.view, grip.width, 0).x <= 360, "narrow")
            verify(grip.Accessible.name.indexOf("Ahorn") >= 0, grip.Accessible.name)
            grip.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            var menu = findChild(grip, "gripMenu")
            tryCompare(menu, "opened", true)
            verify(!findChild(menu.contentItem, "moveUp").enabled, "the first cannot go up")
            findChild(menu.contentItem, "moveDown").triggered()
            menu.close()
            tryVerify(function () { return names(t.view) === "b,a,c" }, 1000, names(t.view))
            compare(sent(t.app, "orderRadios").join(), '["b","a","c"]')
            compare(t.app.count("radios"), 2)
            tryVerify(function () { return t.list.itemAtIndex(1).grip.activeFocus })
            // The list as kept comes back: the rows stay as they are.
            var row = t.list.itemAtIndex(1)
            t.app.radios = JSON.stringify([radios[1], radios[0], radios[2]])
            compare(t.list.itemAtIndex(1), row)
        }

        function test_a_drag_moves() {
            var t = make()
            var grip = t.list.itemAtIndex(0).grip
            var step = t.list.itemAtIndex(0).height
            mouseDrag(grip, grip.width / 2, grip.height / 2, 0, 2 * step, Qt.LeftButton, Qt.NoModifier, 20)
            tryVerify(function () { return names(t.view) === "b,c,a" }, 1000, names(t.view))
            compare(sent(t.app, "orderRadios").join(), '["b","c","a"]')
        }

        // The write failed: the service answers with the list as it was.
        function test_an_order_not_written_is_taken_back() {
            var t = make()
            t.list.itemAtIndex(0).grip.go(1)
            tryVerify(function () { return names(t.view) === "b,a,c" }, 1000, names(t.view))
            t.app.end("radios", "ok")
            tryVerify(function () { return names(t.view) === "a,b,c" }, 1000, names(t.view))
        }

        function test_kept_ones_not_written_are_taken_back() {
            var rows = [
                { id: "one", ids: ["one"], kept: "one", name: "Hafenfunk", place: "N", gone: false },
                { id: "two", ids: ["two"], kept: "two", name: "Deichwelle", place: "N", gone: false }
            ]
            var app = createTemporaryObject(fakeMaker, root, { kept: JSON.stringify(rows), settings: '{"radio-browser":true}' })
            var view = createTemporaryObject(keptMaker, root, { app: app, width: 360 })
            verify(view, keptMaker.errorString())
            wait(50)
            findChild(view, "kept1").grip.go(0)
            tryVerify(function () { return findChild(view, "kept0").text === "Deichwelle" })
            app.end("kept", "ok")
            tryVerify(function () { return findChild(view, "kept0").text === "Hafenfunk" })
        }

        // Two kept entries of one station are one row: both ids move with it.
        function test_a_row_takes_all_its_kept_ids_along() {
            var rows = [
                { id: "one", ids: ["one"], kept: "a1", also: ["a2"], name: "Hafenfunk", place: "N", gone: false },
                { id: "two", ids: ["two"], kept: "b", name: "Deichwelle", place: "N", gone: false }
            ]
            var app = createTemporaryObject(fakeMaker, root, { kept: JSON.stringify(rows), settings: '{"radio-browser":true}' })
            var view = createTemporaryObject(keptMaker, root, { app: app, width: 360 })
            verify(view, keptMaker.errorString())
            wait(50)
            findChild(view, "kept0").grip.go(1)
            tryVerify(function () { return sent(app, "orderKept").length === 1 })
            compare(sent(app, "orderKept")[0], '["b","a1","a2"]')
        }

        function test_the_kept_ones_move_by_their_kept_id() {
            var rows = [
                { id: "one", ids: ["one"], kept: "one-before", name: "Hafenfunk", place: "N", gone: false },
                { id: "two", ids: ["two"], kept: "two", name: "Deichwelle", place: "N", gone: false }
            ]
            var app = createTemporaryObject(fakeMaker, root, { kept: JSON.stringify(rows), settings: '{"radio-browser":true}' })
            var view = createTemporaryObject(keptMaker, root, { app: app, width: 360 })
            verify(view, keptMaker.errorString())
            wait(50)
            var grip = findChild(view, "kept1").grip
            verify(grip.mapToItem(view, grip.width, 0).x <= 360, "narrow")
            grip.go(0)
            tryVerify(function () { return sent(app, "orderKept").length === 1 })
            compare(sent(app, "orderKept")[0], '["two","one-before"]')
            compare(findChild(view, "kept0").text, "Deichwelle")
        }
    }
}
