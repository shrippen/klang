.pragma library
.import "lang.js" as Lang

// The steps of the sound path of a song, from its JSON, the settings and the status. A step is
// {key, label, text}; a step with nothing known is left out. Only the song playing has the
// steps of the player ("klang", "out"): the others are not heard.
//
//   file      FLAC · 16 bit / 44.1 kHz · 2 channels · 900 kbit/s
//   loudness  Track -7.3 dB, peak -0.2 dBFS · Album -6.8 dB, peak 0.0 dBFS
//   klang     Levelled to track · Equalizer · Limiter · Volume 80 %
//   out       5.1 · alsa:default
var SEP = " · "
var KILO = 1000
var PERCENT = 100
var DB_PER_DECADE = 20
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
        quality.push(num(file.rate / KILO, 1).replace(/[.,]0$/, "") + " kHz")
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

function levelling(settings, loud) {
    var mode = settings.loudness
    if (!mode || mode === "off") {
        return ""
    }
    var gain = loud ? (mode === "album" ? loud.albumGain : loud.trackGain) : null
    var name = mode === "album" ? Lang.t("Album-Pegel", "Album level") : Lang.t("Titel-Pegel", "Track level")
    return known(gain) ? name + " " + db(gain) : name
}

// The chain's shaping of the tone: preamp, equalizer, compressor, width.
function toneParts(dsp) {
    var parts = []
    if (dsp.preamp_db) {
        parts.push(Lang.t("Vorverstärkung ", "Preamp ") + db(dsp.preamp_db))
    }
    if (dsp.eq && dsp.eq.enabled) {
        parts.push(Lang.t("Equalizer", "Equalizer"))
    }
    if (dsp.compressor && dsp.compressor.enabled) {
        parts.push(Lang.t("Kompressor", "Compressor"))
    }
    if (known(dsp.width) && dsp.width !== 1) {
        parts.push(Lang.t("Breite ", "Width ") + Math.round(dsp.width * PERCENT) + " %")
    }
    return parts
}

// The chain's placing of the sound: crossfeed, headphones, upmix, limiter.
function roomParts(dsp, status) {
    var parts = []
    if (dsp.crossfeed && dsp.crossfeed !== "off") {
        parts.push(Lang.t("Crossfeed ", "Crossfeed ") + dsp.crossfeed)
    }
    if (dsp.hearing === "headphones") {
        parts.push(status.binaural === false ? Lang.t("Kopfhörer (ohne HRTF)", "Headphones (no HRTF)")
                                             : Lang.t("Kopfhörer, binaural", "Headphones, binaural"))
    }
    if (dsp.upmix && dsp.upmix.layout && dsp.upmix.layout !== "stereo") {
        parts.push("Upmix " + (LAYOUT_NAMES[dsp.upmix.layout] || dsp.upmix.layout))
    }
    if (dsp.limiter && dsp.limiter.enabled) {
        parts.push(Lang.t("Limiter", "Limiter"))
    }
    return parts
}

// What the player does to the sound now, in the order of its chain.
function klangText(settings, status, loud) {
    var dsp = settings.dsp || {}
    var parts = [levelling(settings, loud)].concat(toneParts(dsp), roomParts(dsp, status))
    var volume = settings.output ? settings.output.volume : null
    if (known(volume)) {
        parts.push(Lang.t("Lautstärke ", "Volume ") + Math.round(volume * PERCENT) + " %")
    }
    return parts.filter(function (part) { return part !== "" }).join(SEP)
}

function outText(settings, status) {
    var out = settings.output || {}
    var layout = status.layout || out.layout
    var parts = []
    if (layout) {
        parts.push(LAYOUT_NAMES[layout] || layout)
    }
    parts.push(out.device || Lang.t("Standardgerät", "Default device"))
    return parts.join(SEP)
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
        steps.push({ key: "out", label: Lang.t("Ausgabe", "Output"), text: outText(settings || {}, status || {}) })
    }
    return steps.filter(function (step) { return step.text !== "" })
}
