.pragma library
.import "lang.js" as Lang

// The DJ: its levels (setting `dj`), its modes (setting `dj-mode`), and why it brought a
// guest (an entry's `guest` in the app's `queue`).

// `songs`: every how many songs is a guest.
var LEVELS = [
    { id: "off", de: "Aus", en: "Off", songs: 0 },
    { id: "rare", de: "Selten", en: "Rare", songs: 6 },
    { id: "sometimes", de: "Manchmal", en: "Sometimes", songs: 4 },
    { id: "often", de: "Oft", en: "Often", songs: 2 }
]

// One row per mode of the player (`DjMode`), in the order shown. `needs`: "sound" for what
// only AudioMuse-AI can do.
var MODES = [
    { id: "discover", de: "Entdecker", en: "Explorer", needs: "",
      saysDe: "Unerhörtes und Bewährtes im Wechsel.",
      saysEn: "Unheard and proven songs take turns." },
    { id: "similar", de: "Ähnlich", en: "Alike", needs: "sound",
      saysDe: "Was klanglich am nächsten ist, egal wie oft gehört.",
      saysEn: "What sounds nearest, however often heard." },
    { id: "same-artist", de: "Gleicher Künstler", en: "Same artist", needs: "",
      saysDe: "Noch ein Song desselben Künstlers.",
      saysEn: "Another song by the same artist." },
    { id: "same-time", de: "Gleiche Zeit", en: "Same time", needs: "sound",
      saysDe: "Ähnliches, höchstens drei Jahre entfernt.",
      saysEn: "Alike, at most three years apart." },
    { id: "bridge", de: "Brücke", en: "Bridge", needs: "",
      saysDe: "Klingt zwischen dem Song davor und danach. Ohne AudioMuse-AI braucht Navidrome dafür ein Klang-Plugin.",
      saysEn: "Sounds between the song before and after. Without AudioMuse-AI, Navidrome needs a sound plugin for it." },
    { id: "mood", de: "Stimmung halten", en: "Keep the mood", needs: "sound",
      saysDe: "Drei Songs, die wie der davor klingen, dann geht die Liste weiter.",
      saysEn: "Three songs that sound like the one before, then the list goes on.",
      atOnce: 3 }
]

// Whether `mode` cannot work: `muse` says if AudioMuse-AI is there.
function locked(mode, muse) {
    return mode.needs === "sound" && !muse
}

// The mode's row, from the app's `settings`; the first where it says nothing known.
function mode(settings) {
    return MODES.find(function (one) { return one.id === settings["dj-mode"] }) || MODES[0]
}

function setMode(app, id) {
    app.setSetting("dj-mode", JSON.stringify(id))
}

// Why some modes are locked.
function lockedWords() {
    var names = MODES.filter(function (one) { return locked(one, false) })
        .map(function (one) { return Lang.t(one.de, one.en) })
    var list = names.slice(0, -1).join(", ") + " " + Lang.t("und", "and") + " " + names[names.length - 1]
    return Lang.t(list + " brauchen AudioMuse-AI.", list + " need AudioMuse-AI.")
}

var REASONS = {
    "never-heard": { de: "nie gehört", en: "never heard" },
    "long-ago": { de: "lange nicht gehört", en: "not heard for long" },
    "loved": { de: "gut bewertet", en: "highly rated" },
    "often": { de: "oft gehört", en: "heard often" },
    "similar": { de: "klingt ähnlich", en: "sounds alike" },
    "same-artist": { de: "gleicher Künstler", en: "same artist" },
    "same-time": { de: "gleiche Zeit", en: "same time" },
    "bridge": { de: "als Brücke", en: "as a bridge" },
    "mood": { de: "gleiche Stimmung", en: "same mood" }
}
// "loved" is a heart or a good rating: the heart is named where there is one.
var HEART = { de: "mit Herz", en: "with a heart" }

// How often guests come at `level` (not off) with the DJ `mode`. A mode with `atOnce` brings
// that many together, after one own song less than the level names.
function often(level, mode) {
    if (!mode.atOnce) {
        return Lang.t("Jeder %1. Song ist ein Gast", "A guest every %1 songs").arg(level.songs)
    }
    var own = level.songs - 1
    if (own === 1) {
        return Lang.t("Nach jedem eigenen Song kommen %1 Gäste", "%1 guests after every song of yours").arg(mode.atOnce)
    }
    return Lang.t("Nach je %1 eigenen Songs kommen %2 Gäste", "%2 guests after every %1 songs of yours")
        .arg(own).arg(mode.atOnce)
}

// The level's place in LEVELS, from the app's `settings`; off where it says nothing.
function at(settings) {
    var found = LEVELS.findIndex(function (level) { return level.id === settings.dj })
    return Math.max(0, found)
}

function set(app, id) {
    app.setSetting("dj", JSON.stringify(id))
}

// "from the DJ, never heard" for a guest of the reason `why`; only "from the DJ" for one
// this window does not know.
function said(why, starred) {
    var from = Lang.t("vom DJ", "from the DJ")
    var reason = why === "loved" && starred ? HEART : REASONS[why]
    return reason ? from + ", " + Lang.t(reason.de, reason.en) : from
}
