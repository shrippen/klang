.pragma library
.import "lang.js" as Lang
.import "magic.js" as Magic

// The steps of the sound path of a song, from its JSON, the settings and the status. A step is
// {key, label, text}; a step with nothing known is left out. Only the song playing has the
// steps of the player ("klang", "out"): the others are not heard.
//
//   file      FLAC · 16 bit / 44.1 kHz · 2 channels · 900 kbit/s
//   loudness  Track -7.3 dB, peak -0.2 dBFS · Album -6.8 dB, peak 0.0 dBFS
//   klang     Track level -7.3 dB · Equalizer · Limiter · Volume 80 % (setting)
//   out       5.1 · alsa:default (setting) · exclusive, 48 kHz, 32-bit
var SEP = " · "
var KILO = 1000
var PERCENT = 100
var DB_PER_DECADE = 20
// The default device's id on ALSA.
var DEFAULT_ID = "alsa:default"
var LAYOUT_NAMES = { stereo: "Stereo", stereo21: "2.1", quad: "4.0", surround51: "5.1", surround71: "7.1" }

function num(value, digits) {
    var text = Number(value).toFixed(digits)
    return Lang.t(text.replace(".", ","), text)
}

function db(value) { return num(value, 1).replace("-", "\u2212") + " dB" }

// A ReplayGain peak is linear; shown as the level it is under full scale.
function peak(linear) {
    return num(DB_PER_DECADE * Math.log(linear) / Math.LN10, 1).replace("-", "\u2212") + " dBFS"
}

function known(value) { return value !== null && value !== undefined }

/** A rate in Hz as "44.1 kHz". */
function khz(rate) { return num(rate / KILO, 1).replace(/[.,]0$/, "") + " kHz" }

/** The samples a device takes (status `output.format`), in words. */
function bits(format) {
    var words = { f32: Lang.t("32 Bit Gleitkomma", "32-bit float"), i32: Lang.t("32 Bit", "32-bit"),
                  i24: Lang.t("24 Bit", "24-bit"), i16: Lang.t("16 Bit", "16-bit") }
    return words[format] || format
}

function fileText(file) {
    if (!file) {
        return ""
    }
    var parts = []
    if (file.format) {
        parts.push(String(file.format).toUpperCase())
    }
    var quality = []
    if (file.depth) {
        quality.push(file.depth + " bit")
    }
    if (file.rate) {
        quality.push(khz(file.rate))
    }
    if (quality.length > 0) {
        parts.push(quality.join(" / "))
    }
    if (file.channels) {
        parts.push(file.channels + Lang.t(file.channels === 1 ? " Kanal" : " Kanäle", file.channels === 1 ? " channel" : " channels"))
    }
    if (file.bitrate) {
        parts.push(file.bitrate + " kbit/s")
    }
    return parts.join(SEP)
}

function side(name, gain, top) {
    var parts = []
    if (known(gain)) {
        parts.push(db(gain))
    }
    if (known(top) && top > 0) {
        parts.push(Lang.t("Spitze ", "peak ") + peak(top))
    }
    return parts.length > 0 ? name + " " + parts.join(", ") : ""
}

function loudnessText(loud) {
    if (!loud) {
        return ""
    }
    return [side(Lang.t("Titel", "Track"), loud.trackGain, loud.trackPeak),
            side("Album", loud.albumGain, loud.albumPeak)]
        .filter(function (part) { return part !== "" }).join(SEP)
}

// The ReplayGain value the player applies: the chosen one, else the other (core/parts.rs).
function levelling(settings, loud) {
    var mode = settings.loudness
    if (!loud || !mode || mode === "off") {
        return ""
    }
    if (mode === "smart") {
        return smartLevelling(loud)
    }
    var own = mode === "album" ? "albumGain" : "trackGain"
    var other = mode === "album" ? "trackGain" : "albumGain"
    var from = known(loud[own]) ? own : other
    if (!known(loud[from])) {
        return ""
    }
    var name = from === "albumGain" ? Lang.t("Album-Pegel", "Album level") : Lang.t("Titel-Pegel", "Track level")
    return name + " " + db(loud[from])
}

// Which of the two values plays is the player's, and it does not say: a number only where
// it cannot be another.
function smartLevelling(loud) {
    var track = known(loud.trackGain)
    var album = known(loud.albumGain)
    if (!track && !album) {
        return ""
    }
    if (!album) {
        return Lang.t("Titel-Pegel", "Track level") + " " + db(loud.trackGain)
    }
    if (!track) {
        return Lang.t("Album-Pegel", "Album level") + " " + db(loud.albumGain)
    }
    var name = Lang.t("Smart-Pegel", "Smart level")
    return loud.trackGain === loud.albumGain ? name + " " + db(loud.trackGain) : name
}

// The chain (dsp/src/chain.rs) in order: preamp, headphones' curve, equalizer, width,
// crossfeed.
function frontParts(dsp) {
    var parts = []
    if (dsp["preamp-db"]) {
        parts.push(Lang.t("Vorverstärkung ", "Preamp ") + db(dsp["preamp-db"]))
    }
    var curve = dsp["headphone-curve"]
    if (dsp.hearing === "headphones" && curve && curve.enabled && curve.bands.length > 0) {
        parts.push(Lang.t("Kopfhörerkurve", "Headphone curve"))
    }
    if (dsp.eq && dsp.eq.enabled) {
        parts.push(Lang.t("Equalizer", "Equalizer"))
    }
    if (known(dsp.width) && dsp.width !== 1) {
        parts.push(Lang.t("Breite ", "Width ") + Math.round(dsp.width * PERCENT) + " %")
    }
    if (dsp.hearing === "headphones" && dsp.crossfeed && dsp.crossfeed !== "off") {
        parts.push("Crossfeed " + dsp.crossfeed)
    }
    return parts
}

// The rest of the chain: compressor, upmix, limiter. The engine upmixes exactly when the
// output layout is not stereo, whatever `dsp.upmix.layout` says (dsp/src/chain.rs). Headphone
// hearing is left out: it acts only on sources placed at a point, which a song is not.
function backParts(dsp, status) {
    var parts = []
    if (dsp.compressor && dsp.compressor.enabled) {
        parts.push(Lang.t("Kompressor", "Compressor"))
    }
    var magic = Magic.said(dsp)
    if (magic !== "") {
        parts.push(magic)
    }
    if (status.layout && status.layout !== "stereo") {
        parts.push("Upmix " + (LAYOUT_NAMES[status.layout] || status.layout))
    }
    if (dsp.limiter && dsp.limiter.enabled) {
        parts.push(Lang.t("Limiter", "Limiter"))
    }
    return parts
}

// What the player does to the sound now, in the order of its chain. The volume is the setting:
// a sleep timer's fade lowers what plays.
function klangText(settings, status, loud) {
    var dsp = settings.dsp || {}
    var parts = [levelling(settings, loud)].concat(frontParts(dsp), backParts(dsp, status))
    var volume = settings.output ? settings.output.volume : null
    if (known(volume)) {
        parts.push(Lang.t("Lautstärke ", "Volume ") + Math.round(volume * PERCENT) + " %" + Lang.t(" (Einstellung)", " (setting)"))
    }
    return parts.filter(function (part) { return part !== "" }).join(SEP)
}

function outText(settings, status, file) {
    var out = settings.output || {}
    var layout = status.layout || out.layout
    var parts = []
    if (layout) {
        parts.push(LAYOUT_NAMES[layout] || layout)
    }
    var open = status.output
    if (open && open.held === "fallback") {
        parts.push(open.id === DEFAULT_ID ? Lang.t("Standardgerät", "Default device") : open.id)
    } else {
        // The device is the setting: a new one applies after the next connect.
        parts.push((out.device || Lang.t("Standardgerät", "Default device")) + Lang.t(" (Einstellung)", " (setting)"))
    }
    if (open && open.rate) {
        var how = open.sharing === "exclusive"
            ? [Lang.t("exklusiv", "exclusive"), khz(open.rate), bits(open.format)].join(", ")
            : Lang.t("geteilt", "shared") + ", " + khz(open.rate)
        parts.push(how + againstFile(open, file))
    }
    return parts.join(SEP)
}

// The output's rate against the song's: klang converts where they differ.
function againstFile(open, file) {
    if (!file || !file.rate) {
        return ""
    }
    if (file.rate !== open.rate) {
        return Lang.t(", umgerechnet von ", ", converted from ") + khz(file.rate)
    }
    return open.sharing === "exclusive" ? Lang.t(", wie die Datei", ", as the file") : ""
}

/** The steps for `song`; `playing` is whether it is the song the player has on. */
function path(song, settings, status, playing) {
    if (!song) {
        return []
    }
    var steps = [
        { key: "file", label: Lang.t("Datei", "File"), text: fileText(song.file) },
        { key: "loudness", label: Lang.t("Lautheit", "Loudness"), text: loudnessText(song.loudness) }
    ]
    if (playing) {
        steps.push({ key: "klang", label: "klang", text: klangText(settings || {}, status || {}, song.loudness) })
        steps.push({ key: "out", label: Lang.t("Ausgabe", "Output"), text: outText(settings || {}, status || {}, song.file) })
    }
    return steps.filter(function (step) { return step.text !== "" })
}
