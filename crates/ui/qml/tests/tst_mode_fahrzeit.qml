import QtQuick
import QtTest
import "data.js" as Data

// Fahrzeit: where the drive ends. (issue #46)
Item {
    id: root
    width: 900
    height: 700

    ModeCase {
        name: "Fahrzeit"
        host: root

        // A page on `n` songs of `duration` s and a drive of 10 min, gone.
        function drive(n, duration) {
            var m = open("Fahrzeit")
            m.page.minutes = 10
            m.app.catalog = Data.songs("f", n, duration)
            m.app.end("catalog", "ok", "")
            verify(m.page.plan.length > 0)
            m.page.go()
            return m
        }

        function at(m, id, position) {
            m.app.status = JSON.stringify(id === "" ? {} : { song: { id: id }, position: position })
            m.page.watch()
        }

        // The old fault: a moment with no song mid-plan (an unplayable song) ended the drive.
        function test_an_empty_moment_mid_plan_does_not_end_the_drive() {
            var m = drive(3, 200)
            compare(m.page.plan.length, 3)
            at(m, "f0", 10)
            at(m, "", 0)
            verify(m.page.running)
            at(m, "f1", 10)
            at(m, "f2", 10)
            at(m, "", 0)
            verify(!m.page.running)
        }

        // The old fault: the player still held a catalog this page did not show (its own
        // load not there yet, or failed), and the plan was made of songs it did not know.
        function test_a_failed_load_plans_nothing() {
            failOnWarning(/TypeError/)
            var m = open("Fahrzeit", { catalog: Data.songs("f", 3, 200) })
            m.app.end("catalog", "failed", "gone")
            compare(m.page.plan.length, 0)
        }

        // The old fault: a last song that fits exactly was stopped when its position reached
        // its length, up to a second before its end.
        function test_a_last_song_that_fits_is_not_stopped() {
            var m = drive(3, 200)
            at(m, "f0", 10)
            at(m, "f1", 10)
            at(m, "f2", 200)
            compare(m.app.count("stop"), 0)
        }

        function test_a_cut_last_song_is_stopped_at_the_minute() {
            var m = drive(3, 250)
            verify(m.page.cutLast)
            at(m, "f0", 10)
            at(m, "f1", 10)
            at(m, "f2", 100)
            compare(m.app.count("stop"), 1)
        }
    }
}
