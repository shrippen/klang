.pragma library

// What the service says in English and the window words for the person.

// `NO_KEY_STORE` in klangd's core/settings.rs.
var NO_KEY_STORE = "The password needs a key store, such as KWallet or GNOME Keyring; none answers."
// `NO_NAVIDROME_SET_UP` in klangd's core.rs.
var NOT_SET_UP = "Navidrome is not set up; see the settings"
// How the engine's reasons begin when no sound device can be opened.
var NO_DEVICE = ["audio device: no audio output device found", "audio device: the audio device failed"]

/** `said` in the person's language, other words as they are; "": nothing for a banner. */
function told(said, german) {
    // No error: the greeting and `LoadState` say what is to do.
    if (said === NOT_SET_UP) {
        return ""
    }
    if (said === NO_KEY_STORE && german) {
        return "Das Passwort braucht einen Schlüsselspeicher, z. B. KWallet oder GNOME Keyring; keiner antwortet."
    }
    if (NO_DEVICE.some(function (start) { return said.indexOf(start) === 0 })) {
        return german ? "Kein Tongerät: klang bleibt stumm. Sobald eines da ist, in den Einstellungen unter „Ausgabe“ neu öffnen."
                      : "No sound device: klang stays silent. Once there is one, open it again in the settings under \"Output\"."
    }
    return said
}
