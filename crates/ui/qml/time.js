.pragma library

// How klang writes a time, in the player and in every mode.

// "4:08"; an hour and more "1:02:03". Cut to whole seconds, never below "0:00".
function clock(seconds) {
    var whole = Math.max(0, Math.floor(seconds || 0))
    var two = function (n) { return String(n).padStart(2, "0") }
    var minutes = Math.floor(whole / 60)
    if (minutes < 60) {
        return minutes + ":" + two(whole % 60)
    }
    return Math.floor(minutes / 60) + ":" + two(minutes % 60) + ":" + two(whole % 60)
}

// "−1:52": how long the rest of a song lasts, at `ratio` song seconds per second heard (the
// tempo). Of whole seconds, so that at ratio 1 it and the time gone add up to the length.
function left(length, position, ratio) {
    return "−" + clock((Math.floor(length) - Math.floor(position || 0)) / ratio)
}
