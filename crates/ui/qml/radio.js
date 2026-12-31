.pragma library

// Internet radio in words, from `status.onAir`: pure, so a test can read it.
//
//   state      connecting, playing, buffering, retrying, paused, failed
//   why        the player's English reason; shown only translated

// The stations tab's sign, also the picture of a station without one.
var ICON = "radio"

// `list` with the entry at `from` moved to `to`, within the list.
function moved(list, from, to) {
    var out = list.slice()
    var at = Math.max(0, Math.min(out.length - 1, to))
    out.splice(at, 0, out.splice(from, 1)[0])
    return out
}

// The reasons of `klang_live::Broke` and `Refusal` and of the player, as they are written
// there (`(\d+)`: the HTTP status).
var REASONS = [
    { from: /^no connection to the station$/, de: "keine Verbindung zum Sender", en: "no connection to the station" },
    { from: /^the station does not answer in time$/, de: "der Sender antwortet nicht", en: "the station does not answer" },
    { from: /^the station answers HTTP (\d+)$/, de: "der Sender meldet Fehler %1", en: "the station reports error %1" },
    { from: /^the connection was ended$/, de: "die Verbindung wurde beendet", en: "the connection was ended" },
    { from: /^the station is gone \(HTTP (\d+)\)$/, de: "den Sender gibt es nicht mehr (Fehler %1)",
      en: "the station is gone (error %1)" },
    { from: /^klang cannot play this kind of station$/, de: "klang kann diese Art von Sender nicht abspielen",
      en: "klang cannot play this kind of station" },
    { from: /^the station's address is not valid$/, de: "die Adresse des Senders ist ungültig",
      en: "the station's address is not valid" },
    { from: /^no thread to receive the station with$/, de: "das System lässt keinen Empfang zu",
      en: "the system does not allow receiving" },
    { from: /^no such internet radio$/, de: "den Sender gibt es nicht mehr", en: "the station is not there any more" },
    { from: /^the stream keeps breaking off$/, de: "der Datenstrom reißt immer wieder ab",
      en: "the stream keeps breaking off" }
]

// The reason in the person's words; "" for one not listed.
function known(why, german) {
    for (var i = 0; i < REASONS.length; i++) {
        var hit = REASONS[i].from.exec(why)
        if (hit) {
            return (german ? REASONS[i].de : REASONS[i].en).replace("%1", hit[1])
        }
    }
    return ""
}

/** `why` of a status, translated; "" while all is well. */
function reason(why, german) {
    if (!why) {
        return ""
    }
    return known(why, german) || (german ? "der Ton lässt sich nicht abspielen" : "the sound cannot be played")
}

// The names of the stations that were on: a warning about one may outlast it.
var stations = {}

/** A `trouble` line: a station's reason translated, any other line as it is. `station` is
 *  the name of the one on: a reason of it, or of one before, is never left in English. */
function told(trouble, german, station) {
    if (station) {
        stations[station] = true
    }
    // The longest: "Radio" also begins "Radio: One".
    var name = Object.keys(stations).filter(function (one) { return trouble.indexOf(one + ": ") === 0 })
        .sort(function (a, b) { return b.length - a.length })[0]
    if (name) {
        return name + ": " + reason(trouble.substring(name.length + 2), german)
    }
    var at = trouble.lastIndexOf(": ")
    var said = known(at < 0 ? trouble : trouble.substring(at + 2), german)
    return said === "" ? trouble : trouble.substring(0, at + 2 > 1 ? at + 2 : 0) + said
}

/** Why `tuneLive` failed: translated where known, else as the service says it. */
function loadReason(why, german) {
    return known(why, german) || why
}

/** What the state line says; "" while it plays. */
function state(air, german) {
    var why = reason(air.why, german)
    var text = {
        connecting: german ? "Verbindet …" : "Connecting …",
        buffering: german ? "Puffert …" : "Buffering …",
        retrying: german ? "Verbindung verloren, neuer Versuch …" : "Connection lost, trying again …",
        paused: german ? "Pausiert" : "Paused",
        failed: german ? "Fehlgeschlagen" : "Failed"
    }[air.state] || ""
    if (why === "" || (air.state !== "retrying" && air.state !== "failed")) {
        return text
    }
    return text + " (" + why + ")"
}

/** Whether the station is heard, about to be, held or gone: "sounds", "connecting",
 *  "paused" or "failed". */
function kind(air) {
    return { connecting: "connecting", retrying: "connecting", paused: "paused", failed: "failed" }[air.state]
        || "sounds"
}

/** The verb of a sentence about the station: "A station … ". */
function is(air, german) {
    return {
        sounds: german ? "läuft" : "is on",
        connecting: german ? "verbindet sich" : "is connecting",
        paused: german ? "ist angehalten" : "is paused",
        failed: german ? "ist ausgefallen" : "has failed"
    }[kind(air)]
}

/** What runs, else the station's name. */
function title(air) {
    return air.title || air.name
}

// The stations whose notice over a mode was shown, for as long as the program runs.
var noticed = {}

/** Whether the notice of the station `id` was seen. */
function isNoticed(id) {
    return !!noticed[id]
}

/** The notice of the station `id` was read or closed. */
function setNoticed(id) {
    noticed[id] = true
}

/** What `NowLine` says of it: what runs over the name, else the name, once. */
function line(air) {
    return { title: air.title || air.name, artist: air.title ? air.name : "" }
}
