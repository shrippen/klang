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
