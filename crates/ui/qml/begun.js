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
