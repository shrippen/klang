.pragma library

// The maths of klang's own visualizers: smoothing, bands of the spectrum, stable noise.

var BINS = 32

function zeros(n) {
    var out = []
    for (var i = 0; i < n; i++) {
        out.push(0)
    }
    return out
}

function clamp(value) {
    return Math.max(0, Math.min(1, value))
}

// `value` on its way to `target` after `seconds`: `up` and `down` are the time constants.
function follow(value, target, seconds, up, down) {
    var tau = target > value ? up : down
    return target + (value - target) * Math.exp(-seconds / tau)
}

// The spectrum where `share` (0 lows, 1 highs) lies, between its bins.
function sample(spectrum, share) {
    var at = clamp(share) * (BINS - 1)
    var low = Math.floor(at)
    var high = Math.min(BINS - 1, low + 1)
    return (spectrum[low] || 0) * (1 - at + low) + (spectrum[high] || 0) * (at - low)
}

// The mean of the bins of band `index` of `count`.
function band(spectrum, index, count) {
    var from = Math.floor(index * BINS / count)
    var to = Math.max(from + 1, Math.floor((index + 1) * BINS / count))
    var sum = 0
    for (var i = from; i < to; i++) {
        sum += spectrum[i] || 0
    }
    return sum / (to - from)
}

// 0..1, the same for the same `n`: window lights, stars, rocks.
function hash(n) {
    var x = Math.sin(n * 127.1 + 311.7) * 43758.5453
    return x - Math.floor(x)
}

// `state` ([value, speed]) on its way to `target` as a critically damped spring of `rate`
// (1/s): position and speed stay continuous, whatever the frame time. Returns the value.
function spring(state, target, seconds, rate) {
    var off = state[0] - target
    var decay = Math.exp(-rate * seconds)
    var pull = (state[1] + rate * off) * seconds
    state[1] = (state[1] - rate * pull) * decay
    state[0] = target + (off + pull) * decay
    return state[0]
}

// A good looking made-up moment, for the still previews: 32 bins, `shift` moves through it.
function posedSpectrum(shift) {
    var out = []
    for (var i = 0; i < BINS; i++) {
        var t = i / (BINS - 1)
        out.push(clamp(0.72 - 0.42 * t + 0.16 * Math.sin(t * 17 + shift) + 0.14 * (hash(i + 5) - 0.5)))
    }
    return out
}
var POSED_LEVEL = 0.2
var POSED_LOW = 0.6
