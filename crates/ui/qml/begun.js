.pragma library
.import "lang.js" as Lang

// What the lists of queues laid aside (`begun`) call one of them.
function title(one) {
    switch (one.kind) {
    case "album": return one.named.album
    case "radio": return Lang.t("Radio nach „%1“", "Radio after “%1”").arg(one.named.title)
    default: return Lang.t("%1 Songs", "%1 songs").arg(one.count)
    }
}

const DAY_MS = 86400000

// "from handy, yesterday" for a queue another device saved; "" for one of this device.
// `now` is a Date, `one.changed` Unix seconds.
function origin(one, now) {
    if (!one.from) {
        return ""
    }
    var from = Lang.t("von %1", "from %1").arg(one.from)
    return one.changed ? from + ", " + day(new Date(one.changed * 1000), now) : from
}

// Whole days by the local calendar.
function day(then, now) {
    function midnight(date) {
        return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime()
    }
    var days = Math.round((midnight(now) - midnight(then)) / DAY_MS)
    if (days <= 0) {
        return Lang.t("heute", "today")
    }
    return days === 1 ? Lang.t("gestern", "yesterday")
                      : Lang.t("vor %1 Tagen", "%1 days ago").arg(days)
}
