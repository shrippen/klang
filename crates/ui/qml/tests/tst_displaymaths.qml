import QtQuick
import QtTest
import "../displays.js" as Displays

// The maths behind the displays over the seek slider.
TestCase {
    name: "DisplayMaths"

    function test_an_unknown_display_is_the_waveform() {
        compare(Displays.known("spectrum"), "spectrum")
        compare(Displays.known("scope"), "wave")
        compare(Displays.known(undefined), "wave")
    }

    function test_decibels() {
        fuzzyCompare(Displays.db(1), 0, 0.001)
        fuzzyCompare(Displays.db(0.5), -6.02, 0.01)
        compare(Displays.db(0), Displays.SILENCE_DB)
        compare(Displays.share(-24, -48), 0.5)
        compare(Displays.share(-60, -48), 0)
        compare(Displays.share(3, -48), 1)
    }

    // A VU needle is at 99 % of a step after about 300 ms, up as down.
    function test_the_needle_takes_300_ms() {
        var up = [0, 0]
        for (var i = 0; i < 10; i++) {
            Displays.ballistics(up, 1, 0.03)
        }
        fuzzyCompare(up[0], 0.99, 0.005)
        fuzzyCompare(Displays.ballistics([1, 0], 0, 0.3), 0.01, 0.001)
    }

    // 0 VU is -14 dB; the needle's way grows with the amplitude, +3 VU at the end.
    function test_the_vu_scale() {
        fuzzyCompare(Displays.vuShare(3), 1, 0.001)
        fuzzyCompare(Displays.vuShare(0), 0.708, 0.001)
        fuzzyCompare(Displays.vuDeflection(Math.pow(10, -14 / 20)), 0.708, 0.001)
        compare(Displays.vuDeflection(1), 1)
        compare(Displays.vuDeflection(0), 0)
    }

    function test_peaks_fall() {
        compare(Displays.peak(0.2, 0.8, 0.1), 0.8)
        fuzzyCompare(Displays.peak(0.8, 0.2, 0.5), 0.8 - 0.5 * Displays.PEAK_FALL, 0.001)
        compare(Displays.peak(0.8, 0.7, 10), 0.7)
    }

    function test_bins_and_their_frequencies() {
        compare(Displays.hzShare(30), 0)
        compare(Displays.hzShare(16000), 1)
        fuzzyCompare(Displays.shareHz(Displays.hzShare(4000)), 4000, 0.1)
        verify(Displays.binHz(0) > 30 && Displays.binHz(0) < 40)
        verify(Displays.binHz(31) < 16000 && Displays.binHz(31) > 13000)
        compare(Displays.hzText(31.4), "31 Hz")
        compare(Displays.hzText(4012), "4 kHz")
        compare(Displays.hzText(1460), "1.5 kHz")
        compare(Displays.hzText(13940), "14 kHz")
    }
}
