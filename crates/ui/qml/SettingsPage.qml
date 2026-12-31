import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "eq.js" as Eq
import "theme.js" as Theme
import "framerate.js" as Rate
import "connection.js" as Connection
import "volume.js" as Volume

// The settings every mode shares: library, output, sound, mixing, haptics, look.
// All apply at once but the library: after "Connect".
Kirigami.ScrollablePage {
    id: page
    property var app
    property var window

    readonly property var settings: app ? JSON.parse(app.settings) : ({})
    function t(de, en) { return Lang.t(de, en) }
    // The device the equalizer and preamp belong to now, or the last one known while it is
    // not; "" while to none.
    readonly property string soundDevice: get("eq-device", "") || get("eq-left", "")
    readonly property bool soundUnsure: get("eq-left", "") !== ""
    // A key still repeating from before another device moves the preamp no further.
    property bool slipping: false

    function slipped(event) {
        if (slipping && event.isAutoRepeat) {
            return true
        }
        slipping = false
        return false
    }

    // Lets go of what the pointer holds: it is not for the new device.
    onSoundDeviceChanged: {
        slipping = true
        for (var control of [preamp, eqOn]) {
            control.enabled = false
            control.enabled = true
        }
    }
    function setSound(device, changes) { app.setSound(device, JSON.stringify(changes)) }

    // Scrolls to the card `name`, once the page is in and laid out.
    function show(name) {
        if (name === "equalizer") {
            toEqualizer.restart()
        }
    }
    property ScrollLater toEqualizer: ScrollLater { view: page.flickable; item: equalizer }
    function set(key, value) { app.setSetting(key, JSON.stringify(value)) }
    function get(path, fallback) {
        var node = settings
        var parts = path.split(".")
        for (var i = 0; i < parts.length; i++) {
            if (node === undefined || node === null) {
                return fallback
            }
            node = node[parts[i]]
        }
        return node === undefined || node === null ? fallback : node
    }

    readonly property var connection: app ? JSON.parse(app.connection) : ({})
    readonly property var haptikLive: app ? (JSON.parse(app.status).haptik || null) : null
    readonly property var devices: app ? (JSON.parse(app.status).devices || []) : []
    // False when this device's rate has no HRTF: headphones are then heard on speakers.
    // Missing until the player is open, so no warning before it knows.
    readonly property bool binauralMissing: app ? JSON.parse(app.status).binaural === false : false

    function withState(hint, state) { return state === "" ? hint : hint + "\n" + state }

    /** Fills the fields of "own" from a ready scheme; null: back to Kante's grounds. */
    function dress(scheme) {
        if (!scheme) {
            set("theme.scheme", "")
            return
        }
        set("theme", Object.assign({}, settings.theme, {
            scheme: scheme.id, brightness: scheme.light ? "light" : "dark", accent: scheme.accent
        }))
    }
    // Another brightness or tone: the scheme's grounds give way.
    function retint(key, value) {
        if (get("theme.scheme", "") !== "") {
            set("theme.scheme", "")
        }
        set("theme." + key, value)
    }

    /** Intiface's state, live from the haptics, or the problem of the last connect. */
    function haptikSaid() {
        var asked = connection.haptik
        if (!app || !app.ready) {
            return t("Erst die Bibliothek verbinden.", "Connect the library first.")
        }
        if (Connection.failed(asked)) {
            return t("Ungültige Adresse: ", "Bad address: ") + asked.detail
        }
        if (!haptikLive) {
            return t("Aus.", "Off.")
        }
        switch (haptikLive.state) {
        case "connected": return t("Verbunden.", "Connected.")
        case "connecting": return t("Verbindung wird aufgebaut …", "Connecting …")
        }
        return t("Nicht erreichbar: ", "Not reachable: ") + haptikLive.why
            + t(" Neuer Versuch in ", " Next try in ") + haptikLive.retryIn + " s."
    }

    property Wheel pager: Wheel { target: page.flickable }

    // The wheel is the page's: a slider turned in passing would change a setting. Plasma's
    // style takes it in the slider's background, whatever `wheelEnabled` says.
    component PageSlider: QQC2.Slider {
        id: pageSlider
        wheelEnabled: false
        KanteSliderSkin { control: pageSlider }
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.NoButton
            onWheel: function (wheel) { page.pager.turn(wheel) }
        }
    }

    objectName: "settings"
    title: t("Einstellungen", "Settings")
    globalToolBarStyle: Kirigami.ApplicationHeaderStyle.None
    background: Rectangle { color: KanteStyle.backgroundColor }
    KanteScope { target: page }

    // Back to where one came from: the player or a mode.
    header: RowLayout {
        BackButton {
            Layout.margins: Kirigami.Units.smallSpacing
            onClicked: page.window.closeSettings()
        }
        KanteHeading {
            Layout.fillWidth: true
            text: page.title
            elide: Text.ElideRight
        }
    }
    Shortcut {
        sequence: "Escape"
        enabled: page.isCurrentPage
        onActivated: page.window.closeSettings()
    }

    readonly property var layouts: ["stereo", "stereo21", "quad", "surround51", "surround71"]
    readonly property var crossfeeds: ["off", "light", "medium", "strong"]
    readonly property var hearings: ["speakers", "headphones"]
    readonly property var mixModes: ["gapless", "crossfade", "smart"]
    readonly property var loudnesses: ["off", "track", "album", "smart"]
    // How song files come from the server: the setting `transcode` and its label.
    readonly property var transfers: [
        { format: "original", kbps: 128, label: "Original" },
        { format: "opus", kbps: 128, label: "Opus 128" },
        { format: "opus", kbps: 192, label: "Opus 192" },
        { format: "mp3", kbps: 320, label: "MP3 320" }
    ]

    /** The index in `transfers` of the saved setting; -1 (none chosen) if it matches none. */
    function transferIndex() {
        var format = get("transcode.format", "original")
        var kbps = get("transcode.kbps", 128)
        if (format === "original") {
            return 0
        }
        for (var i = 1; i < transfers.length; i++) {
            if (transfers[i].format === format && transfers[i].kbps === kbps) {
                return i
            }
        }
        return -1
    }

    // Two columns once each can hold a setting with its title beside the control. Each stacks
    // its own cards, about equally high; narrow, one column in the order written.
    //
    //   Bibliothek    | Ausgabe
    //   Equalizer     | Klang
    //   Haptik        | Übergänge, Meldungen, Darstellung
    //   Milkdrop      |
    Item {
        id: cards

        readonly property bool two: page.width > Kirigami.Units.gridUnit * 56
        readonly property real gap: Kirigami.Units.gridUnit
        readonly property real column: two ? (width - gap) / 2 : width
        readonly property real second: two ? column + gap : 0
        function under(card) { return card ? card.y + card.height + gap : 0 }

        implicitHeight: under(quitting) - gap
        readonly property var milk: page.window && page.window.milk || null

        Card {
            id: library
            width: cards.column
            title: page.t("Bibliothek", "Library")
            NavidromeRows {
                Layout.fillWidth: true
                app: page.app
            }
            KanteSettingRow {
                objectName: "plainLogin"
                Layout.fillWidth: true
                visible: page.get("navidrome.plain-login", "") !== ""
                title: page.t("Anmeldung über http", "Sign-in over http")
                hint: page.t("Für Playlists nach Regeln und den Hörverlauf erlaubt bei %1. Das Passwort ist dabei im Netz lesbar.", "Allowed for playlists by rules and the listening history at %1. The password can be read in the network.").arg(page.get("navidrome.plain-login", ""))
                KanteButton {
                    objectName: "plainLoginOff"
                    text: page.t("Zurücknehmen", "Take back")
                    onClicked: page.set("navidrome.plain-login", "")
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                title: "AudioMuse-AI"
                hint: page.withState(page.t("Leer: kein Radio, keine Textsuche, keine Mix-Pläne vom Server.", "Empty: no radio, no text search, no mix plans from the server."),
                                     Connection.said(page.connection.audiomuse)
                                     + (Connection.failed(page.connection.audiomuse) && page.connection.navidrome && page.connection.navidrome.state === "ok"
                                        ? page.t(" klang läuft ohne AudioMuse-AI.", " klang runs without AudioMuse-AI.") : ""))
                AddressField {
                    field.objectName: "muse"
                    name: "AudioMuse-AI"
                    check: page.connection.audiomuse
                    value: page.get("audiomuse.url", "")
                    read: page.settings.read || 0
                    onEdited: function (text) { page.set("audiomuse.url", text) }
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("AudioMuse-Token", "AudioMuse token")
                hint: page.t("Das API-Token aus AudioMuse-AI; leer, wenn es keins verlangt. ", "The API token from AudioMuse-AI; empty if it asks for none. ")
                    + (page.connection.keyless === true
                        ? page.t("Kein Schlüsselspeicher antwortet. Das Token gilt vielleicht nur, bis klang beendet wird.", "No key store answers. The token may hold only until klang ends.")
                        : page.t("Liegt im Schlüsselspeicher des Systems.", "Kept in the system's key store."))
                SecretField {
                    objectName: "token"
                    Accessible.name: page.t("AudioMuse-Token", "AudioMuse token")
                    value: page.get("audiomuse.token", "")
                    read: page.settings.read || 0
                    onEdited: function (text) { page.set("audiomuse.token", text) }
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Übertragung", "Transfer")
                hint: page.t("Für langsame Verbindungen: der Server wandelt um. Gilt für Songs, die danach geladen werden.", "For slow connections: the server converts. Applies to songs loaded after the change.")
                KanteSegmented {
                    objectName: "transfer"
                    model: page.transfers.map(function (choice) { return choice.label })
                    currentIndex: page.transferIndex()
                    onActivated: function (index) {
                        var choice = page.transfers[index]
                        page.set("transcode", { "format": choice.format, "kbps": choice.kbps })
                    }
                }
            }
            // The list of the world's radios: agreed to under its explanation, taken back here.
            KanteSettingRow {
                Layout.fillWidth: true
                visible: consent.visible
                title: page.t("Radiosender der Welt", "The world's radio stations")
            }
            RadioConsent {
                id: consent
                objectName: "radioConsent"
                Layout.fillWidth: true
                Layout.bottomMargin: Kirigami.Units.largeSpacing
                visible: !page.get("radio-browser", false)
                app: page.app
            }
            KanteSettingRow {
                objectName: "radioRow"
                Layout.fillWidth: true
                visible: page.get("radio-browser", false)
                title: page.t("Senderliste von Radio Browser", "Radio Browser's station list")
                hint: page.t("Radio Browser und jeder Sender, den du hörst, sehen deine IP-Adresse.", "Radio Browser and every station you listen to see your IP address.")
                KanteSwitch {
                    objectName: "radioSwitch"
                    checked: page.get("radio-browser", false)
                    onToggled: page.set("radio-browser", checked)
                }
            }
            LastRow {
                ConnectRow {
                    width: parent.width
                    app: page.app
                }
            }
        }

        Card {
            id: output
            width: cards.column
            x: cards.second
            y: cards.under(cards.two ? null : library)
            title: page.t("Ausgabe", "Output")
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Lautstärke", "Volume")
                PageSlider {
                    from: 0; to: 1
                    value: page.get("output.volume", Volume.DEFAULT)
                    onMoved: page.set("output.volume", value)
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Kanäle", "Channels")
                hint: page.t("Mehr als zwei: Stereo wird hochgemischt.", "More than two: stereo is upmixed.")
                KanteSegmented {
                    model: ["2.0", "2.1", "4.0", "5.1", "7.1"]
                    currentIndex: Math.max(0, page.layouts.indexOf(page.get("output.layout", "stereo")))
                    onActivated: function (index) { page.set("output.layout", page.layouts[index]) }
                }
            }
            OutputRow {
                Layout.fillWidth: true
                app: page.app
                // `get` answers the fallback for null, which is the default device.
                chosen: page.get("output.device", null)
                onPicked: function (device) { page.set("output.device", device) }
            }
            ExclusiveRow {
                objectName: "exclusiveRow"
                Layout.fillWidth: true
                app: page.app
                chosen: page.get("output.device", null)
                sharing: page.get("output.sharing", "shared")
                onPicked: function (sharing) { page.set("output.sharing", sharing) }
            }
            // Whether the card open alone keeps one rate instead of each song's.
            KanteSettingRow {
                id: ratesRow
                objectName: "ratesRow"
                Layout.fillWidth: true
                visible: page.get("output.sharing", "shared") === "exclusive"
                title: page.t("Immer umrechnen", "Always convert")
                hint: page.t("Aus: Das Gerät wechselt mit jedem Song auf dessen Abtastrate, mit einer kurzen Pause, wenn sie sich ändert. An: ohne Pause, alles in einer Rate.", "Off: the device takes each song's sample rate, with a short pause when it changes. On: no pause, everything at one rate.")
                KanteSwitch {
                    objectName: "alwaysConvert"
                    Accessible.name: ratesRow.title
                    checked: page.get("output.rates", "follow") === "fixed"
                    onToggled: page.set("output.rates", checked ? "fixed" : "follow")
                }
            }
            LastRow {
                KanteSettingRow {
                    width: parent.width
                    title: page.t("Lautheit angleichen", "Level loudness")
                    hint: page.t("ReplayGain. Smart: Album, wenn ein Album läuft, sonst Stück", "ReplayGain. Smart: album while an album plays, else track")
                    KanteSegmented {
                        model: [page.t("Aus", "Off"), page.t("Stück", "Track"), page.t("Album", "Album"), "Smart"]
                        currentIndex: Math.max(0, page.loudnesses.indexOf(page.get("loudness", "smart")))
                        onActivated: function (index) { page.set("loudness", page.loudnesses[index]) }
                    }
                }
            }
        }

        Card {
            id: sound
            width: cards.column
            x: cards.second
            y: cards.under(output)
            title: page.t("Klang", "Sound")
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Vorverstärkung", "Preamp")
                hint: page.t("−%1 bis +%2 dB", "−%1 to +%2 dB").arg(-Eq.MIN_PREAMP).arg(Eq.MAX_PREAMP)
                Row {
                    spacing: KanteStyle.unit(8)
                    QQC2.Label {
                        objectName: "preampValue"
                        textFormat: Text.PlainText
                        anchors.verticalCenter: parent.verticalCenter
                        text: Eq.written(Eq.round(page.get("dsp.preamp-db", 0), 1), Lang.de) + " dB"
                        color: KanteStyle.mutedTextColor
                        font: KanteStyle.smallFont
                    }
                    PageSlider {
                        id: preamp
                        objectName: "preamp"
                        Accessible.name: page.t("Vorverstärkung", "Preamp")
                        from: Eq.MIN_PREAMP; to: Eq.MAX_PREAMP; stepSize: 0.5
                        value: page.get("dsp.preamp-db", 0)
                        onMoved: page.setSound(page.soundDevice, { "dsp.preamp-db": value })
                        Keys.onPressed: function (event) { event.accepted = page.slipped(event) }
                    }
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Stereobreite", "Stereo width")
                hint: page.t("0 mono, 1 unverändert, 2 doppelt so breit", "0 mono, 1 unchanged, 2 twice as wide")
                PageSlider {
                    from: 0; to: 2; stepSize: 0.05
                    value: page.get("dsp.width", 1)
                    onMoved: page.set("dsp.width", value)
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Kopfhörer-Crossfeed", "Headphone crossfeed")
                KanteSegmented {
                    model: [page.t("Aus", "Off"), page.t("Leicht", "Light"), page.t("Mittel", "Medium"), page.t("Stark", "Strong")]
                    currentIndex: Math.max(0, page.crossfeeds.indexOf(page.get("dsp.crossfeed", "off")))
                    onActivated: function (index) { page.set("dsp.crossfeed", page.crossfeeds[index]) }
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Hören über", "Listen on")
                hint: page.get("dsp.hearing", "speakers") === "headphones" && page.binauralMissing
                    ? page.t("Binaurales Hören ist auf diesem Ausgabegerät nicht verfügbar, meist weil es weder mit 44,1 noch mit 48 kHz läuft: Klänge an einem Ort kommen über die Lautsprecher.", "Binaural hearing is not available on this output device, mostly because it runs at neither 44.1 nor 48 kHz: sounds at a place come through the speakers.")
                    : page.t("Kopfhörer: Klänge an einem Ort kommen binaural von dort, auch von hinten und oben.", "Headphones: sounds at a place come binaurally from there, also from behind and above.")
                KanteSegmented {
                    model: [page.t("Lautsprecher", "Speakers"), page.t("Kopfhörer", "Headphones")]
                    currentIndex: Math.max(0, page.hearings.indexOf(page.get("dsp.hearing", "speakers")))
                    onActivated: function (index) { page.set("dsp.hearing", page.hearings[index]) }
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Hochmischen", "Upmix")
                hint: page.t("Spektral: was beide Seiten teilen, geht in die Mitte, der Raum nach hinten.", "Spectral: what both sides share goes to the centre, the room to the rear.")
                KanteSegmented {
                    model: [page.t("Matrix", "Matrix"), page.t("Spektral", "Spectral")]
                    currentIndex: page.get("dsp.upmix.method", "spectral") === "matrix" ? 0 : 1
                    onActivated: function (index) { page.set("dsp.upmix.method", index === 0 ? "matrix" : "spectral") }
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Mitte", "Centre")
                hint: page.t("Wie viel vom Gemeinsamen in den Center geht", "How much of the shared sound goes to the centre")
                PageSlider {
                    from: 0; to: 1
                    value: page.get("dsp.upmix.center", 0.7)
                    onMoved: page.set("dsp.upmix.center", value)
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Nachtmodus", "Night mode")
                hint: page.t("Kompressor: leise Stellen lauter, laute leiser", "Compressor: quiet parts louder, loud ones softer")
                KanteSwitch {
                    checked: page.get("dsp.compressor.enabled", false)
                    onToggled: page.set("dsp.compressor.enabled", checked)
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Klangumgebung der Modi", "Modes' ambience")
                hint: page.t("Ein Modus beginnt mit seinem eigenen Klang; die Musik wartet so lange.", "A mode begins with a sound of its own; the music waits meanwhile.")
                KanteSwitch {
                    checked: page.get("ambience", true)
                    onToggled: page.set("ambience", checked)
                }
            }
            KanteSettingRow {
                id: tempoRow
                Layout.fillWidth: true
                title: page.t("Tempo ändern", "Change the tempo")
                hint: page.t("Ein Knopf in „Jetzt“: 50 bis 200 %, bei gleicher Tonhöhe.", "A button in \"Now\": 50 to 200 %, at the same pitch.")
                KanteSwitch {
                    objectName: "tempoButton"
                    Accessible.name: tempoRow.title
                    checked: page.get("tempo-button", false)
                    onToggled: page.set("tempo-button", checked)
                }
            }
            LastRow {
                KanteSettingRow {
                    width: parent.width
                    title: page.t("Begrenzer", "Limiter")
                    hint: page.t("Verhindert Übersteuern bei Anhebungen und Mixen", "Keeps boosts and mixes from clipping")
                    KanteSwitch {
                        checked: page.get("dsp.limiter.enabled", true)
                        onToggled: page.set("dsp.limiter.enabled", checked)
                    }
                }
            }
        }

        Card {
            id: equalizer
            width: cards.column
            y: cards.under(cards.two ? library : sound)
            title: "Equalizer"
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Eingeschaltet", "Enabled")
                KanteSwitch {
                    id: eqOn
                    objectName: "eqOn"
                    checked: page.get("dsp.eq.enabled", false)
                    onToggled: page.setSound(page.soundDevice, { "dsp.eq.enabled": checked })
                }
            }
            MagicRow {
                onWanted: page.window.openMagic()
            }
            EqDeviceRow {
                Layout.fillWidth: true
                app: page.app
                on: page.get("eq-per-device", true)
                unsure: page.soundUnsure
                never: page.soundDevice === ""
                onToggled: function (on) { page.set("eq-per-device", on) }
            }
            EqEditor {
                objectName: "eqEditor"
                Layout.fillWidth: true
                Layout.topMargin: KanteStyle.unit(12)
                app: page.app
                eq: page.get("dsp.eq", ({}))
                preampDb: page.get("dsp.preamp-db", 0)
                limited: page.get("dsp.limiter.enabled", true)
                device: page.soundDevice
                agreed: page.get("opra", false)
                profileName: page.get("eq-profile", "")
                onSoundSet: function (device, changes) { page.setSound(device, changes) }
            }
        }

        Card {
            id: transitions
            width: cards.column
            x: cards.second
            y: cards.under(cards.two ? sound : equalizer)
            title: page.t("Übergänge", "Transitions")
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Art", "Kind")
                hint: page.t("Smart: im Takt gemischt, wo es passt, sonst überblendet. Ein Album der Reihe nach läuft immer lückenlos.", "Smart: mixed on the beat where it fits, else crossfaded. An album in order always plays gapless.")
                KanteSegmented {
                    model: [page.t("Lückenlos", "Gapless"), page.t("Überblenden", "Crossfade"), "Smart"]
                    currentIndex: Math.max(0, page.mixModes.indexOf(page.get("mix.mode", "smart")))
                    onActivated: function (index) { page.set("mix.mode", page.mixModes[index]) }
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Überblenddauer", "Crossfade length")
                hint: Math.round(page.get("mix.crossfade-s", 6)) + " s"
                PageSlider {
                    from: 1; to: 15; stepSize: 1
                    value: page.get("mix.crossfade-s", 6)
                    onMoved: page.set("mix.crossfade-s", value)
                }
            }
            KanteSettingRow {
                id: tapRow
                objectName: "tapRow"
                Layout.fillWidth: true
                narrow: width < KanteStyle.unit(480)
                title: page.t("Tippen auf einen Song", "Tapping a song")
                hint: page.t("In Alben, Playlists und Songlisten. Die Knöpfe zum Abspielen nehmen weiter alles. Bei „Nur diesen“ folgen danach ähnliche Songs.", "In albums, playlists and song lists. The play buttons still take all. With “Only this one”, similar songs follow.")
                KanteSegmented {
                    objectName: "tapSong"
                    Accessible.name: tapRow.title
                    model: [page.t("Liste ab hier", "List from here"), page.t("Nur diesen", "Only this one")]
                    currentIndex: page.get("tap-plays-one", false) ? 1 : 0
                    onActivated: function (index) { page.set("tap-plays-one", index === 1) }
                }
            }
            LastRow {
                KanteSettingRow {
                    width: parent.width
                    title: page.t("AudioMuse-AI fragen", "Ask AudioMuse-AI")
                    hint: page.t("Den Mix-Plan zuerst vom Server holen", "Get the mix plan from the server first")
                    KanteSwitch {
                        checked: page.get("mix.audiomuse", "ask") === "ask"
                        onToggled: page.set("mix.audiomuse", checked ? "ask" : "never")
                    }
                }
            }
        }

        Card {
            id: notices
            width: cards.column
            x: cards.second
            y: cards.under(transitions)
            title: page.t("Meldungen", "Notifications")
            LastRow {
                KanteSettingRow {
                    width: parent.width
                    title: page.t("Meldung bei neuem Song", "Notify on a new song")
                    hint: page.t("Eine Desktop-Meldung mit Titel, Künstler und Album, solange das Fenster nicht vorn ist; dazu einmal der Hinweis, dass klang ohne Fenster weiterspielt", "A desktop notice with title, artist and album while the window is not in front; also, once, that klang plays on without its window")
                    KanteSwitch {
                        checked: page.get("notify", true)
                        onToggled: page.set("notify", checked)
                    }
                }
            }
        }

        Card {
            id: haptics
            width: cards.column
            y: cards.under(cards.two ? equalizer : notices)
            title: page.t("Haptik", "Haptics")
            KanteSettingRow {
                Layout.fillWidth: true
                title: "Intiface Central"
                hint: page.t("Leer: aus. Z. B. ws://127.0.0.1:12345", "Empty: off. E.g. ws://127.0.0.1:12345")
                KanteTextField {
                    text: page.get("haptics.url", "")
                    onEditingFinished: page.set("haptics.url", text)
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                title: page.t("Haptik-Verbindung", "Haptics connection")
                hint: page.haptikSaid()
                KanteButton {
                    text: page.t("Verbinden", "Connect")
                    enabled: page.app && page.app.ready
                    onClicked: page.app.connectHaptik()
                }
            }
            LastRow {
                KanteSettingRow {
                    width: parent.width
                    title: page.t("Geräte", "Devices")
                    hint: page.devices.length === 0
                        ? page.t("Keine. In Intiface Central nach Geräten suchen lassen.", "None. Let Intiface Central scan for devices.")
                        : page.devices.map(function (d) { return d.name }).join(", ")
                    QQC2.Label {
                        textFormat: Text.PlainText
                        text: page.devices.length
                        color: KanteStyle.mutedTextColor
                    }
                }
            }
        }

        Card {
            id: look
            objectName: "lookCard"
            width: cards.column
            x: cards.second
            y: cards.under(cards.two ? notices : milkdrop)
            title: page.t("Darstellung", "Look")
            // The rows below belong to the style "own" (`theme` in the settings file).
            readonly property int style: Theme.look(page.get("theme.style", "kante"))
            readonly property bool own: style === Theme.OWN
            readonly property bool light: page.get("theme.brightness", "dark") === "light"
            // Four choices beside a title do not fit a narrower card: the control goes below.
            readonly property bool stacked: width < KanteStyle.unit(480)
            KanteSettingRow {
                id: rateRow
                Layout.fillWidth: true
                narrow: look.stacked
                title: page.t("Bilder je Sekunde", "Frames per second")
                hint: page.t("Für 3D-Szenen und Milkdrop. Weniger spart Strom.",
                             "For 3D scenes and Milkdrop. Fewer save power.")
                KanteSegmented {
                    objectName: "frameRate"
                    Accessible.name: rateRow.title
                    model: Rate.CHOICES.map(function (c) { return c === "screen" ? page.t("Bildschirm", "Screen") : c })
                    currentIndex: Rate.CHOICES.indexOf(Rate.choice(page.app.settings))
                    onActivated: function (index) { page.set("frame-rate", Rate.CHOICES[index]) }
                }
            }
            LastRow {
                last: !look.own
                KanteSettingRow {
                    narrow: look.stacked
                    width: parent.width
                    title: page.t("Stil", "Style")
                    KanteSegmented {
                        objectName: "styleChoice"
                        model: ["System", "Kante", page.t("Kante Hell", "Kante Light"), page.t("Eigenes", "Own")]
                        currentIndex: look.style
                        onActivated: function (index) { page.set("theme.style", Theme.STYLES[index]) }
                    }
                }
            }
            // A ready scheme fills brightness and accent and brings its own grounds.
            KanteSettingRow {
                id: schemeRow
                Layout.fillWidth: true
                narrow: look.stacked
                visible: look.own
                title: page.t("Farbschema", "Colour scheme")
                KanteComboBox {
                    objectName: "themeScheme"
                    Accessible.name: schemeRow.title
                    model: [page.t("Keines", "None")].concat(Theme.SCHEMES.map(function (s) { return s.name }))
                    currentIndex: 1 + Theme.SCHEMES.indexOf(Theme.scheme(page.get("theme.scheme", "")))
                    onActivated: function (index) { page.dress(index > 0 ? Theme.SCHEMES[index - 1] : null) }
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                narrow: look.stacked
                visible: look.own
                title: page.t("Helligkeit", "Brightness")
                KanteSegmented {
                    objectName: "themeBrightness"
                    model: [page.t("Dunkel", "Dark"), page.t("Hell", "Light")]
                    currentIndex: look.light ? 1 : 0
                    onActivated: function (index) { page.retint("brightness", index === 1 ? "light" : "dark") }
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                narrow: look.stacked
                visible: look.own
                title: page.t("Akzent", "Accent")
                KanteSwatchPicker {
                    objectName: "themeAccent"
                    // Each as it would be worn.
                    colors: KanteStyle.accentNames.map(function (name) {
                        return KanteStyle.makePalette(look.light ? KanteStyle.Brightness.Light : KanteStyle.Brightness.Dark,
                                                      name, "").accent
                    })
                    names: KanteStyle.accentNames.map(function (name) { return Theme.colourName(name, page.t) })
                    currentIndex: KanteStyle.accentNames.indexOf(page.get("theme.accent", "yellow"))
                    onPicked: function (index) { page.set("theme.accent", KanteStyle.accentNames[index]) }
                }
            }
            KanteSettingRow {
                Layout.fillWidth: true
                narrow: look.stacked
                visible: look.own
                title: page.t("Grundton", "Tone")
                KanteSegmented {
                    objectName: "themeTone"
                    model: KanteStyle.toneNames.map(function (name) { return Theme.toneName(name, page.t) })
                    // A scheme has its own grounds: none is chosen then.
                    currentIndex: page.get("theme.scheme", "") === ""
                        ? KanteStyle.toneNames.indexOf(page.get("theme.tone", "warm")) : -1
                    onActivated: function (index) { page.retint("tone", KanteStyle.toneNames[index]) }
                }
            }
            LastRow {
                visible: look.own
                KanteSettingRow {
                    narrow: look.stacked
                    width: parent.width
                    title: page.t("Akzent aus dem Cover", "Accent from the cover")
                    hint: page.t("Wechselt mit dem Lied. Ohne Farbe im Cover gilt der Akzent oben.",
                                 "Changes with the song. A cover without colour leaves the accent above.")
                    KanteSwitch {
                        objectName: "themeCover"
                        checked: page.get("theme.from", "chosen") === "cover"
                        onToggled: page.set("theme.from", checked ? "cover" : "chosen")
                    }
                }
            }
        }

        MilkdropSettings {
            id: milkdrop
            objectName: "milkSettings"
            app: page.app
            width: cards.column
            y: cards.under(haptics)
            milk: cards.milk
        }

        // Last on the page: it ends the music too.
        ColumnLayout {
            id: quitting
            width: cards.width
            y: Math.max(cards.under(milkdrop), cards.under(look))
            KanteButton {
                objectName: "quit"
                Layout.alignment: Qt.AlignHCenter
                text: page.t("klang beenden", "Quit klang")
                onClicked: page.window.quit()
            }
            QQC2.Label {
                textFormat: Text.PlainText
                objectName: "quitHint"
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                color: KanteStyle.mutedTextColor
                text: page.t("Schließt du nur das Fenster, spielt die Musik weiter.", "Closing only the window lets the music play on.")
            }
        }
    }

    component Card: KanteSettingGroup {}

    // A card's last row: without the line under it, while nothing follows (`last`).
    component LastRow: Item {
        default property alias row: holder.data
        property bool last: true
        Layout.fillWidth: true
        implicitHeight: holder.childrenRect.height - (last ? KanteStyle.borderWidth : 0)
        clip: true
        Item {
            id: holder
            width: parent.width
        }
    }
}
