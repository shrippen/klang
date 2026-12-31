import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import QtQuick.Dialogs
import Kante
import "eq.js" as Eq
import "lang.js" as Lang

// The equalizer: presets, the graph, the chosen band's values. The bands shown are its own
// copy, so the picture follows at once; the settings are set at most 10 times a second.
ColumnLayout {
    id: editor

    /** The KlangApp object. */
    property var app
    /** The setting `dsp.eq`: {enabled, bands}. */
    property var eq: ({})
    property real preampDb: 0
    /** The limiter is on. */
    property bool limited: true
    /** The output device the equalizer belongs to now, or the last one known; "" while there
        is one for all. */
    property string device: ""
    /** The setting `opra`: the yes to loading OPRA's profiles. */
    property bool agreed: false
    /** The setting `eq-profile`: the OPRA profile the equalizer is; "" for none. */
    property string profileName: ""

    /** Changes to the sound, {key: value}, that belong together; made for `device`. */
    signal soundSet(string device, var changes)

    // How long between two writes of the setting while bands move.
    readonly property int saveEveryMs: 100

    readonly property bool on: eq.enabled === true
    property var bands: []
    property int selected: 0
    /** What presets or a profile replaced, {bands, on, profile, preamp?, expect}; null after
        any other change. `expect`: the preamp as they left it. */
    property var replaced: null
    property bool unsaved: false
    /** The search for profiles is open. */
    property bool searching: false
    // The device a button was pressed on, the one the file dialog was opened on and the one
    // a profile is previewed for.
    property var since: null
    property var chooserFor: null
    property var previewFor: null
    // What there is to say of the last profile file; "" for nothing.
    property string said: ""

    readonly property var chosen: bands[selected] || null
    readonly property var frequencies: Eq.frequencies(bands)
    // Drawn as if on: the shape is what one edits.
    readonly property var curve: app && app.eqCurve
        ? JSON.parse(app.eqCurve(JSON.stringify({ enabled: true, bands: bands }), JSON.stringify(frequencies))) : []
    readonly property bool clips: on && !limited && curve.length > 0
        && Math.max.apply(null, curve) + preampDb > 0

    function t(de, en) { return Lang.t(de, en) }

    /** Takes what the settings hold, unless an own change is still on its way. */
    function follow() {
        var stored = Eq.copy(eq.bands)
        if (unsaved || graph.dragging || JSON.stringify(stored) === JSON.stringify(bands)) {
            return
        }
        bands = stored
        selected = Eq.clamp(selected, 0, Math.max(0, bands.length - 1))
    }

    /** A press began: what it does is for the device there now. */
    function begin() { since = device }

    /** False where the action began on another device than the one there now. */
    function meant() {
        var same = since === null || since === device
        since = null
        return same
    }

    function write() {
        if (!unsaved) {
            return
        }
        unsaved = false
        soundSet(device, { "dsp.eq.bands": bands })
    }

    function show(next) {
        bands = next
        unsaved = true
        if (!pace.running) {
            write()
            pace.start()
        }
    }

    function change(next) {
        replaced = null
        said = ""
        show(next)
    }

    function put(at, band) {
        if (at < 0 || at >= bands.length) {
            return
        }
        var next = bands.slice()
        next[at] = Eq.tidy(band)
        change(next)
    }

    function add() {
        if (!meant() || bands.length >= Eq.MAX_BANDS) {
            return
        }
        selected = bands.length
        change(bands.concat([Eq.added(bands)]))
    }

    function remove(at) {
        if (!meant() || at < 0 || at >= bands.length) {
            return
        }
        var focused = graph.handleAt(at) && graph.handleAt(at).activeFocus
        var next = bands.slice()
        next.splice(at, 1)
        selected = Math.max(0, Math.min(at, next.length - 1))
        change(next)
        // The handle that had the keys is gone with the last one.
        if (focused && next.length > 0) {
            graph.handleAt(selected).forceActiveFocus()
        }
    }

    function preset(chosenPreset) {
        if (!meant()) {
            return
        }
        said = ""
        replace(Eq.copy(chosenPreset.bands), {})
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
            said = t("Das Profil wurde nicht übernommen, weil jetzt ein anderes Gerät gilt.",
                     "The profile was not applied, because another device is in use now.")
            return
        }
        var got = JSON.parse(app.eqFile(Eq.path(url)))
        if (got.error) {
            said = Eq.fault(got, Lang.de)
            return
        }
        var profile = Eq.fitted(got, app)
        replaced = Object.assign({ bands: bands, on: on, profile: profileName, preamp: preampDb }, replaced)
        said = profile.limited ? [t("Werte außerhalb der Grenzen wurden begrenzt.",
                                    "Values beyond the limits were limited."),
                                  Eq.loweredSaid(profile.lowered, Lang.de)].join(" ").trim() : ""
        replace(profile.bands, { "dsp.preamp-db": profile.preamp })
    }

    /** Takes a profile found in OPRA's list, chosen for the device in `previewFor`. */
    function take(hit, profile) {
        // No device remembered never passes.
        var meantFor = previewFor
        // Said once: pressed anew, it is for the device there now.
        previewFor = device
        if (meantFor !== device) {
            said = t("Das Profil wurde nicht übernommen, weil jetzt ein anderes Gerät gilt.",
                     "The profile was not applied, because another device is in use now.")
            return
        }
        var fitted = Eq.fitted(profile, app)
        replaced = Object.assign({ bands: bands, on: on, profile: profileName, preamp: preampDb }, replaced)
        said = ""
        replace(fitted.bands, { "dsp.preamp-db": fitted.preamp, "eq-profile": Eq.named(hit, profile) })
    }

    // Bands from elsewhere, heard at once and undone by "Undo".
    function replace(next, changes) {
        // Over two presets the person's own bands stay the ones to go back to.
        replaced = replaced || { bands: bands, on: on, profile: profileName }
        selected = 0
        if (!on) {
            changes["dsp.eq.enabled"] = true
        }
        var preamp = changes["dsp.preamp-db"]
        replaced.expect = preamp === undefined ? preampDb : preamp
        whole(next, changes)
    }

    // Sent at once and in one piece, so that it all lands on one device. Last in an action:
    // the answer may show another device.
    function whole(next, changes) {
        pace.stop()
        unsaved = false
        bands = next
        changes["dsp.eq.bands"] = next
        soundSet(device, changes)
    }

    function undo() {
        if (!meant() || !replaced) {
            return
        }
        var back = replaced
        replaced = null
        said = ""
        selected = 0
        var changes = {}
        if (back.preamp !== undefined) {
            changes["dsp.preamp-db"] = back.preamp
        }
        if (back.on !== on) {
            changes["dsp.eq.enabled"] = back.on
        }
        if (back.profile !== "") {
            changes["eq-profile"] = back.profile
        }
        whole(back.bands, changes)
    }

    /** One typed value of the chosen band; what is no number leaves it. */
    function typed(key, text) {
        var value = Eq.parsed(text)
        if (!meant() || !chosen || isNaN(value) || value === chosen[key]) {
            return
        }
        var next = Eq.tidy(chosen)
        next[key] = value
        put(selected, next)
    }

    spacing: KanteStyle.unit(12)
    onEqChanged: follow()
    // Changed by hand: as with the bands, there is nothing to undo any more.
    onPreampDbChanged: {
        if (replaced && Math.abs(preampDb - replaced.expect) > Eq.DB_SLACK) {
            replaced = null
        }
    }
    // Another device: nothing on its way, held or replaced is for it.
    onDeviceChanged: {
        graph.stop()
        kind.popup.close()
        pace.stop()
        unsaved = false
        replaced = null
        said = ""
        follow()
    }
    Component.onCompleted: follow()

    Timer {
        id: pace
        interval: editor.saveEveryMs
        onTriggered: {
            if (editor.unsaved) {
                editor.write()
                pace.start()
            }
        }
    }

    Flow {
        Layout.fillWidth: true
        spacing: KanteStyle.unit(8)
        Repeater {
            model: Eq.PRESETS
            delegate: KanteButton {
                required property var modelData
                objectName: "preset-" + modelData.id
                size: KanteButton.Size.Small
                text: editor.t(modelData.de, modelData.en)
                onPressed: editor.begin()
                onCanceled: editor.since = null
                onClicked: editor.preset(modelData)
            }
        }
        KanteButton {
            objectName: "eqFromFile"
            size: KanteButton.Size.Small
            text: editor.t("Profil aus Datei …", "Profile from file …")
            onClicked: editor.pick()
        }
        KanteButton {
            objectName: "eqSearch"
            size: KanteButton.Size.Small
            text: editor.searching ? editor.t("Suche schließen", "Close search")
                                   : editor.t("Profil suchen …", "Find a profile …")
            onClicked: editor.searching = !editor.searching
        }
        KanteButton {
            objectName: "eqUndo"
            size: KanteButton.Size.Small
            emphasis: KanteButton.Emphasis.Primary
            visible: editor.replaced !== null
            text: editor.t("Rückgängig", "Undo")
            onPressed: editor.begin()
            onCanceled: editor.since = null
            onClicked: editor.undo()
        }
    }

    KanteCallout {
        objectName: "eqFileSaid"
        Layout.fillWidth: true
        visible: editor.said !== ""
        kind: KanteCallout.Kind.Warn
        text: editor.said
    }

    Loader {
        Layout.fillWidth: true
        active: editor.searching
        visible: active
        sourceComponent: HeadphoneSearch {
            objectName: "headphoneSearch"
            app: editor.app
            agreed: editor.agreed
            onChose: editor.previewFor = editor.device
            onApply: function (hit, profile) { editor.take(hit, profile) }
        }
    }

    QQC2.Label {
        textFormat: Text.PlainText
        objectName: "eqProfile"
        Layout.fillWidth: true
        visible: editor.profileName !== ""
        wrapMode: Text.WordWrap
        text: editor.t("Profil: ", "Profile: ") + editor.profileName
            + editor.t(" · aus OPRA, CC BY-SA 4.0", " · from OPRA, CC BY-SA 4.0")
    }
    // OPRA asks for a link to it beside a profile of its list.
    KanteButton {
        objectName: "eqProfileOpra"
        size: KanteButton.Size.Small
        visible: editor.profileName !== ""
        text: "OPRA"
        Accessible.name: editor.t("OPRA auf GitHub öffnen", "Open OPRA on GitHub")
        onClicked: Qt.openUrlExternally(Eq.OPRA_URL)
    }

    EqGraph {
        id: graph
        objectName: "eqGraph"
        Layout.fillWidth: true
        bands: editor.bands
        curve: editor.curve
        frequencies: editor.frequencies
        selected: editor.selected
        dimmed: !editor.on
        onPicked: function (index) { editor.selected = index }
        onMoved: function (at, band) { editor.put(at, band) }
        onRemoved: function (at) { editor.remove(at) }
        onReleased: editor.write()
    }

    KanteCallout {
        objectName: "eqClips"
        Layout.fillWidth: true
        visible: editor.clips
        kind: KanteCallout.Kind.Warn
        text: editor.t("Die Anhebung kann übersteuern: Vorverstärkung senken oder den Begrenzer einschalten.",
                       "The boost can clip: lower the preamp or turn the limiter on.")
    }

    Flow {
        Layout.fillWidth: true
        spacing: KanteStyle.unit(12)
        visible: editor.chosen !== null

        Field {
            label: editor.t("Art von Band ", "Kind of band ") + (editor.selected + 1)
            KanteComboBox {
                id: kind
                objectName: "eqKind"
                Accessible.name: parent.label
                model: Eq.KINDS.map(function (k) { return editor.t(k.de, k.en) })
                currentIndex: editor.chosen ? Eq.KINDS.map(function (k) { return k.id }).indexOf(editor.chosen.kind) : -1
                onActivated: function (index) {
                    var next = Eq.tidy(editor.chosen)
                    next.kind = Eq.KINDS[index].id
                    editor.put(editor.selected, next)
                }
            }
        }
        NumberField {
            objectName: "eqHz"
            label: editor.t("Frequenz (Hz)", "Frequency (Hz)")
            key: "hz"
        }
        NumberField {
            objectName: "eqGain"
            label: editor.t("Verstärkung (dB)", "Gain (dB)")
            key: "gain-db"
            enabled: editor.chosen !== null && Eq.hasGain(editor.chosen.kind)
        }
        NumberField {
            objectName: "eqQ"
            label: editor.t("Güte (Q)", "Q")
            key: "q"
        }
    }

    Flow {
        Layout.fillWidth: true
        Layout.bottomMargin: KanteStyle.unit(12)
        spacing: KanteStyle.unit(8)
        KanteButton {
            objectName: "eqAdd"
            text: editor.t("Band hinzufügen", "Add band")
            enabled: editor.bands.length < Eq.MAX_BANDS
            onPressed: editor.begin()
            onCanceled: editor.since = null
            onClicked: editor.add()
        }
        KanteButton {
            objectName: "eqRemove"
            text: editor.t("Band entfernen", "Remove band")
            enabled: editor.bands.length > 0
            onPressed: editor.begin()
            onCanceled: editor.since = null
            onClicked: editor.remove(editor.selected)
        }
    }

    FileDialog {
        id: chooser
        objectName: "eqChooser"
        title: editor.t("Profil wählen (ParametricEQ.txt)", "Choose a profile (ParametricEQ.txt)")
        nameFilters: [editor.t("Textdateien", "Text files") + " (*.txt)",
                      editor.t("Alle Dateien", "All files") + " (*)"]
        onAccepted: editor.read(selectedFile)
    }

    // A value with its name above.
    component Field: Column {
        property string label
        spacing: KanteStyle.unit(4)
        QQC2.Label {
            textFormat: Text.PlainText
            text: parent.label
            color: KanteStyle.mutedTextColor
            font: KanteStyle.smallFont
        }
    }

    component NumberField: Field {
        id: field
        property string key
        KanteTextField {
            id: input
            width: KanteStyle.unit(120)
            Accessible.name: field.label
            readonly property string held: editor.chosen ? Eq.written(editor.chosen[field.key], Lang.de) : ""
            // Set, not bound: typing would end a binding.
            // The device the typing began on: two may hold the same value.
            property var since: null
            onHeldChanged: {
                since = null
                text = held
            }
            Component.onCompleted: text = held
            onTextEdited: since = since === null ? editor.device : since
            onEditingFinished: {
                editor.since = since
                since = null
                editor.typed(field.key, text)
                text = held
            }
        }
    }
}
