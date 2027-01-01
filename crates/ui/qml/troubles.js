.pragma library

// What the service says in English and the window words for the person.

// `NO_KEY_STORE` in klangd's core/settings.rs.
var NO_KEY_STORE = "The password needs a key store, such as KWallet or GNOME Keyring; none answers. Unlock it, then press Connect in the settings."
// `NO_NAVIDROME` and `REFUSED` in klangd's core.rs.
var NO_ANSWER = "Navidrome does not answer; see the settings"
var REFUSED = "Navidrome refuses the user or password; see the settings"
// `NO_NAVIDROME_SET_UP` in klangd's core.rs.
var NOT_SET_UP = "Navidrome is not set up; see the settings"
// The engine's reason where no sound device is there (`Error::NoDevice`).
var NO_DEVICE = "audio device: no audio output device found"
// How the engine's other reasons begin where a device does not open.
var NOT_OPENED = ["audio device: the audio device failed: ", "audio device: no exclusive playback: "]
// `Error::Navidrome` with klang-navidrome's `TimedOut`.
var TOO_SLOW = "Navidrome: Navidrome took too long to answer"
// `Error::Navidrome` with klang-navidrome's `Unreachable`.
var UNREACHED = "Navidrome: Navidrome did not answer"
// `NO_SERVER_WAYS` and `PLUGIN_FAILED` in klangd's core/way.rs.
var NO_SERVER_WAYS = "Navidrome finds no ways any more: is its plugin still on?"
var PLUGIN_FAILED = "Navidrome's plugin failed to find a way; the server's log says why"
// How `settings_unread` begins (core/settings.rs).
var UNREAD = "Settings file not read: "
// `NEWER_SERVICE` and `OLDER_SERVICE` in the window's app/wired.rs.
var NEWER_PLAYER = "klang's player is newer than this window. Close the window and start the newly installed klang, or quit klang from its panel symbol (or end the process klangd) and start it again."
var OLDER_PLAYER = "klang's player is older than this window and cannot be replaced. Quit klang from its panel symbol (or end the process klangd) and start it again; if that does not help, install klang again."
// `GONE` and `SILENT` in the window's link.rs; after `GONE` a reason may follow (`Link::dead`).
var GONE = "klang's player stopped; start klang again"
var SILENT = "klang's player does not answer"

// What is worded here: [German, English].
var WORDS = {}
WORDS[NEWER_PLAYER] = ["Der Player von klang ist neuer als dieses Fenster. Fenster schließen und das neu installierte klang starten, oder klang über das Symbol in der Leiste beenden (oder den Prozess klangd) und neu starten.", NEWER_PLAYER]
WORDS[OLDER_PLAYER] = ["Der Player von klang ist älter als dieses Fenster und lässt sich nicht ersetzen. klang über das Symbol in der Leiste beenden (oder den Prozess klangd) und neu starten; hilft das nicht, klang neu installieren.", OLDER_PLAYER]
WORDS[GONE] = ["Der Player von klang ist beendet; starte klang neu", GONE]
WORDS[SILENT] = ["Der Player von klang antwortet nicht", SILENT]
WORDS[NOT_SET_UP] = ["Noch kein Server eingerichtet; siehe Einstellungen.", NOT_SET_UP]
WORDS[NO_KEY_STORE] = ["Das Passwort braucht einen Schlüsselspeicher, z. B. KWallet oder GNOME Keyring; keiner antwortet. Entsperre ihn und drücke dann in den Einstellungen „Verbinden“.", NO_KEY_STORE]
WORDS[NO_ANSWER] = ["Navidrome antwortet nicht; siehe Einstellungen.", NO_ANSWER]
WORDS[TOO_SLOW] = ["Navidrome hat zu lange für die Antwort gebraucht.", TOO_SLOW]
WORDS[UNREACHED] = ["Navidrome antwortet nicht; siehe Einstellungen.", UNREACHED]
WORDS[NO_SERVER_WAYS] = ["Navidrome findet keine Wege mehr: Ist sein Plugin noch an? Danach in den Einstellungen „Verbinden“ drücken.", NO_SERVER_WAYS]
WORDS[PLUGIN_FAILED] = ["Das Plugin in Navidrome ist beim Wegsuchen gescheitert; warum, steht im Protokoll des Servers.", PLUGIN_FAILED]
WORDS[REFUSED] = ["Navidrome lehnt Benutzer oder Passwort ab; siehe Einstellungen.", REFUSED]
WORDS[NO_DEVICE] = ["Kein Tongerät: klang bleibt stumm. Sobald eines da ist, in den Einstellungen unter „Ausgabe“ neu öffnen.",
                    "No sound device: klang stays silent. Once there is one, open it again in the settings under \"Output\"."]

/** `said` in the person's language, other words as they are. `connection` is
 *  `app.connection` (JSON): a file not read is worded with its path. */
function told(said, connection, german) {
    var file = fileOf(connection)
    if (file && file.kind === "unread" && said.indexOf(UNREAD) === 0) {
        return ofFile(file, german)
    }
    if (WORDS.hasOwnProperty(said)) {
        return WORDS[said][german ? 0 : 1]
    }
    if (said.indexOf(GONE + ": ") === 0) {
        return WORDS[GONE][german ? 0 : 1] + said.slice(GONE.length)
    }
    var start = NOT_OPENED.filter(function (start) { return said.indexOf(start) === 0 })[0]
    if (start) {
        return (german ? "Das Tongerät lässt sich nicht öffnen: " : "The sound device cannot be opened: ")
            + said.slice(start.length)
    }
    return said
}

/** `said` as a reason for the banner; "": no error, the greeting and `LoadState` say what is
 *  to do. */
function reason(said, connection, german) {
    return said === NOT_SET_UP ? "" : told(said, connection, german)
}

/** What the banner shows: `words`, and always that a file is not written, neither twice. */
function withFile(words, connection, german) {
    var file = fileOf(connection)
    if (!file) {
        return words
    }
    var unsaved = ofFile(file, german)
    return words === "" || words === unsaved ? unsaved : words + "\n" + unsaved
}

// The words a person closed: every page has a banner of its own, and none shows them anew.
var closed = ""
function close(words) { closed = words }
function forget() { closed = "" }
function isClosed(words) { return words === closed }

function fileOf(connection) {
    return JSON.parse(connection || "{}").file
}

// The sentence of the settings `file` ({kind, path, why}) that is not written.
function ofFile(file, german) {
    if (file.kind === "held") {
        return german ? "Die Datei " + file.path + " gilt, aber nichts wird gespeichert: Sie enthält Zugangsdaten, und kein Schlüsselspeicher (KWallet, GNOME Keyring) nimmt sie an. Entsperre ihn und drücke dann in den Einstellungen „Verbinden“."
                      : file.path + " applies, but nothing is saved: it holds credentials, and no key store (KWallet, GNOME Keyring) takes them. Unlock it, then press Connect in the settings."
    }
    var at = /not valid settings at line (\d+), column (\d+)/.exec(file.why)
    var why = !at ? file.why.replace(file.path + ": ", "")
        : german ? "Fehler in Zeile " + at[1] + ", Spalte " + at[2]
        : "mistake at line " + at[1] + ", column " + at[2]
    return german ? "Die Einstellungsdatei " + file.path + " ist nicht gelesen (" + why + "). Nichts wird gespeichert, bis sie stimmt. Danach in den Einstellungen „Verbinden“ drücken."
                  : "The settings file " + file.path + " is not read (" + why + "). Nothing is saved until it is right. Then press Connect in the settings."
}
