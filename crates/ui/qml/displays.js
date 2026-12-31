.pragma library
.import "visual.js" as Sound

// The maths of the displays over the seek slider and in the cover: decibels, the needle, falling peaks and the
// spectrum's frequencies.

// The displays one can choose, in the order the popup shows them.
var NAMES = ["wave", "spectrum", "spectrogram", "loudness", "vu", "oscilloscope", "running"]

// klang's own visualizers, and all the cover can show: they first. The stereo field needs a
// square, so only the cover has it.
var VISUALS = ["night", "mountains", "prism", "clock", "milkdrop"]
var COVER = VISUALS.concat(NAMES, ["stereo"])

// A station has sound and no song: these need one (its wave, its bars).
var SONG_ONLY = ["wave", "running", "clock"]

function offered(onStation) {
    return onStation ? COVER.filter(function (name) { return SONG_ONLY.indexOf(name) < 0 }) : COVER
}

// What the cover shows of `name`: on a station, the first visualizer for one that needs a song.
function shownCover(name, onStation) {
    return offered(onStation).indexOf(name) >= 0 ? name : COVER[0]
}

// The VU meter is wider than high: its height in a room of this size.
var VU_SHAPE = 0.62

function heightIn(name, width, height) {
    return name === "vu" ? Math.min(height, width * VU_SHAPE) : height
}

// A stored name, or the waveform for one this build lacks.
function known(name) {
    return NAMES.indexOf(name) >= 0 ? name : NAMES[0]
}

// Stands for silence, below every scale.
var SILENCE_DB = -120

function db(amplitude) {
    return amplitude > 0 ? Math.max(SILENCE_DB, 20 * Math.log(amplitude) / Math.LN10) : SILENCE_DB
}

// Where `value` dB lies between `floor` (0) and 0 dB (1).
function share(value, floor) {
    return Math.max(0, Math.min(1, 1 - value / floor))
}

// A VU meter is at 99 % of a step after about 300 ms: a spring of this rate (1/s).
var VU_RATE = 6.64 / 0.3

// The needle's `state` ([value, speed]) on its way to `target`; returns the value.
function ballistics(state, target, seconds) {
    return Sound.spring(state, target, seconds, VU_RATE)
}

// 0 VU as a level in dB; the scale ends at +3 VU.
var VU_ZERO_DB = -14
var VU_TOP = 3

// The needle's way, 0..1, for a mark in VU: it grows with the amplitude, not with the dB.
function vuShare(vu) {
    return Math.pow(10, (vu - VU_TOP) / 20)
}

// The same for what is heard now, `amplitude` 0..1.
function vuDeflection(amplitude) {
    return Math.min(1, amplitude / Math.pow(10, (VU_ZERO_DB + VU_TOP) / 20))
}

// A held peak falls by this share of the scale a second, reached at this much a second.
var PEAK_FALL = 0.5
var PEAK_PULL = 2

// The player's spectrum (klang-dsp): 32 bins on a log scale, their values dB above a floor.
var BINS = 32
var MIN_HZ = 30
var MAX_HZ = 16000
var SPECTRUM_FLOOR_DB = -70

function hzShare(hz) {
    return Math.log(hz / MIN_HZ) / Math.log(MAX_HZ / MIN_HZ)
}

function shareHz(share) {
    return MIN_HZ * Math.pow(MAX_HZ / MIN_HZ, share)
}

function binHz(bin) {
    return shareHz((bin + 0.5) / BINS)
}

// "31 Hz", "1.5 kHz", "14 kHz".
function hzText(hz) {
    if (hz < 1000) {
        return Math.round(hz) + " Hz"
    }
    var k = hz / 1000
    return (k < 10 ? Math.round(k * 10) / 10 : Math.round(k)) + " kHz"
}
