import QtQuick
import QtQuick.Window
import QtTest
import Kante
import ".."

// A name too long for its place runs to and fro; one that fits stands, and costs nothing.
Item {
    id: root
    width: 460
    height: 300

    readonly property string long_: "A name far too long for two hundred pixels, and longer still"
    // Frames the window has drawn.
    property int frames: 0
    Connections {
        target: root.Window.window
        function onFrameSwapped() { root.frames++ }
    }

    Component {
        id: maker
        RunningText {
            width: 200
            pauseMs: 300
            // Milliseconds a pixel.
            pace: 2
        }
    }
    Component {
        id: lineMaker
        NowLine { width: 200 }
    }

    TestCase {
        name: "Running"
        when: windowShown

        function open(text, props) {
            var all = { text: text }
            for (var key in props || {}) {
                all[key] = props[key]
            }
            var item = createTemporaryObject(maker, root, all)
            verify(item, maker.errorString())
            waitForRendering(item)
            return item
        }
        function cleanup() {
            KanteStyle.motion = true
            // Off every item of the next test.
            mouseMove(root, root.width - 1, root.height - 1)
        }
        // The frames drawn in `ms`, once what is under way has settled.
        function drawn(ms) {
            wait(100)
            var before = root.frames
            wait(ms)
            return root.frames - before
        }

        function test_a_name_that_fits_stands() {
            var t = open("Short")
            verify(!t.cut)
            verify(!t.running)
            compare(drawn(800), 0)
            compare(t.offset, 0)
        }

        function test_a_long_name_waits_runs_to_its_end_and_back() {
            var t = open(root.long_)
            verify(t.cut)
            compare(t.offset, 0)
            tryVerify(function () { return t.offset > 0 }, 2000, "never moved")
            tryVerify(function () { return t.offset === t.overflow }, 4000, "never at its end")
            tryVerify(function () { return t.offset === 0 }, 4000, "never back")
        }

        function test_at_an_end_it_draws_nothing() {
            var t = open(root.long_, { pauseMs: 3000 })
            verify(t.running)
            compare(drawn(800), 0)
        }

        function test_the_whole_name_is_there_for_a_screen_reader() {
            var t = open(root.long_)
            compare(t.Accessible.name, root.long_)
        }

        function test_another_name_starts_from_the_front() {
            var t = open(root.long_)
            tryVerify(function () { return t.offset > 0 }, 2000)
            t.text = root.long_ + " again"
            compare(t.offset, 0)
        }

        function test_with_reduced_motion_it_is_cut_and_told_on_hover() {
            KanteStyle.motion = false
            var t = open(root.long_)
            verify(!t.running)
            verify(t.elided)
            verify(!t.hint)
            compare(drawn(600), 0)
            mouseMove(t, t.width / 2, t.height / 2)
            tryCompare(t, "hint", true)
        }

        function test_under_the_pointer_it_stands() {
            var t = open(root.long_)
            tryVerify(function () { return t.offset > 0 }, 2000)
            mouseMove(t, t.width / 2, t.height / 2)
            wait(50)
            var at = t.offset
            verify(at > 0)
            wait(400)
            compare(t.offset, at)
            mouseMove(root, root.width - 1, root.height - 1)
            tryVerify(function () { return t.offset !== at }, 2000, "stayed")
        }

        function test_out_of_sight_it_stands_data() {
            return [{ tag: "scrolled away", key: "inSight", off: false },
                    { tag: "hidden", key: "visible", off: false }]
        }
        function test_out_of_sight_it_stands(data) {
            var t = open(root.long_)
            tryVerify(function () { return t.offset > 0 }, 2000)
            t[data.key] = data.off
            verify(!t.running)
            compare(t.offset, 0)
            compare(drawn(600), 0)
        }

        function twoLines(title) {
            var line = createTemporaryObject(lineMaker, root, { titleLines: 2, holdTitleLines: true,
                status: { song: { title: title, artist: "Ada", album: "" } } })
            verify(line, lineMaker.errorString())
            waitForRendering(line)
            return line
        }
        // Two lines, as the miniplayer has them: the title runs only where those cut it.
        function test_a_title_of_two_lines_runs_only_where_they_cut_it() {
            var fits = twoLines("Short")
            verify(!findChild(fits, "nowTitle").visible)
            var cut = twoLines(root.long_ + " " + root.long_)
            var title = findChild(cut, "nowTitle")
            tryCompare(title, "visible", true)
            verify(title.running)
            // The room of two lines stays; the running one sits by the artist.
            compare(cut.height, fits.height)
            compare(title.y + title.height, title.parent.height)
        }
        function test_with_reduced_motion_two_lines_stay_and_tell_the_name_on_hover() {
            KanteStyle.motion = false
            var line = twoLines(root.long_ + " " + root.long_)
            var area = findChild(line, "nowHeading")
            verify(!findChild(line, "nowTitle").visible)
            verify(!area.hint)
            mouseMove(area, area.width / 2, area.height / 2)
            tryCompare(area, "hint", true)
        }

        // Title and artist both too long: one of them runs at a time.
        function test_title_and_artist_take_turns() {
            var line = createTemporaryObject(lineMaker, root, {
                status: { song: { title: root.long_, artist: root.long_, album: "Album" } } })
            verify(line, lineMaker.errorString())
            var title = findChild(line, "nowTitle")
            var about = findChild(line, "nowAbout")
            verify(title && about)
            title.pauseMs = about.pauseMs = 100
            title.pace = about.pace = 1
            // Several rounds: who has had its turn must stay put at the next.
            var turns = []
            for (var i = 0; i < 400 && turns.length < 6; i++) {
                wait(20)
                verify(title.offset === 0 || about.offset === 0, "both at once after " + turns)
                var now = title.offset > 0 ? "title" : about.offset > 0 ? "about" : ""
                if (now && now !== turns[turns.length - 1]) {
                    turns.push(now)
                }
            }
            compare(turns.slice(0, 4), ["title", "about", "title", "about"])
        }
    }
}
