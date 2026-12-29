import QtQuick
import QtTest
import "data.js" as Data
import "../time.js" as Time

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

        function paced(m, id, position, tempo) {
            m.app.status = JSON.stringify(id === "" ? { tempo: tempo }
                                                    : { song: { id: id }, position: position, tempo: tempo })
            m.page.watch()
        }

        // As if `seconds` more had gone by since setting off.
        function pass(m, seconds) {
            m.page.startedAt -= seconds
            m.page.watch()
        }

        // 10 min at double speed take 20 min of songs; the page speaks of real time.
        function test_the_drive_counts_the_tempo() {
            var m = open("Fahrzeit", { status: JSON.stringify({ tempo: 200 }) })
            m.page.minutes = 10
            m.app.catalog = Data.songs("f", 8, 200)
            m.app.end("catalog", "ok", "")
            compare(m.page.plan.length, 6)
            compare(m.page.total, 600)
            compare(Math.round(m.page.planEnd), 600)
            m.page.go()
            paced(m, "f0", 100, 200)
            pass(m, 50)
            compare(Math.round(m.page.elapsed), 50)
            compare(Math.round(m.page.planEnd), 600)
        }

        // 10 min set off at 100 %, changed after 100 s. `cut`: 250 s songs, the third one is
        // stopped 100 s in; `whole`: 200 s songs, the third one plays out.
        function test_the_drive_ends_when_the_page_says_data() {
            return [
                { tag: "half, cut", tempo: 50, duration: 250, end: 1100 },
                { tag: "double, cut", tempo: 200, duration: 250, end: 350 },
                { tag: "half, whole", tempo: 50, duration: 200, end: 1100 },
                { tag: "double, whole", tempo: 200, duration: 200, end: 350 }
            ]
        }
        function test_the_drive_ends_when_the_page_says(row) {
            var m = drive(3, row.duration)
            var cut = m.page.cutLast
            var last = 600 - 2 * row.duration
            paced(m, "f0", 100, 100)
            pass(m, 100)
            paced(m, "f0", 100, row.tempo)
            compare(Math.round(m.page.elapsed), 100)
            compare(Math.round(m.page.planEnd), row.end)
            var ratio = row.tempo / 100
            paced(m, "f1", 0, row.tempo)
            paced(m, "f2", last - 1, row.tempo)
            verify(m.page.running)
            compare(m.app.count("stop"), 0)
            // The wall clock stands where the last song's planned end is heard.
            pass(m, row.end - 100 - 1 / ratio)
            compare(Math.round(m.page.planEnd), row.end)
            pass(m, 1 / ratio)
            paced(m, "f2", last, row.tempo)
            verify(!m.page.running)
            compare(m.app.count("stop"), cut ? 1 : 0)
        }

        function test_a_drive_after_a_changed_one_starts_clean_data() {
            return [{ tag: "faster", tempo: 200 }, { tag: "slower", tempo: 50 }]
        }
        function test_a_drive_after_a_changed_one_starts_clean(row) {
            var m = drive(8, 250)
            paced(m, "f0", 100, 100)
            pass(m, 100)
            paced(m, "f0", 100, row.tempo)
            m.page.halt()
            compare(Math.round(m.page.planEnd), 600)
            paced(m, "", 0, row.tempo)
            m.page.go()
            paced(m, "f0", 0, row.tempo)
            compare(Math.round(m.page.elapsed), 0)
            compare(Math.round(m.page.planEnd), 600)
            var goal = 600 * row.tempo / 100
            var lastAt = Math.floor((goal - 1) / 250)
            paced(m, "f" + lastAt, goal - lastAt * 250 - 1, row.tempo)
            compare(m.app.count("stop"), 1)
            paced(m, "f" + lastAt, goal - lastAt * 250, row.tempo)
            compare(m.app.count("stop"), 2)
        }

        // A pause moves the arrival: the time gone by counts, the songs' time does not.
        function test_a_pause_makes_the_arrival_later() {
            var m = drive(3, 200)
            paced(m, "f0", 100, 100)
            pass(m, 100)
            pass(m, 60)
            compare(Math.round(m.page.planEnd), 660)
        }

        // The music gone mid-drive (stopped elsewhere): the drive ends when its rest is up.
        function test_a_silent_drive_runs_out_by_the_clock() {
            var m = drive(3, 200)
            paced(m, "f0", 100, 100)
            paced(m, "", 0, 100)
            verify(m.page.running)
            m.page.heardAt -= 600
            m.page.watch()
            verify(!m.page.running)
        }

        // What the page writes of the drive's end: the counter, the chart's ticks, the arrival.
        function ends(page) {
            var minutes = page.span / 60
            var step = page.span <= 30 * 60 ? 5 : page.span <= 60 * 60 ? 10 : 15
            return [Time.clock(page.span), Math.floor(minutes / step), Qt.formatTime(page.arrival, "hh:mm")].join(" ")
        }

        // A minute of a drive as the player tells it: ten statuses a second, the first song
        // 0.3 s after setting off, a look at the clock every half second.
        function test_the_end_stands_still_while_nothing_changes_it_data() {
            return [{ tag: "10 min", minutes: 10 }, { tag: "30 min", minutes: 30 }]
        }
        function test_the_end_stands_still_while_nothing_changes_it(row) {
            var m = open("Fahrzeit")
            m.page.minutes = row.minutes
            m.app.catalog = Data.songs("f", 12, 200)
            m.app.end("catalog", "ok", "")
            m.page.go()
            var span = Time.clock(m.page.span)
            var last = ends(m.page)
            var changes = 0
            for (var i = 1; i <= 600; i++) {
                var t = i / 10
                if (t > 0.3) {
                    m.app.status = JSON.stringify({ song: { id: "f0" }, position: t - 0.3 })
                }
                // The page's clock moves only with its own look at it, as in a real drive.
                if (i % 5 === 0) {
                    m.page.startedAt = Date.now() / 1000 - t
                    m.page.watch()
                }
                var now = ends(m.page)
                // The arrival's minute may turn with the clock of the test itself.
                changes += now.split(" ").slice(0, 2).join() === last.split(" ").slice(0, 2).join() ? 0 : 1
                last = now
            }
            compare(changes, 0)
            compare(Time.clock(m.page.span), span)
        }

        // The second song began 200 s in; a change of tempo or a pause later does not move that.
        function test_a_song_played_keeps_the_time_it_began_data() {
            return [{ tag: "faster", tempo: 200, pause: 0 }, { tag: "paused", tempo: 100, pause: 600 }]
        }
        function test_a_song_played_keeps_the_time_it_began(row) {
            var m = drive(3, 200)
            paced(m, "f0", 0, 100)
            pass(m, 200)
            paced(m, "f1", 0, 100)
            paced(m, "f1", 100, row.tempo)
            pass(m, 100 + row.pause)
            compare(Math.round(m.page.realAt(m.page.plan[1].at)), 200)
            paced(m, "f2", 0, row.tempo)
            pass(m, 50)
            compare(Math.round(m.page.realAt(m.page.plan[0].at)), 0)
            compare(Math.round(m.page.realAt(m.page.plan[1].at)), 200)
        }

        // Before the next look at the clock the first song already sounds: it plays on.
        function test_a_tempo_changed_just_after_the_first_sound_keeps_the_song() {
            var m = drive(3, 200)
            compare(m.app.count("playList"), 1)
            m.app.status = JSON.stringify({ song: { id: "f0" }, position: 0.1, tempo: 100 })
            m.app.status = JSON.stringify({ song: { id: "f0" }, position: 0.2, tempo: 150 })
            compare(m.app.count("playList"), 1)
            compare(m.page.goal, 600)
        }

        // No song yet: the plan is made anew for the tempo now known, and played.
        function test_a_tempo_learned_before_the_first_song_plans_anew() {
            var m = drive(8, 200)
            compare(m.page.plan.length, 3)
            paced(m, "", 0, 200)
            compare(m.app.count("playList"), 2)
            compare(m.page.plan.length, 6)
            compare(Math.round(m.page.planEnd), 600)
        }
    }
}
