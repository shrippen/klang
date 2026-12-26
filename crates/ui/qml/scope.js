.pragma library
.import "visual.js" as Sound

// The maths of the displays that draw the samples themselves (oscilloscope, stereo field).
// Samples are [l, r, l, r, ...], full scale being FULL.

var FULL = 32767
// Frames of one report, and those of the oscilloscope's picture: the rest is room to find
// where it begins, more than one round of 30 Hz at 48 kHz (of 120 Hz at 192 kHz: below that
// a bass may jump there).
var FRAMES = 2048
var SHOWN = 384
// The stereo field draws the last of them, no more than it can glow.
var FIELD = 512
// Every such frame is enough to tell how alike two pictures are.
var COARSE = 4
// Until a report says its rate.
var RATE = 48000

function seconds(rate) {
    return SHOWN / (rate || RATE)
}

// The times to mark in a picture of `ms`: four at most, clear of the "ms" at its right end.
function marks(ms) {
    var step = 2
    while (step * 3 > ms) {
        step /= 2
    }
    return [0, 1, 2, 3].map(function (n) { return n * step })
}

// The mean of both channels per frame, -1..1.
function mids(samples) {
    var out = []
    for (var i = 0; i + 1 < samples.length; i += 2) {
        out.push((samples[i] + samples[i + 1]) / (2 * FULL))
    }
    return out
}

// How alike `mid` from frame `from` on is to the picture `before`; larger is more.
function likeness(mid, from, before) {
    var sum = 0
    for (var i = 0; i < before.length; i += COARSE) {
        var gap = mid[from + i] - before[i]
        sum -= gap * gap
    }
    return sum
}

// Where the picture begins: a frame where `mid` rises through zero and SHOWN frames still
// follow, of several the one most like the picture `before`. A bass with its overtones rises
// often in one round; taking any of them, the picture would jump. 0 without one.
function trigger(mid, before) {
    var best = 0
    var most = -Infinity
    for (var i = 1; i <= mid.length - SHOWN; i++) {
        if (mid[i - 1] >= 0 || mid[i] < 0) {
            continue
        }
        if (!before.length) {
            return i
        }
        var alike = likeness(mid, i, before)
        if (alike > most) {
            most = alike
            best = i
        }
    }
    return best
}

// The picture of the oscilloscope after the picture `before`: SHOWN values -1..1, or none.
function trace(samples, before) {
    var mid = mids(samples)
    var from = trigger(mid, before || [])
    return mid.slice(from, from + SHOWN)
}

// The samples the stereo field draws: the newest FIELD frames.
function newest(samples) {
    return samples.slice(-2 * FIELD)
}

// Where each `step`th frame lies in the stereo field: {x, y} in -1..1, y up. Turned by 45°:
// mono stands upright, left alone leans to the upper left, out of phase lies flat.
function field(samples, step) {
    var out = []
    for (var i = 0; i + 1 < samples.length; i += 2 * step) {
        var l = samples[i] / FULL
        var r = samples[i + 1] / FULL
        out.push({ x: (r - l) / 2, y: (l + r) / 2 })
    }
    return out
}

// +1 the same in both, -1 against each other, 0 unrelated or silent.
function correlation(samples) {
    var both = 0
    var left = 0
    var right = 0
    for (var i = 0; i + 1 < samples.length; i += 2) {
        both += samples[i] * samples[i + 1]
        left += samples[i] * samples[i]
        right += samples[i + 1] * samples[i + 1]
    }
    if (left === 0 || right === 0) {
        return 0
    }
    return Math.max(-1, Math.min(1, both / Math.sqrt(left * right)))
}

// "+0.83", "-1.00".
function signed(value) {
    return (value > 0 ? "+" : "") + value.toFixed(2)
}

// A made-up moment for the still previews: two tones, a little apart between the ears.
function posed() {
    var out = []
    for (var i = 0; i < FRAMES; i++) {
        var t = i / RATE
        var low = 0.45 * Math.sin(2 * Math.PI * 420 * t)
        var high = 0.22 * Math.sin(2 * Math.PI * 1260 * t + 1)
        var wide = 0.18 * Math.sin(2 * Math.PI * 610 * t) + 0.08 * (Sound.hash(i) - 0.5)
        out.push(Math.round((low + high + wide) * FULL), Math.round((low + high - wide) * FULL))
    }
    return out
}
