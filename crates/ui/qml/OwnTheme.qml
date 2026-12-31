import QtQuick
import Kante
import "comingqueue.js" as Coming
import "theme.js" as Theme

// Puts the `theme` setting into Kante while the style is "own": brightness, accent and tone,
// a ready scheme's grounds, the accent from the cover of what plays if wanted. One per program: `KanteStyle` is shared
// by all its windows.
QtObject {
    id: own

    /** The KlangApp object. */
    property var app
    /** The style "own" is chosen. */
    property bool chosen: false
    /** A window shows: only then the accent fades. */
    property bool seen: false
    property alias waitMs: cover.waitMs

    readonly property var theme: (app ? JSON.parse(app.settings).theme : null) || ({})
    readonly property bool fromCover: chosen && theme.from === "cover"
    readonly property var art: {
        if (!fromCover) {
            return null
        }
        // The cover the player's card shows.
        var heard = Coming.heard(JSON.parse(app.status), JSON.parse(app.queue))
        var shown = heard.air || heard.song
        return shown ? shown.cover || null : null
    }
    readonly property int brightness: theme.brightness === "light"
        ? KanteStyle.Brightness.Light : KanteStyle.Brightness.Dark

    // What the cover's accent fades to: its colour, else the chosen one's.
    readonly property color wanted: cover.colour.a > 0 ? cover.colour
        // A scheme's accent is a hex one, the others are Kante's names.
        : String(theme.accent).startsWith("#") ? theme.accent
        : KantePalette.ownAccents[theme.accent] || KantePalette.dark.accent
    property color faded: wanted
    Behavior on faded {
        enabled: own.seen && own.fromCover && KanteStyle.animate
        ColorAnimation { duration: KanteStyle.durationSlow }
    }

    property list<QtObject> parts: [
        CoverAccent {
            id: cover
            app: own.app
            art: own.art
        },
        Binding {
            target: KanteStyle
            property: "ownPalette"
            value: own.chosen ? Theme.dress(KanteStyle, KanteStyle.makePalette(
                own.brightness, own.fromCover ? own.faded : own.theme.accent, own.theme.tone), own.theme.scheme) : null
        }
    ]
}
