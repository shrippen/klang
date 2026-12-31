import QtQuick
import QtTest
import "../running.js" as Running

// The maths of the running waveform: levels, the axis of a lane, the lanes of a mix, the jumps.
TestCase {
    name: "RunningMaths"

    function test_the_levels_are_read_from_their_characters() {
        compare(Running.levels("A/"), [0, 1])
        compare(Running.decoded({ rate: 0, low: "", mid: "", high: "" }), null)
    }

    function test_a_lane_runs_at_its_own_speed_outside_its_points() {
        var lane = { points: [[0, 100], [10, 120]] }

        compare(Running.axisOf(lane, 110), 5)
        compare(Running.axisOf(lane, 90), -10)
        compare(Running.axisOf(lane, 130), 20)
        compare(Running.secondOf(lane, 5), 110)
        compare(Running.secondOf(lane, -2), 98)
    }

    function mix() {
        return { from: { id: "a", title: "A" }, to: { id: "b", title: "B" },
                 path: [[0, 190, 4], [10, 200, 12]] }
    }

    // Until the mix the axis is the song's own seconds; the next one's entry lies at its
    // start, and its speeds bend the line.
    function test_before_the_mix_the_axis_is_the_songs() {
        var status = { song: { id: "a", title: "A", duration: 200 }, position: 185, next: { mix: mix() } }

        var scene = Running.scene(status, 4, 8)

        compare(scene.now, 185)
        compare(scene.lanes.length, 2)
        compare(Running.axisOf(scene.lanes[0], 190), 190)
        compare(Running.axisOf(scene.lanes[1], 4), 190)
        compare(Running.axisOf(scene.lanes[1], 12), 200)
    }

    function test_a_mix_out_of_sight_shows_the_song_alone() {
        var status = { song: { id: "a", title: "A", duration: 200 }, position: 100, next: { mix: mix() } }

        compare(Running.scene(status, 4, 8).lanes.length, 1)
    }

    // After the change the lanes keep their places around the head.
    function test_after_the_mix_both_stay_where_they_were() {
        var before = { song: { id: "a", title: "A", duration: 200 }, position: 190, next: { mix: mix() } }
        var after = { song: { id: "b", title: "B", duration: 180 }, position: 4, mixed: mix() }

        var old = Running.scene(before, 4, 8)
        var now = Running.scene(after, 4, 8)

        compare(now.lead.id, "b")
        compare(Running.axisOf(now.lanes[1], 4) - now.now, Running.axisOf(old.lanes[1], 4) - old.now)
        compare(Running.axisOf(now.lanes[0], 195) - now.now, Running.axisOf(old.lanes[0], 195) - old.now)
    }

    function test_the_song_before_leaves_once_it_is_out_of_view() {
        var after = { song: { id: "b", title: "B", duration: 180 }, position: 30, mixed: mix() }

        var scene = Running.scene(after, 4, 8)

        compare(scene.lanes.length, 1)
        compare(scene.now, 30)
    }

    // The song coming in glides back to its tempo for long after the mix: the one gone out
    // leaves with the mix, not with the glide.
    function test_the_song_before_leaves_with_the_mix_not_with_the_glide() {
        var glide = mix()
        glide.path = [[0, 182, 4], [8, 190, 12], [40, 190, 46]]
        var after = { song: { id: "b", title: "B", duration: 180 }, position: 30, mixed: glide }

        var scene = Running.scene(after, 4, 8)

        compare(scene.lanes.length, 1)
    }

    function test_an_arrow_goes_to_the_next_bar_line() {
        var bars = [0, 2, 4, 6]

        compare(Running.barStep(bars, 2.1, 1), 4)
        compare(Running.barStep(bars, 4.2, -1), 2)
        compare(Running.barStep(bars, 1, -1), 0)
        compare(Running.barStep(bars, 6, 1), 11)
        compare(Running.barStep([], 3, -1), 0)
    }

    function test_the_zoom_stays_between_4_and_30_seconds() {
        compare(Running.zoomed(4, 1), 4)
        compare(Running.zoomed(30, -1), 30)
        fuzzyCompare(Running.zoomed(10, -1), 12.5, 0.001)
    }

    function test_times_and_bars() {
        compare(Running.clock(65.9), "1:05")
        compare(Running.barAt([0, 2, 4], 3), 2)
        compare(Running.barAt([2], 1), 0)
    }
}
