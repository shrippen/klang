.pragma library
.import "lang.js" as Lang

// The DJ (setting `dj`): its levels, and why it brought a guest (an entry's `guest` in the
// app's `queue`).

// `songs`: every how many songs is a guest.
var LEVELS = [
    { id: "off", de: "Aus", en: "Off", songs: 0 },
    { id: "rare", de: "Selten", en: "Rare", songs: 6 },
    { id: "sometimes", de: "Manchmal", en: "Sometimes", songs: 4 },
    { id: "often", de: "Oft", en: "Often", songs: 2 }
]

var REASONS = {
    "never-heard": { de: "nie gehört", en: "never heard" },
    "long-ago": { de: "lange nicht gehört", en: "not heard for long" },
    "loved": { de: "gut bewertet", en: "highly rated" },
    "often": { de: "oft gehört", en: "heard often" }
}
// "loved" is a heart or a good rating: the heart is named where there is one.
var HEART = { de: "mit Herz", en: "with a heart" }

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
