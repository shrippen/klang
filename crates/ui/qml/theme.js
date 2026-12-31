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
// What a ratio loses at most as the colour is rounded to 8 bit.
var ROUNDED = 0.05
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

// Ready colour schemes for "own" (`theme.scheme`), from the official palettes (all MIT):
// ground and surfaces, the row chosen, text and muted text, and the accent the choice fills in.
//
//   Kante's tone only tints Kante's surfaces; a scheme brings its own grounds.
var SCHEMES = [
    { id: "catppuccin-mocha", name: "Catppuccin Mocha", light: false, accent: "#cba6f7",
      ground: "#1e1e2e", card: "#313244", sunken: "#11111b", dialog: "#181825", selection: "#313244",
      text: "#cdd6f4", muted: "#a6adc8" },
    { id: "catppuccin-latte", name: "Catppuccin Latte", light: true, accent: "#8839ef",
      ground: "#eff1f5", card: "#e6e9ef", sunken: "#dce0e8", dialog: "#e6e9ef", selection: "#ccd0da",
      text: "#4c4f69", muted: "#5c5f77" },
    { id: "nord", name: "Nord", light: false, accent: "#88c0d0",
      ground: "#2e3440", card: "#3b4252", sunken: "#3b4252", dialog: "#3b4252", selection: "#434c5e",
      text: "#eceff4", muted: "#d8dee9" },
    { id: "tokyo-night", name: "Tokyo Night", light: false, accent: "#7aa2f7",
      ground: "#1a1b26", card: "#292e42", sunken: "#16161e", dialog: "#16161e", selection: "#292e42",
      text: "#c0caf5", muted: "#a9b1d6" },
    { id: "dracula", name: "Dracula", light: false, accent: "#bd93f9",
      ground: "#282a36", card: "#44475a", sunken: "#21222c", dialog: "#21222c", selection: "#44475a",
      text: "#f8f8f2", muted: "#6272a4" },
    { id: "solarized-dark", name: "Solarized Dark", light: false, accent: "#2aa198",
      ground: "#002b36", card: "#073642", sunken: "#002b36", dialog: "#073642", selection: "#073642",
      text: "#93a1a1", muted: "#839496" },
    { id: "solarized-light", name: "Solarized Light", light: true, accent: "#268bd2",
      ground: "#fdf6e3", card: "#eee8d5", sunken: "#eee8d5", dialog: "#eee8d5", selection: "#eee8d5",
      text: "#073642", muted: "#586e75" }
]

function scheme(id) {
    return SCHEMES.filter(function (s) { return s.id === id })[0] || null
}

// `palette` (of `KanteStyle.makePalette`) on the grounds of the scheme `id`. Text and accent
// keep their hue and move in lightness only where they would not read there. An unknown
// scheme, or one of the other brightness, leaves the palette.
function dress(style, palette, id) {
    var s = scheme(id)
    if (!s || s.light !== palette.light) {
        return palette
    }
    var out = Object.assign({}, palette)
    var sheer = function (colour, as) { return Qt.alpha(Qt.color(colour), as.a) }
    out.ground = Qt.color(s.ground)
    out.card = sheer(s.card, palette.card)
    out.sunken = sheer(s.sunken, palette.sunken)
    out.dialog = sheer(s.dialog, palette.dialog)
    out.glass = sheer(s.dialog, palette.glass)
    out.glassDense = sheer(s.dialog, palette.glassDense)
    out.selection = Qt.color(s.selection)

    var dialog = Qt.tint(out.ground, out.dialog)
    var grounds = [out.ground, Qt.tint(out.ground, out.card), Qt.tint(out.ground, out.sunken),
                   dialog, Qt.tint(dialog, out.card), Qt.tint(out.ground, out.glass), out.selection]
    var reads = function (colour, ratio, on) {
        return on.reduce(function (c, ground) { return style.readable(c, ground, ratio) }, Qt.color(colour))
    }
    // Above 4.5 by what rounding to 8 bit may take away.
    var ratio = TEXT_RATIO + ROUNDED
    out.text = reads(s.text, ratio, grounds)
    out.strongText = out.text
    out.mutedText = reads(s.muted, ratio, grounds)
    out.disabledText = out.mutedText
    out.accentText = reads(palette.accentText, ratio, grounds)
    out.focus = out.accentText
    // The signal colours are words too.
    var signals = ["positive", "neutral", "negative", "info", "warning", "tag"]
    signals.forEach(function (role) { out[role] = reads(palette[role], ratio, grounds) })
    out.frame = sheer(s.text, palette.frame)
    out.rule = sheer(s.text, palette.rule)
    // On a light ground the fill, like Kante's yellow, carries its label and needs no more.
    if (!s.light) {
        var fill = reads(palette.accent, MARK_RATIO + ROUNDED, grounds.slice(0, 5))
        out.accent = style.readable(fill, palette.accentForeground, ratio)
    }
    return out
}
