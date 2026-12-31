.pragma library
.import "range.js" as Range
// The equalizer's limits, presets and the maps between its values and words. A band is as
// in the settings: {kind, hz, "gain-db", q}.

var MIN_HZ = 20
var MAX_HZ = 20000
// The graph's range and a band's: more would be hard on the ears and the limiter.
var MAX_DB = 12
var MIN_Q = 0.1
var MAX_Q = 12
var MAX_BANDS = 10
// The preamp a profile file may set: far down, but no louder than the slider goes.
var MIN_PREAMP = -30
var MAX_PREAMP = 6
// What two levels may differ by and still be the same, in dB.
var DB_SLACK = 0.01
// Frequencies the curve is asked at, besides the bands' own.
var CURVE_POINTS = 120
// What the keyboard moves: a semitone, an octave's third with Shift, half a dB, a fifth of q.
var HZ_STEP = Math.pow(2, 1 / 12)
var HZ_LEAP = Math.pow(2, 1 / 3)
var DB_STEP = 0.5
var Q_STEP = 1.2
// Frequencies labelled on the graph.
var HZ_MARKS = [20, 100, 1000, 10000, 20000]
var DB_MARKS = [12, 6, 0, -6, -12]

// Where the profiles found come from, and their licence.
var OPRA_URL = "https://github.com/opra-project/OPRA"
var OPRA_LICENSE_URL = "https://creativecommons.org/licenses/by-sa/4.0/"

var KINDS = [
    { id: "peak", de: "Glocke", en: "Peak" },
    { id: "low-shelf", de: "Tiefenregler", en: "Low shelf" },
    { id: "high-shelf", de: "Höhenregler", en: "High shelf" },
    { id: "low-pass", de: "Tiefpass", en: "Low pass" },
    { id: "high-pass", de: "Hochpass", en: "High pass" },
    { id: "notch", de: "Kerbe", en: "Notch" }
]

function band(kind, hz, gain, q) {
    return { kind: kind, hz: hz, "gain-db": gain, q: q }
}

var PRESETS = [
    { id: "neutral", de: "Neutral", en: "Neutral", bands: [
        band("low-shelf", 100, 0, 0.7), band("peak", 1000, 0, 1), band("high-shelf", 8000, 0, 0.7)] },
    { id: "bass", de: "Mehr Bass", en: "More bass", bands: [
        band("low-shelf", 110, 5, 0.7), band("peak", 250, -1, 1)] },
    { id: "treble", de: "Mehr Höhen", en: "More treble", bands: [
        band("high-shelf", 6000, 4, 0.7)] },
    { id: "voice", de: "Stimme", en: "Voice", bands: [
        band("high-pass", 80, 0, 0.7), band("peak", 250, -2, 1), band("peak", 2500, 3, 1)] },
    { id: "quiet", de: "Leise hören", en: "Quiet listening", bands: [
        band("low-shelf", 120, 6, 0.7), band("peak", 1000, -1, 0.7), band("high-shelf", 7000, 4, 0.7)] }
]

/** Pass and notch filters have no gain. */
function hasGain(kind) {
    return kind === "peak" || kind === "low-shelf" || kind === "high-shelf"
}

var clamp = Range.clamp

function round(value, digits) {
    var scale = Math.pow(10, digits)
    return Math.round(value * scale) / scale
}

/** A band within the limits, its values rounded (the service keeps them as f32). */
function tidy(b) {
    return band(b.kind, round(clamp(b.hz, MIN_HZ, MAX_HZ), 1),
                round(clamp(b["gain-db"], -MAX_DB, MAX_DB), 1), round(clamp(b.q, MIN_Q, MAX_Q), 2))
}

function copy(bands) {
    return (bands || []).map(tidy)
}

/** Where `hz` lies on the logarithmic axis, 0 to 1. */
function across(hz) {
    return Math.log(hz / MIN_HZ) / Math.log(MAX_HZ / MIN_HZ)
}

function hzAt(share) {
    return MIN_HZ * Math.pow(MAX_HZ / MIN_HZ, clamp(share, 0, 1))
}

/** The curve's frequencies: evenly on the axis, and each band's own, so no narrow one is missed. */
function frequencies(bands) {
    var list = []
    for (var i = 0; i < CURVE_POINTS; i++) {
        list.push(hzAt(i / (CURVE_POINTS - 1)))
    }
    bands.forEach(function (b) { list.push(b.hz) })
    return list.sort(function (a, b) { return a - b })
}

/** A new band where the fewest are: the middle of the widest gap on the axis. */
function added(bands) {
    var at = [0].concat(bands.map(function (b) { return across(b.hz) }).sort(function (a, b) { return a - b }), [1])
    var best = 0
    for (var i = 1; i < at.length - 1; i++) {
        if (at[i + 1] - at[i] > at[best + 1] - at[best]) {
            best = i
        }
    }
    return tidy(band("peak", hzAt((at[best] + at[best + 1]) / 2), 0, 1))
}

/** e.g. "1,5" with a comma, or "1.5"; NaN for what is no number. */
function parsed(text) {
    var plain = text.trim().replace(",", ".")
    return plain === "" ? NaN : Number(plain)
}

/** `value` as the language writes it. */
function written(value, de) {
    var text = String(value)
    return de ? text.replace(".", ",") : text
}

function kindName(kind, de) {
    var found = KINDS.filter(function (k) { return k.id === kind })[0]
    return found ? (de ? found.de : found.en) : kind
}

/** e.g. "Peak, 1000 Hz, +3 dB, Q 1". */
function said(b, de) {
    var parts = [kindName(b.kind, de), written(b.hz, de) + " Hz"]
    if (hasGain(b.kind)) {
        parts.push((b["gain-db"] > 0 ? "+" : "") + written(b["gain-db"], de) + " dB")
    }
    parts.push("Q " + written(b.q, de))
    return parts.join(", ")
}

/** A file URL as its path. */
function path(url) {
    return decodeURIComponent(String(url).replace(/^file:\/\//, ""))
}

/** The highest point of `bands` with `preamp`, in dB, from the service's curve. */
function peak(app, bands, preamp, hz) {
    var curve = JSON.parse(app.eqCurve(JSON.stringify({ enabled: true, bands: bands }), JSON.stringify(hz)))
    return Math.max.apply(null, curve) + preamp
}

/** What a profile read by `eqFile` holds within the limits: {bands, preamp, limited, lowered, louder}.
    A cut limited to 12 dB may leave the sum louder than the profile: the preamp goes down by
    as much (`lowered`, in dB); `louder`: it cannot go that far down. `app` gives the curve. */
function fitted(profile, app) {
    var bands = copy(profile.bands)
    var preamp = round(clamp(profile.preamp, MIN_PREAMP, MAX_PREAMP), 1)
    var moved = profile.bands.some(function (b, i) {
        return Math.abs(b.hz - bands[i].hz) > 0.1 || Math.abs(b["gain-db"] - bands[i]["gain-db"]) > 0.1
            || Math.abs(b.q - bands[i].q) > 0.01
    })
    var limited = moved || Math.abs(profile.preamp - preamp) > 0.1
    var lowered = 0
    var louder = false
    if (limited && app) {
        var hz = frequencies(profile.bands.concat(bands))
        var over = peak(app, bands, preamp, hz) - peak(app, profile.bands, profile.preamp, hz)
        if (over > DB_SLACK) {
            var wanted = Math.floor((preamp - over + DB_SLACK) * 10) / 10
            louder = wanted < MIN_PREAMP
            var down = Math.max(MIN_PREAMP, wanted)
            lowered = round(preamp - down, 1)
            preamp = down
        }
    }
    return { bands: bands, preamp: preamp, limited: limited, lowered: lowered, louder: louder }
}

/** What to say of the preamp of a `fitted` profile; "" where it was not to be lowered. */
function loweredSaid(fit, de) {
    var by = written(fit.lowered, de) + " dB"
    if (fit.louder) {
        return de ? "Die Vorverstärkung lässt sich nicht weit genug senken (tiefstens " + MIN_PREAMP
                    + " dB): Es bleibt trotzdem lauter als im Profil."
                  : "The preamp cannot go low enough (" + MIN_PREAMP + " dB at least): it is still louder than in the profile."
    }
    if (!(fit.lowered > 0)) {
        return ""
    }
    return de ? "Die Vorverstärkung wurde um " + by + " gesenkt, damit nichts lauter wird als im Profil."
              : "The preamp was lowered by " + by + ", so nothing gets louder than in the profile."
}

/** The name of a found profile as the settings keep it, who made it among it. */
function named(hit, profile) {
    var of = hit.vendor + " " + hit.model + " · " + profile.author
    return profile.details === "" ? of : of + " (" + profile.details + ")"
}

// The kinds OPRA has beyond klang's profiles; another one is named as it came.
var LEFT_KINDS = {
    "low_pass": { de: "Tiefpass", en: "low pass" },
    "high_pass": { de: "Hochpass", en: "high pass" },
    "band_pass": { de: "Bandpass", en: "band pass" },
    "band_stop": { de: "Kerbe", en: "notch" }
}

function leftKind(kind, de) {
    if (!LEFT_KINDS.hasOwnProperty(kind)) {
        return kind
    }
    return de ? LEFT_KINDS[kind].de : LEFT_KINDS[kind].en
}

/** What of a found profile ({cut, unknown}) the equalizer does not take; "" for all of it. */
function leftOut(profile, limited, de) {
    var parts = []
    if (profile.cut > 0) {
        parts.push(de ? "Filter über die " + MAX_BANDS + " Bänder hinaus entfallen: " + profile.cut + "."
                      : "Filters beyond the " + MAX_BANDS + " bands are left out: " + profile.cut + ".")
    }
    if (profile.unknown.length > 0) {
        parts.push((de ? "Nicht unterstützte Filterarten entfallen: " : "Unsupported kinds of filter are left out: ")
                   + profile.unknown.map(function (kind) { return leftKind(kind, de) }).join(", ") + ".")
    }
    if (limited) {
        parts.push(de ? "Werte außerhalb der Grenzen wurden begrenzt." : "Values beyond the limits were limited.")
    }
    return parts.join(" ")
}

/** Why `eqFile` took nothing, {error, detail}, as a sentence. */
function fault(said, de) {
    var what = {
        "read": de ? "Die Datei lässt sich nicht lesen." : "The file cannot be read.",
        "size": de ? "Die Datei ist zu groß für ein Profil." : "The file is too large for a profile.",
        "no-filters": de ? "Keine Filter darin. Erwartet wird eine ParametricEQ.txt."
                         : "No filters in it. A ParametricEQ.txt is expected.",
        "too-many": de ? said.detail + " Filter, klang hat " + MAX_BANDS + " Bänder."
                       : said.detail + " filters; klang has " + MAX_BANDS + " bands.",
        "kind": de ? "Unbekannte Filterart: " + said.detail : "Unknown kind of filter: " + said.detail,
        "line": de ? "Zeile " + said.detail + " ist nicht lesbar." : "Line " + said.detail + " cannot be read."
    }
    return what[said.error] || what.read
}
