.pragma library
// The sound cards as the settings offer them. ALSA lists many technical entries, several
// with the same name: sound servers come first, direct hardware access last.

/** The silent device of test runs: never offered, only shown when it is set. */
var SILENT = "alsa:null"

/** The PCM's name of an id, e.g. "hdmi" of "alsa:hdmi:CARD=NVidia,DEV=0". */
function pcm(id) {
    return id.split(":")[1] || ""
}

function rank(id) {
    var name = pcm(id)
    if (["pipewire", "default", "pulse", "jack"].indexOf(name) >= 0) {
        return 0
    }
    var ranks = [/^sysdefault$/, /^hdmi$/, /^(front|iec958|surround\d+)$/, /^plughw$/, /^hw$/]
    for (var i = 0; i < ranks.length; i++) {
        if (ranks[i].test(name)) {
            return i + 1
        }
    }
    return ranks.length + 1
}

/** What tells entries of one card apart, e.g. "5.1" of surround51. */
function way(id, de) {
    var name = pcm(id)
    var surround = name.match(/^surround(\d)(\d)$/)
    if (surround) {
        return surround[1] + "." + surround[2]
    }
    var words = {
        sysdefault: de ? "Standard der Karte" : "card default",
        front: de ? "Front" : "front",
        iec958: "S/PDIF",
        hw: de ? "direkt" : "direct",
        plughw: de ? "direkt, mit Umwandlung" : "direct, converted"
    }
    return words[name] || name
}

/** How often each label appears. */
function tally(rows) {
    var seen = {}
    rows.forEach(function (row) { seen[row.label] = (seen[row.label] || 0) + 1 })
    return seen
}

/** [{id, label}]: the default (id null) first, then `list` (the property `outputs`) in order;
 *  a `chosen` device that is not offered comes last. */
function choices(list, chosen, de) {
    var rows = list.filter(function (one) { return one.id !== SILENT })
        .map(function (one) { return { id: one.id, label: one.name } })
    rows.sort(function (a, b) {
        return rank(a.id) - rank(b.id) || a.label.localeCompare(b.label) || a.id.localeCompare(b.id)
    })

    var names = tally(rows)
    rows.forEach(function (row) {
        if (names[row.label] > 1) {
            row.label += " · " + way(row.id, de)
        }
    })
    var still = tally(rows)
    rows.forEach(function (row) {
        if (still[row.label] > 1) {
            row.label += " (" + row.id + ")"
        }
    })

    var all = [{ id: null, label: de ? "Standardgerät" : "Default device" }].concat(rows)
    if (chosen === SILENT) {
        all.push({ id: chosen, label: (de ? "Stumm" : "Silent") + " (" + chosen + ")" })
    } else if (chosen !== null && !rows.some(function (row) { return row.id === chosen })) {
        all.push({ id: chosen, label: chosen })
    }
    return all
}

/** Whether `chosen` is a real device the list does not have. */
function missing(list, chosen) {
    return chosen !== null && chosen !== SILENT && !list.some(function (one) { return one.id === chosen })
}
