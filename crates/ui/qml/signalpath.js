.pragma library
.import "lang.js" as Lang
.import "magic.js" as Magic
.import "soundpath.js" as Sound

// The words of the sound path (status `path`): a verdict, and four stations, each with what
// it is and why it changes something. The player decides what changes; here only the words.
//
//   file ─▶ transfer ─▶ klang ─▶ (headphone curve) ─▶ output
//   station: {key, label, lines: [text], changes: [text]}
var SEP = " · "
var PERCENT = 100
var NEARLY_FULL = 99.9
var JUST_OVER = 100.1
var STEREO = 2
var DEFAULT_ID = "alsa:default"
var LAYOUT_NAMES = { stereo: "Stereo", stereo21: "2.1", quad: "4.0", surround51: "5.1", surround71: "7.1" }
var TRANSFER_NAMES = { opus: "Opus", mp3: "MP3" }
// Which station names each change.
var STATIONS = { "headphone-curve": "curve", unknown: "file", transcoded: "transfer", shared: "out", dither: "out", rounded: "out" }

/** "unchanged", "decoded" (unchanged from the decoder on), "changed" or "mixed". */
function verdict(path) {
    if (path.origin === "mode") {
        return "mixed"
    }
    if (path.changes.length > 0) {
        return "changed"
    }
    return path.file.samples === "lossy" ? "decoded" : "unchanged"
}

function verdictText(path) {
    return { unchanged: Lang.t("Unverändert", "Unchanged"),
             decoded: Lang.t("Ab Dekoder unverändert", "Unchanged from decoder"),
             changed: Lang.t("Verändert", "Changed"),
             mixed: Lang.t("Gemischt", "Mixed") }[verdict(path)]
}

/** What a screen reader says of the badge. */
function spoken(path) {
    var reasons = path.changes.length
    var count = reasons === 1 ? Lang.t("1 Grund", "1 reason")
        : Lang.t(reasons + " Gründe", reasons + " reasons")
    return Lang.t("Signalweg: ", "Signal path: ") + verdictText(path) + (reasons > 0 ? ", " + count : "")
}

// "80 %". Just short of full, or over it, says so: 0.997 is "99,7 %", never "100 %".
function percent(share) {
    var whole = Math.round(share * PERCENT)
    if (whole !== PERCENT || share === 1) {
        return whole + " %"
    }
    var near = share < 1 ? Math.min(share * PERCENT, NEARLY_FULL) : Math.max(share * PERCENT, JUST_OVER)
    return Sound.num(near, 1) + " %"
}

function channelsText(count) {
    return count + (count === 1 ? Lang.t(" Kanal", " channel") : Lang.t(" Kanäle", " channels"))
}

// The file as decoded: "FLAC · 16 Bit / 44,1 kHz · 2 Kanäle".
function decodedText(file) {
    var rate = Sound.khz(file.rate)
    var depth = file.bits ? file.bits + Lang.t(" Bit", "-bit") + (file.samples === "float" ? Lang.t(" Gleitkomma", " float") : "") + " / " : ""
    return [file.codec || Lang.t("Unbekanntes Format", "Unknown format"), depth + rate, channelsText(file.channels)].join(SEP)
}

function kindText(file) {
    if (file.samples === "lossy") {
        return Lang.t("Verlustbehaftet", "Lossy")
    }
    return file.samples === "unknown" ? "" : Lang.t("Verlustfrei", "Lossless")
}

function fileLines(path, song) {
    if (path.origin === "mode") {
        return [Lang.t("Klänge eines Modus", "Sounds of a mode")]
    }
    var converted = path.changes.indexOf("transcoded") >= 0
    // Converted on the way: the file is what the server lists, not what arrived.
    if (converted && path.origin === "song") {
        return [song && song.file ? Sound.fileText(song.file) : ""]
    }
    return [decodedText(path.file), kindText(path.file)]
}

function transferLines(path) {
    if (path.origin === "radio") {
        return [Lang.t("Live-Stream eines Internetradios", "Live stream of an internet radio")]
    }
    if (path.origin === "mode") {
        return []
    }
    var name = TRANSFER_NAMES[path.transfer.format]
    var asked = name ? Lang.t("Umgewandelt angefragt: ", "Asked converted: ") + name + " " + path.transfer.kbps + " kbit/s"
        : Lang.t("Original angefragt", "Asked as stored")
    var converted = path.changes.indexOf("transcoded") >= 0
    return [asked, converted ? Lang.t("Angekommen: ", "Arrived: ") + decodedText(path.file) : ""]
}

function deviceText(open) {
    if (!open) {
        return ""
    }
    return open.id === DEFAULT_ID ? Lang.t("Standardgerät", "Default device") : open.id
}

function outLines(path, status) {
    var open = status.output
    if (!open) {
        return []
    }
    var how = open.sharing === "exclusive"
        ? [Lang.t("Exklusiv", "Exclusive"), Sound.khz(open.rate), Sound.bits(open.format)].join(", ")
        : Lang.t("Geteilt, ", "Shared, ") + Sound.khz(open.rate)
    var layout = LAYOUT_NAMES[status.layout] || status.layout || ""
    var rounds = open.sharing === "exclusive" && path.file.samples === "lossy" && open.format !== "f32"
    return [deviceText(open), [how, layout].filter(Boolean).join(SEP),
            rounds ? Lang.t("Dekoder-Ausgabe in ganzen Zahlen dieser Tiefe", "Decoder output in whole numbers of this depth") : ""]
}

function channelChange(file) {
    if (file.channels < STEREO) {
        return Lang.t("Mono auf beide Seiten gelegt", "Mono put on both sides")
    }
    return Lang.t(file.channels + " Kanäle zu Stereo gefaltet", file.channels + " channels folded to stereo")
}

function resampledChange(path, status) {
    var to = status.output ? " → " + Sound.khz(status.output.rate) : ""
    return Lang.t("Abtastrate umgerechnet: ", "Sample rate converted: ") + Sound.khz(path.file.rate) + to
}

// At 100 %, or without the control, it is a transition that changes a song's tempo.
function tempoChange(percent) {
    if (percent && percent !== 100) {
        return "Tempo " + percent + " %"
    }
    return Lang.t("Tempo angeglichen", "Tempo matched")
}

// A gain that is added, with its sign: "+4,8 dB".
function made(gain) {
    return (gain > 0 ? "+" : "") + Sound.db(gain)
}

// The words of each change, from {path, dsp, status}.
var WORDS = {
    transcoded: function () { return Lang.t("Der Server schickt eine umgewandelte Datei", "The server sends a converted file") },
    unknown: function () { return Lang.t("Format oder Bittiefe unbekannt", "Format or bit depth unknown") },
    mode: function () { return Lang.t("Ein Modus mischt und platziert die Klänge", "A mode mixes and places the sounds") },
    channels: function (of) { return channelChange(of.path.file) },
    precision: function () { return Lang.t("Feiner als klang rechnet (32-Bit-Gleitkomma)", "Finer than klang computes (32-bit float)") },
    resampled: function (of) { return resampledChange(of.path, of.status) },
    interpolated: function () { return Lang.t("Zwischen den Abtastwerten gelesen (nach Übergang oder Gerätewechsel)",
                             "Read between samples (after a transition or a change of device)") },
    tempo: function (of) { return tempoChange(of.status.tempo) },
    pitch: function () { return Lang.t("Tonhöhe angepasst (ein Halbton)", "Pitch matched (one semitone)") },
    mixing: function () { return Lang.t("Übergang oder weiterer Klang läuft mit", "A transition or another sound plays along") },
    replaygain: function (of) { return "ReplayGain " + Sound.db(of.path.levelDb) },
    fading: function () { return Lang.t("Pegel nicht voll: Blende", "Level not full: fading") },
    preamp: function (of) { return Lang.t("Vorverstärkung ", "Preamp ") + Sound.db(of.dsp["preamp-db"] || 0) },
    "headphone-curve": function (of) {
        var curve = of.dsp["headphone-curve"] || {}
        return Lang.t("Korrigiert die Kopfhörer, Vorverstärkung ", "Corrects the headphones, preamp ")
            + Sound.db(curve["preamp-db"] || 0) + Lang.t(", Ausgleich ", ", makeup ")
            + made(of.path.curveMakeupDb || 0)
    },
    equalizer: function () { return "Equalizer" },
    width: function (of) { return Lang.t("Stereobreite ", "Stereo width ") + percent(of.dsp.width === undefined ? 1 : of.dsp.width) },
    crossfeed: function () { return "Crossfeed" },
    room: function () { return Lang.t("Aus zwei Lautsprechern im Raum, gegen den Kopf gedreht",
                                      "From two speakers in the room, turned against the head") },
    compressor: function () { return Lang.t("Kompressor", "Compressor") },
    magic: function (of) { return Magic.said(of.dsp) },
    upmix: function (of) { return "Upmix " + (LAYOUT_NAMES[of.status.layout] || "") },
    limiter: function () { return Lang.t("Der Limiter hat Spitzen begrenzt", "The limiter turned peaks down") },
    volume: function (of) { return Lang.t("Lautstärke ", "Volume ") + percent(of.path.volume) },
    sleep: function () { return Lang.t("Schlafzeit blendet aus", "The sleep timer fades out") },
    shared: function () { return Lang.t("Geteilte Ausgabe: was der Tonserver (PipeWire) danach tut, weiß klang nicht",
                       "Shared output: klang does not know what the sound server (PipeWire) does next") },
    dither: function () { return Lang.t("16-Bit-Ausgabe: mit Rauschen (Dither) gerundet", "16-bit output: rounded with dither noise") },
    rounded: function () { return Lang.t("Gleitkommawerte auf ganze Zahlen gerundet", "Floating point values rounded to whole numbers") }
}

/** The words of one change. */
function changeText(change, path, settings, status) {
    var words = WORDS[change]
    return words ? words({ path: path, dsp: settings.dsp || {}, status: status }) : change
}

/** The four stations of `path`. */
function stations(path, song, settings, status) {
    var made = [
        { key: "file", label: Lang.t("Datei", "File"), lines: fileLines(path, song) },
        { key: "transfer", label: Lang.t("Übertragung", "Transfer"), lines: transferLines(path) },
        { key: "klang", label: "klang", lines: [] },
        { key: "out", label: Lang.t("Ausgabe", "Output"), lines: outLines(path, status) }
    ]
    // The headphones' curve is a station of its own, there only while it is heard.
    if (path.changes.indexOf("headphone-curve") >= 0) {
        var curve = (settings.dsp || {})["headphone-curve"] || {}
        made.splice(3, 0, { key: "curve", label: Lang.t("Kopfhörerkurve", "Headphone curve"),
                            lines: [curve.name || Lang.t("Profil aus Datei", "Profile from a file")] })
    }
    made.forEach(function (station) {
        station.lines = station.lines.filter(Boolean)
        station.changes = path.changes
            .filter(function (change) { return (STATIONS[change] || "klang") === station.key })
            .map(function (change) { return changeText(change, path, settings, status) })
        if (station.key === "klang" && station.changes.length === 0) {
            station.lines = [Lang.t("klang ändert keine Werte", "klang changes no value")]
        }
    })
    return made
}
