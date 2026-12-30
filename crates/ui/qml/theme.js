.pragma library

// The style choice of the settings (`theme.style`), as a number: 0 System, 1 Kante, 2 Kante
// Light are Kante's kinds; "own" is Kante in the colours of the `theme` setting.

var KANTE = 1
var OWN = 3
var STYLES = ["system", "kante", "kante-light", "own"]

// The number of the setting's word; an unknown one is Kante.
function look(word) {
    var at = STYLES.indexOf(word)
    return at < 0 ? KANTE : at
}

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

// The player's card takes on its cover's colour only so far as what stands on it stays
// readable. What is readable: text, muted and accent text 4.5:1, the accent's fill 3:1, on a
// light card as much as Kante's yellow on Leinen. Where the untinted card already gives less,
// the tint may not take more away. The same wherever the colours come from.
var TEXT_RATIO = 4.5
var MARK_RATIO = 3
// Below Kante's own light fill by the rounding of a tinted ground.
var ROUNDING = 0.99
// Above this luminance a card counts as light.
var LIGHT = 0.18
// The tint is taken back in so many steps.
var STEPS = 16

// How far Kante's own yellow stands out on the light ground it is faintest on: about 1.3:1.
function faintest(style, leinen) {
    var grounds = [leinen.ground].concat([leinen.card, leinen.sunken, leinen.dialog]
        .map(function (surface) { return Qt.tint(leinen.ground, surface) }))
    return Math.min.apply(null, grounds.map(function (ground) { return style.contrastOf(leinen.accent, ground) }))
}

// `style`: KanteStyle; `leinen`: KantePalette.light; `most`: the share of `cover` on an easy card.
function cardFill(style, leinen, cover, most) {
    var card = style.cardColor
    var ground = style.backgroundColor
    var base = Qt.tint(ground, card)
    var fill = style.relLum(base) > LIGHT ? ROUNDING * faintest(style, leinen) : MARK_RATIO

    function stands(ink, on) {
        return style.contrastOf(Qt.tint(on, ink), on)
    }
    var inks = [[style.textColor, TEXT_RATIO], [style.mutedTextColor, TEXT_RATIO]]
    inks.push([style.accentTextColor, TEXT_RATIO], [style.accentColor, fill])
    var wanted = inks.map(function (ink) { return [ink[0], Math.min(ink[1], stands(ink[0], base))] })

    // The desktop's card is a sheer film of the text's colour: mixed into that, a black cover
    // would brighten it. There the cover goes into what is seen.
    var onto = style.themed ? card : base
    for (var step = STEPS; step > 0; step--) {
        var tinted = Qt.tint(onto, Qt.alpha(cover, most * step / STEPS))
        var under = Qt.tint(ground, tinted)
        if (wanted.every(function (ink) { return stands(ink[0], under) >= ink[1] })) {
            return tinted
        }
    }
    return card
}
