.pragma library

// What the service says in English and the window words for the person.

// `NO_KEY_STORE` in klangd's core/settings.rs.
var NO_KEY_STORE = "The password needs a key store, such as KWallet or GNOME Keyring; none answers. Unlock it, quit klang (Ctrl+Q) and start it again."
// `NO_NAVIDROME_SET_UP` in klangd's core.rs.
var NOT_SET_UP = "Navidrome is not set up; see the settings"
// The engine's reason where no sound device is there (`Error::NoDevice`).
var NO_DEVICE = "audio device: no audio output device found"
// How the engine's other reasons begin where a device does not open.
var NOT_OPENED = ["audio device: the audio device failed: ", "audio device: no exclusive playback: "]
// How klangd begins what it says of a settings file it does not write.
var OF_THE_FILE = ["Settings file not read", "Settings not saved", NO_KEY_STORE]

/** `said` in the person's language, other words as they are; "": nothing for a banner. */
function told(said, german) {
    // No error: the greeting and `LoadState` say what is to do.
    if (said === NOT_SET_UP) {
        return ""
    }
    if (said === NO_KEY_STORE && german) {
        return "Das Passwort braucht einen Schlüsselspeicher, z. B. KWallet oder GNOME Keyring; keiner antwortet. Entsperre ihn, beende klang (Strg+Q) und starte es neu."
    }
    if (said === NO_DEVICE) {
        return german ? "Kein Tongerät: klang bleibt stumm. Sobald eines da ist, in den Einstellungen unter „Ausgabe“ neu öffnen."
                      : "No sound device: klang stays silent. Once there is one, open it again in the settings under \"Output\"."
    }
    var start = NOT_OPENED.filter(function (start) { return said.indexOf(start) === 0 })[0]
    if (start) {
        return (german ? "Das Tongerät lässt sich nicht öffnen: " : "The sound device cannot be opened: ")
            + said.slice(start.length)
    }
    return said
}

/** What keeps the settings `file` ({path, why}) from being written, as a sentence. */
function ofFile(file, german) {
    if (file.why.indexOf("key store: ") === 0) {
        return german ? "Die Datei " + file.path + " gilt, aber nichts wird gespeichert: Sie enthält das Passwort, und kein Schlüsselspeicher (KWallet, GNOME Keyring) nimmt es an. Entsperre ihn, beende klang (Strg+Q) und starte es neu."
                      : file.path + " applies, but nothing is saved: it holds the password, and no key store (KWallet, GNOME Keyring) takes it. Unlock it, quit klang (Ctrl+Q) and start it again."
    }
    var at = /not valid settings at line (\d+), column (\d+)/.exec(file.why)
    var why = !at ? file.why.replace(file.path + ": ", "")
        : german ? "Fehler in Zeile " + at[1] + ", Spalte " + at[2]
        : "mistake at line " + at[1] + ", column " + at[2]
    return german ? "Die Einstellungsdatei " + file.path + " ist nicht gelesen (" + why + "). Nichts wird gespeichert, bis sie stimmt. Danach klang beenden (Strg+Q) und neu starten."
                  : "The settings file " + file.path + " is not read (" + why + "). Nothing is saved until it is right. Then quit klang (Ctrl+Q) and start it again."
}

/** As `told`, with `connection` (`app.connection`, JSON): a file not written says so itself. */
function about(said, connection, german) {
    var file = JSON.parse(connection || "{}").file
    var ofIt = said === "" || OF_THE_FILE.some(function (start) { return said.indexOf(start) === 0 })
    return file && ofIt ? ofFile(file, german) : told(said, german)
}
