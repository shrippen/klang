import QtQuick
import QtTest

// LoadState follows only its own request: what a mode shows while loading, when nothing came
// and when the load failed. A fake app stands in for KlangApp and its `loaded` signal.
Item {
    id: root
    width: 400
    height: 400

    QtObject {
        id: fakeApp
        property bool ready: true
        property bool muse: true
        property string trouble: ""
        signal loaded(int id, string kind, string outcome, string reason)
    }

    // Loaded by its path: the shell's folder is no module.
    property Component maker: Qt.createComponent(Qt.resolvedUrl("../LoadState.qml"))

    SignalSpy { id: spy; signalName: "finished" }

    TestCase {
        name: "LoadState"
        when: windowShown

        function fresh() {
            var load = createTemporaryObject(maker, root, { app: fakeApp, emptyTitle: "empty", emptyText: "nothing" })
            verify(load, maker.errorString())
            spy.clear()
            spy.target = load
            return load
        }


        function test_idle_without_request() {
            var load = fresh()
            compare(load.phase, "idle")
            verify(!load.running)
            verify(!load.visible)
        }

        function test_loading_then_ok() {
            var load = fresh()
            load.request = 3
            compare(load.phase, "loading")
            verify(load.running)
            verify(load.visible)
            fakeApp.loaded(3, "shelf", "ok", "")
            compare(load.phase, "ok")
            verify(!load.visible)
            compare(spy.count, 1)
            compare(spy.signalArguments[0][1], "ok")
        }

        // The old fault: another load ending (shared `busy` going empty) ended this one's wait.
        function test_other_ids_are_ignored() {
            var load = fresh()
            load.request = 5
            fakeApp.loaded(4, "catalog", "ok", "")
            fakeApp.loaded(6, "shelf", "failed", "not mine")
            compare(load.phase, "loading")
            compare(spy.count, 0)
        }

        // The old fault: a failure showed as "empty", or with another load's reason.
        function test_failed_keeps_its_own_reason() {
            var load = fresh()
            fakeApp.trouble = "a later trouble"
            load.request = 7
            fakeApp.loaded(7, "history", "failed", "Navidrome does not answer")
            compare(load.phase, "failed")
            compare(load.reason, "Navidrome does not answer")
            verify(load.visible)
            fakeApp.trouble = ""
        }

        function test_empty() {
            var load = fresh()
            load.request = 8
            fakeApp.loaded(8, "shelf", "empty", "")
            compare(load.phase, "empty")
            verify(load.visible)
        }

        // Taken over by another caller: no data comes, so the mode hears "failed", never
        // "replaced", and reads no property.
        function test_replaced_is_failed_for_the_mode() {
            var load = fresh()
            load.request = 9
            fakeApp.loaded(9, "catalog", "replaced", "")
            compare(load.phase, "failed")
            verify(!load.running)
            compare(spy.signalArguments[0][1], "failed")
        }

        // No player at first, one later: the same id reports again, with the data.
        function test_a_second_report_after_failed() {
            var load = fresh()
            load.request = 10
            fakeApp.loaded(10, "catalog", "failed", "no player")
            fakeApp.loaded(10, "catalog", "ok", "")
            compare(load.phase, "ok")
            compare(spy.count, 2)
        }

        // A mode declares it anywhere; its stage must not cover it.
        function test_draws_above_the_stage() {
            var load = fresh()
            verify(load.z > 0)
        }

        function test_reset_to_no_request_is_idle() {
            var load = fresh()
            load.request = 11
            load.request = 0
            compare(load.phase, "idle")
            verify(!load.visible)
        }

        // "ok" with nothing to show of it: the mode says so with `blank`, and the empty state shows.
        function test_ok_but_blank_shows_empty_state() {
            var load = fresh()
            load.request = 12
            fakeApp.loaded(12, "shelf", "ok", "")
            verify(!load.visible)
            load.blank = true
            verify(load.visible)
        }
    }
}
