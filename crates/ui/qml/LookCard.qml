import QtQuick
import QtQuick.Layouts
import Kante
import "theme.js" as Theme
import "framerate.js" as Rate

// The settings' card "Look": frames per second, style and the colours of one's own style.
KanteSettingGroup {
    id: look
    /** The settings page: it reads and sets. */
    required property var page

    /** Fills the fields of "own" from a ready scheme; null: back to Kante's grounds. */
    function dress(scheme) {
        if (!scheme) {
            look.page.set("theme.scheme", "")
            return
        }
        look.page.set("theme", Object.assign({}, look.page.settings.theme, {
            scheme: scheme.id, brightness: scheme.light ? "light" : "dark", accent: scheme.accent
        }))
    }
    // Another brightness or tone: the scheme's grounds give way.
    function retint(key, value) {
        if (look.page.get("theme.scheme", "") !== "") {
            look.page.set("theme.scheme", "")
        }
        look.page.set(key, value)
    }

    title: look.page.t("Darstellung", "Look")
    // The rows below belong to the style "own" (`theme` in the settings file).
    readonly property int style: Theme.look(look.page.get("theme.style", "kante"))
    readonly property bool own: style === Theme.OWN
    readonly property bool light: look.page.get("theme.brightness", "dark") === "light"
    // Four choices beside a title do not fit a narrower card: the control goes below.
    readonly property bool stacked: width < KanteStyle.unit(480)
    KanteSettingRow {
        id: rateRow
        Layout.fillWidth: true
        narrow: look.stacked
        title: look.page.t("Bilder je Sekunde", "Frames per second")
        hint: look.page.t("Für 3D-Szenen und Milkdrop. Weniger spart Strom.",
                     "For 3D scenes and Milkdrop. Fewer save power.")
        KanteSegmented {
            objectName: "frameRate"
            Accessible.name: rateRow.title
            model: Rate.CHOICES.map(function (c) { return c === "screen" ? look.page.t("Bildschirm", "Screen") : c })
            currentIndex: Rate.CHOICES.indexOf(Rate.choice(look.page.app.settings))
            onActivated: function (index) { look.page.set("frame-rate", Rate.CHOICES[index]) }
        }
    }
    LastRow {
        last: !look.own
        KanteSettingRow {
            narrow: look.stacked
            width: parent.width
            title: look.page.t("Stil", "Style")
            KanteSegmented {
                objectName: "styleChoice"
                model: ["System", "Kante", look.page.t("Kante Hell", "Kante Light"), look.page.t("Eigenes", "Own")]
                currentIndex: look.style
                onActivated: function (index) { look.page.set("theme.style", Theme.STYLES[index]) }
            }
        }
    }
    // A ready scheme fills brightness and accent and brings its own grounds.
    KanteSettingRow {
        id: schemeRow
        Layout.fillWidth: true
        narrow: look.stacked
        visible: look.own
        title: look.page.t("Farbschema", "Colour scheme")
        KanteComboBox {
            objectName: "themeScheme"
            Accessible.name: schemeRow.title
            model: [look.page.t("Keines", "None")].concat(Theme.SCHEMES.map(function (s) { return s.name }))
            currentIndex: 1 + Theme.SCHEMES.indexOf(Theme.scheme(look.page.get("theme.scheme", "")))
            onActivated: function (index) { look.dress(index > 0 ? Theme.SCHEMES[index - 1] : null) }
        }
    }
    KanteSettingRow {
        Layout.fillWidth: true
        narrow: look.stacked
        visible: look.own
        title: look.page.t("Helligkeit", "Brightness")
        KanteSegmented {
            objectName: "themeBrightness"
            model: [look.page.t("Dunkel", "Dark"), look.page.t("Hell", "Light")]
            currentIndex: look.light ? 1 : 0
            onActivated: function (index) { look.retint("theme.brightness", index === 1 ? "light" : "dark") }
        }
    }
    KanteSettingRow {
        Layout.fillWidth: true
        narrow: look.stacked
        visible: look.own
        title: look.page.t("Akzent", "Accent")
        KanteSwatchPicker {
            objectName: "themeAccent"
            // Each as it would be worn.
            colors: KanteStyle.accentNames.map(function (name) {
                return KanteStyle.makePalette(look.light ? KanteStyle.Brightness.Light : KanteStyle.Brightness.Dark,
                                              name, "").accent
            })
            names: KanteStyle.accentNames.map(function (name) { return Theme.colourName(name, look.page.t) })
            currentIndex: KanteStyle.accentNames.indexOf(look.page.get("theme.accent", "yellow"))
            onPicked: function (index) { look.page.set("theme.accent", KanteStyle.accentNames[index]) }
        }
    }
    KanteSettingRow {
        Layout.fillWidth: true
        narrow: look.stacked
        visible: look.own
        title: look.page.t("Grundton", "Tone")
        KanteSegmented {
            objectName: "themeTone"
            model: KanteStyle.toneNames.map(function (name) { return Theme.toneName(name, look.page.t) })
            // A scheme has its own grounds: none is chosen then.
            currentIndex: look.page.get("theme.scheme", "") === ""
                ? KanteStyle.toneNames.indexOf(look.page.get("theme.tone", "warm")) : -1
            onActivated: function (index) { look.retint("theme.tone", KanteStyle.toneNames[index]) }
        }
    }
    LastRow {
        visible: look.own
        KanteSettingRow {
            narrow: look.stacked
            width: parent.width
            title: look.page.t("Akzent aus dem Cover", "Accent from the cover")
            hint: look.page.t("Wechselt mit dem Lied. Ohne Farbe im Cover gilt der Akzent oben.",
                         "Changes with the song. A cover without colour leaves the accent above.")
            KanteSwitch {
                objectName: "themeCover"
                checked: look.page.get("theme.from", "chosen") === "cover"
                onToggled: look.page.set("theme.from", checked ? "cover" : "chosen")
            }
        }
    }
}
