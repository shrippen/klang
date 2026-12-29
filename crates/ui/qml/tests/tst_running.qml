import QtQuick
import QtTest
import Kante
import ".."

// `NowLine` with names too long for their place. The running line itself is Kante's
// (`KanteRunningText`), tested there.
Item {
    id: root
    width: 460
    height: 300

    readonly property string long_: "A name far too long for two hundred pixels, and longer still"
    Component {
        id: lineMaker
        NowLine { width: 200 }
    }

    TestCase {
        name: "Running"
        when: windowShown

        function cleanup() {
            KanteStyle.motion = true
            // Off every item of the next test.
            mouseMove(root, root.width - 1, root.height - 1)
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

        // While the artist has the turn, the next song's title does not wait for it.
        function test_another_song_gives_the_title_the_first_turn() {
            function playing(title, at) {
                return { position: at, song: { title: title, artist: root.long_, album: "Album" } }
            }
            var line = createTemporaryObject(lineMaker, root, { status: playing(root.long_, 1) })
            verify(line, lineMaker.errorString())
            var title = findChild(line, "nowTitle")
            var about = findChild(line, "nowAbout")
            title.pauseMs = about.pauseMs = 100
            title.pace = about.pace = 1
            tryVerify(function () { return !title.allowed }, 8000, "the artist never had a turn")
            // A new status of the same song changes nothing.
            line.status = playing(root.long_, 2)
            verify(!title.allowed)
            line.status = playing(root.long_ + " again", 0)
            verify(title.allowed)
            verify(!about.allowed)
        }
    }
}
