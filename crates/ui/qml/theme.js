.pragma library

// The style choice of the settings (`ui.style`): 0 System, 1 Kante, 2 Kante Light are Kante's
// kinds; "own" is Kante in the colours of the `theme` setting.

var KANTE = 1
var OWN = 3

function kind(style) {
    return style === OWN ? KANTE : style
}

// Kante's names of accents and tones as shown; `t(de, en)` picks the language.
var COLOURS = {
    yellow: ["Gelb", "Yellow"], orange: ["Orange", "Orange"], red: ["Rot", "Red"], violet: ["Violett", "Violet"],
    blue: ["Blau", "Blue"], turquoise: ["Türkis", "Turquoise"], green: ["Grün", "Green"]
}
var TONES = { warm: ["Warm", "Warm"], neutral: ["Neutral", "Neutral"], cool: ["Kühl", "Cool"], green: ["Grün", "Green"] }

function named(table, name, t) {
    var both = table[name]
    return both ? t(both[0], both[1]) : name
}

function colourName(name, t) {
    return named(COLOURS, name, t)
}

function toneName(name, t) {
    return named(TONES, name, t)
}

// Below this much between its strongest and weakest channel (0..1) a colour counts as grey.
var GREY = 0.15

function grey(colour) {
    var channels = [colour.r, colour.g, colour.b]
    return Math.max.apply(null, channels) - Math.min.apply(null, channels) < GREY
}
