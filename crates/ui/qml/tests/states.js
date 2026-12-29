.pragma library

// What klangd tells a window in each way to start where nothing loads: the table of
// `every_start_names_why_nothing_loads` (core/tests/first_run.rs).

var SET_UP = "Navidrome is not set up; see the settings"
var AWAY = "Navidrome does not answer; see the settings"
var REFUSED = "Navidrome refuses the user or password; see the settings"
var STORE = "The password needs a key store, such as KWallet or GNOME Keyring; none answers. "
    + "Unlock it, quit klang (Ctrl+Q) and start it again. A typed password must then be entered again."
var UNREAD = "Settings file not read: /x/settings.yaml: not valid settings at line 3, column 9"

var HELD = { kind: "held", path: "/x/settings.yaml" }
var BROKEN = { kind: "unread", path: "/x/settings.yaml",
               why: "/x/settings.yaml: not valid settings at line 3, column 9" }

function row(tag, problem, file, trouble, load) {
    var connection = { navidrome: { state: "failed", problem: problem } }
    if (file) {
        connection.file = file
    }
    return { tag: tag, connection: connection, trouble: trouble, load: load || trouble }
}

var rows = [
    row("first", "missing", null, SET_UP),
    row("first, no store", "missing", null, STORE, SET_UP),
    row("away", "unreachable", null, AWAY),
    row("refused", "rejected", null, REFUSED),
    row("no store, refused", "rejected", null, STORE),
    row("held, away", "unreachable", HELD, AWAY),
    row("held, refused", "rejected", HELD, REFUSED),
    row("held, no address", "missing", HELD, SET_UP),
    row("unread", "unread", BROKEN, UNREAD)
]
