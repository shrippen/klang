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
    /** The output device the equalizer belongs to now; "" while there is one for all. */
    property string device: ""

    signal enabledSet(bool on)
    signal bandsSet(var bands)
    signal preampSet(real db)

    // How long between two writes of the setting while bands move.
    readonly property int saveEveryMs: 100

    readonly property bool on: eq.enabled === true
    property var bands: []
    property int selected: 0
    /** What presets or a profile replaced, {bands, on, preamp?}; null after any other change. */
    property var replaced: null
    property bool unsaved: false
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

    function write() {
        if (!unsaved) {
            return
        }
        unsaved = false
        bandsSet(bands)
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
        if (bands.length >= Eq.MAX_BANDS) {
            return
        }
        selected = bands.length
        change(bands.concat([Eq.added(bands)]))
    }

    function remove(at) {
        if (at < 0 || at >= bands.length) {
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
        said = ""
        replace(Eq.copy(chosenPreset.bands))
    }

    /** Takes the headphone profile in the file at `url`, or says why not. */
    function read(url) {
        var got = JSON.parse(app.eqFile(Eq.path(url)))
        if (got.error) {
            said = Eq.fault(got, Lang.de)
            return
        }
        var profile = Eq.fitted(got)
        replaced = Object.assign({ bands: bands, on: on, preamp: preampDb }, replaced)
        replace(profile.bands)
        preampSet(profile.preamp)
        said = profile.limited ? t("Werte außerhalb der Grenzen wurden begrenzt.",
                                   "Values beyond the limits were limited.") : ""
    }

    // Bands from elsewhere, heard at once and undone by "Undo".
    function replace(next) {
        // Over two presets the person's own bands stay the ones to go back to.
        replaced = replaced || { bands: bands, on: on }
        selected = 0
        show(next)
        if (!on) {
            enabledSet(true)
        }
    }

    function undo() {
        var back = replaced
        replaced = null
        said = ""
        selected = 0
        show(back.bands)
        if (back.preamp !== undefined) {
            preampSet(back.preamp)
        }
        if (back.on !== on) {
            enabledSet(back.on)
        }
    }

    /** One typed value of the chosen band; what is no number leaves it. */
    function typed(key, text) {
        var value = Eq.parsed(text)
        if (!chosen || isNaN(value) || value === chosen[key]) {
            return
        }
        var next = Eq.tidy(chosen)
        next[key] = value
        put(selected, next)
    }

    spacing: KanteStyle.unit(12)
    onEqChanged: follow()
    // What a preset replaced is not for another device.
    // Another device: nothing on its way, held or replaced is for it.
    onDeviceChanged: {
        graph.stop()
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
                onClicked: editor.preset(modelData)
            }
        }
        KanteButton {
            objectName: "eqFromFile"
            size: KanteButton.Size.Small
            text: editor.t("Profil aus Datei …", "Profile from file …")
            onClicked: chooser.open()
        }
        KanteButton {
            objectName: "eqUndo"
            size: KanteButton.Size.Small
            emphasis: KanteButton.Emphasis.Primary
            visible: editor.replaced !== null
            text: editor.t("Rückgängig", "Undo")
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
            onClicked: editor.add()
        }
        KanteButton {
            objectName: "eqRemove"
            text: editor.t("Band entfernen", "Remove band")
            enabled: editor.bands.length > 0
            onClicked: editor.remove(editor.selected)
        }
    }

    FileDialog {
        id: chooser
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
            onHeldChanged: text = held
            Component.onCompleted: text = held
            onEditingFinished: {
                editor.typed(field.key, text)
                text = held
            }
        }
    }
}
