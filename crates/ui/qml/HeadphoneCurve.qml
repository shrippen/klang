import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import QtQuick.Dialogs
import Kante
import "eq.js" as Eq
import "lang.js" as Lang

// The headphones' curve on the card "Headphones": on or off, and where it comes from (a
// profile file or OPRA's list). A stage of its own; the equalizer stays as it is. Inactive
// on speakers, its switch off.
//
//   Headphone curve                                   [on]
//   Maker Model · Author, preamp −4.5 dB
//   [Profile from file …] [Find a profile …] [Undo]
ColumnLayout {
    id: curveRows

    /** The KlangApp object. */
    property var app
    /** The limiter is on: it catches what the curve's makeup raises. */
    property bool limited: true
    /** The setting `dsp.headphone-curve`: {name, preamp-db, enabled, bands}. */
    property var curve: ({})
    /** The setting `dsp.hearing` is "headphones". */
    property bool headphones: false
    /** The output device the curve belongs to now, or the last one known; "" while there is
        one for all. */
    property string device: ""
    /** The setting `opra`: the yes to loading OPRA's profiles. */
    property bool agreed: false
    /** Why the rows are inactive on speakers. */
    property string onlyThem: ""

    /** Changes to the sound, {key: value}, that belong together; made for `device`. */
    signal soundSet(string device, var changes)

    readonly property bool chosen: (curve.bands || []).length > 0
    readonly property string name: curve.name || ""
    /** What Undo brings back, {before, name}; null after any other change. */
    property var replaced: null
    /** The search for profiles is open. */
    property bool searching: false
    // A press on the switch or a button is let go, as another device took over.
    property bool held: false
    // The device a button was pressed on, the one the file dialog was opened on and the one
    // a profile is previewed for.
    property var since: null
    property var chooserFor: null
    property var previewFor: null
    // What there is to say of the last profile file; "" for nothing.
    property string said: ""

    function t(de, en) { return Lang.t(de, en) }

    function drop() {
        held = true
        held = false
    }

    function begin() { since = device }

    /** False where the action began on another device than the one there now. */
    function meant() {
        var same = since === null || since === device
        since = null
        return same
    }

    function refused() {
        said = t("Das Profil wurde nicht übernommen, weil jetzt ein anderes Gerät gilt.",
                 "The profile was not applied, because another device is in use now.")
    }

    // The whole curve in one piece, so that it all lands on one device.
    function put(next) {
        soundSet(device, { "dsp.headphone-curve": next })
    }

    // Takes a profile's bands and preamp, named `name`; Undo brings back what was.
    function replace(name, fitted) {
        var before = Object.assign({ name: "", "preamp-db": 0, enabled: false, bands: [] }, curve)
        replaced = { before: replaced ? replaced.before : before, name: name }
        put({ name: name, "preamp-db": fitted.preamp, enabled: true, bands: fitted.bands })
    }

    /** Asks for a profile file. */
    function pick() {
        chooserFor = device
        chooser.open()
    }

    /** Takes the headphone profile in the file at `url`, or says why not. */
    function read(url) {
        since = chooserFor
        if (!meant()) {
            // The dialog was open while the device changed: the choice would go unheard of.
            refused()
            return
        }
        var got = JSON.parse(app.eqFile(Eq.path(url)))
        if (got.error) {
            said = Eq.fault(got, Lang.de)
            return
        }
        var profile = Eq.fitted(got, app)
        said = profile.limited ? [t("Werte außerhalb der Grenzen wurden begrenzt.",
                                    "Values beyond the limits were limited."),
                                  Eq.loweredSaid(profile, Lang.de)].join(" ").trim() : ""
        replace("", profile)
    }

    /** Takes a profile found in OPRA's list, chosen for the device in `previewFor`. */
    function take(hit, profile) {
        // No device remembered never passes.
        var meantFor = previewFor
        // Said once: pressed anew, it is for the device there now.
        previewFor = device
        if (meantFor !== device) {
            refused()
            return
        }
        said = ""
        replace(Eq.named(hit, profile), Eq.fitted(profile, app))
    }

    function undo() {
        if (!meant() || !replaced) {
            return
        }
        var back = replaced.before
        replaced = null
        said = ""
        put(back)
    }

    function worded() {
        if (!chosen) {
            return t("Keine gewählt. Wähle sie hier: aus einer Datei oder über „Profil suchen“.",
                     "None chosen. Choose it here: from a file or with \"Find a profile\".")
        }
        var preamp = curve["preamp-db"] || 0
        return (name || t("Profil aus Datei", "Profile from a file"))
            + t(", Vorverstärkung ", ", preamp ") + Eq.written(Eq.round(preamp, 1), Lang.de) + " dB"
            + (limited || curve.enabled !== true ? "" : "\n" + t(
                "Ohne Limiter gleicht klang die Kurve nur so weit aus, wie Spielraum ist: Sie kann leiser klingen.",
                "Without the limiter klang makes up for the curve only as far as there is room: it may sound quieter."))
    }

    spacing: KanteStyle.unit(8)
    // Changed from elsewhere: there is nothing to undo any more.
    onNameChanged: {
        if (replaced && name !== replaced.name && name !== replaced.before.name) {
            replaced = null
        }
    }
    // Another device: nothing held or replaced is for it.
    onDeviceChanged: {
        replaced = null
        said = ""
    }

    KanteSettingRow {
        objectName: "curveRow"
        Layout.fillWidth: true
        title: curveRows.t("Kopfhörerkurve", "Headphone curve")
        hint: curveRows.worded() + (curveRows.headphones ? "" : "\n" + curveRows.onlyThem)
        KanteSwitch {
            objectName: "curveOn"
            Accessible.name: curveRows.t("Kopfhörerkurve", "Headphone curve")
            enabled: !curveRows.held && curveRows.headphones && curveRows.chosen
            checked: curveRows.headphones && curveRows.chosen && curveRows.curve.enabled === true
            onToggled: curveRows.soundSet(curveRows.device, { "dsp.headphone-curve.enabled": checked })
        }
    }
    Flow {
        Layout.fillWidth: true
        spacing: KanteStyle.unit(8)
        enabled: curveRows.headphones
        KanteButton {
            objectName: "curveFile"
            size: KanteButton.Size.Small
            text: curveRows.t("Profil aus Datei …", "Profile from file …")
            onClicked: curveRows.pick()
        }
        KanteButton {
            objectName: "curveSearch"
            size: KanteButton.Size.Small
            text: curveRows.searching ? curveRows.t("Suche schließen", "Close search")
                                      : curveRows.t("Profil suchen …", "Find a profile …")
            onClicked: curveRows.searching = !curveRows.searching
        }
        KanteButton {
            objectName: "curveUndo"
            size: KanteButton.Size.Small
            emphasis: KanteButton.Emphasis.Primary
            visible: curveRows.replaced !== null
            text: curveRows.t("Rückgängig", "Undo")
            onPressed: curveRows.begin()
            onCanceled: curveRows.since = null
            onClicked: curveRows.undo()
        }
    }

    KanteCallout {
        objectName: "curveSaid"
        Layout.fillWidth: true
        visible: curveRows.said !== ""
        kind: KanteCallout.Kind.Warn
        text: curveRows.said
    }

    Loader {
        Layout.fillWidth: true
        active: curveRows.searching && curveRows.headphones
        visible: active
        sourceComponent: HeadphoneSearch {
            objectName: "headphoneSearch"
            app: curveRows.app
            agreed: curveRows.agreed
            onChose: curveRows.previewFor = curveRows.device
            onApply: function (hit, profile) { curveRows.take(hit, profile) }
        }
    }

    QQC2.Label {
        textFormat: Text.PlainText
        objectName: "curveOpraText"
        Layout.fillWidth: true
        visible: curveRows.name !== ""
        wrapMode: Text.WordWrap
        color: KanteStyle.mutedTextColor
        font: KanteStyle.smallFont
        text: curveRows.t("Profil aus OPRA, CC BY-SA 4.0", "Profile from OPRA, CC BY-SA 4.0")
    }
    // OPRA asks for a link to it beside a profile of its list.
    KanteButton {
        objectName: "curveOpra"
        size: KanteButton.Size.Small
        visible: curveRows.name !== ""
        text: "OPRA"
        Accessible.name: curveRows.t("OPRA auf GitHub öffnen", "Open OPRA on GitHub")
        onClicked: Qt.openUrlExternally(Eq.OPRA_URL)
    }

    FileDialog {
        id: chooser
        objectName: "curveChooser"
        title: curveRows.t("Profil wählen (ParametricEQ.txt)", "Choose a profile (ParametricEQ.txt)")
        nameFilters: [curveRows.t("Textdateien", "Text files") + " (*.txt)",
                      curveRows.t("Alle Dateien", "All files") + " (*)"]
        onAccepted: curveRows.read(selectedFile)
    }
}
