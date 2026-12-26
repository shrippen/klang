import QtQuick
import QtQuick.Layouts
import Kante
import "outputs.js" as Outputs
import "lang.js" as Lang

// The output device: the default or one of this computer's sound cards. The list is asked
// for as the settings open, and again on the button.
KanteSettingRow {
    id: row

    /** The KlangApp object. */
    property var app
    /** The setting `output.device`; null is the default. */
    property var chosen: null

    signal picked(var device)

    // The id of the load that is waited for.
    property int request: 0
    // A list has come at least once: only then can a device be missed.
    property bool listed: false
    property bool loading: false
    property string failure: ""

    readonly property var list: app ? JSON.parse(app.outputs) : []
    readonly property var choices: Outputs.choices(list, chosen, Lang.de)
    readonly property bool gone: listed && Outputs.missing(list, chosen)

    function load() {
        loading = true
        failure = ""
        request = app.loadOutputs()
    }

    // The same one again: it was gone and is to be opened anew.
    function pick(device) {
        if (device === chosen) {
            app.reopenOutput()
            return
        }
        picked(device)
    }

    function said() {
        var lines = []
        if (gone) {
            lines.push(Lang.t("Das gewählte Gerät ist nicht da, klang nimmt das Standardgerät. Ist es wieder da, wähle es noch einmal.",
                              "The chosen device is not there, klang takes the default. Once it is back, choose it again."))
        }
        if (app && !app.ready) {
            lines.push(Lang.t("Gilt nach „Verbinden“.", "Applies after “Connect”."))
        }
        if (failure !== "") {
            lines.push(Lang.t("Geräte nicht geladen: ", "Devices not loaded: ") + failure)
        }
        return lines.join("\n")
    }

    title: Lang.t("Ausgabegerät", "Output device")
    hint: said()
    // The names are long: the choice gets the row's width.
    narrow: true

    Component.onCompleted: if (app) load()

    Connections {
        target: row.app
        function onLoaded(id, kind, outcome, reason) {
            if (id !== row.request) {
                return
            }
            row.loading = false
            row.listed = row.listed || outcome === "ok" || outcome === "empty"
            row.failure = outcome === "failed" ? reason : ""
        }
    }

    RowLayout {
        width: row.width
        spacing: KanteStyle.unit(8)
        KanteComboBox {
            objectName: "device"
            Layout.fillWidth: true
            Accessible.name: row.title
            textRole: "label"
            model: row.choices
            currentIndex: Math.max(0, row.choices.findIndex(function (c) { return c.id === row.chosen }))
            onActivated: function (index) { row.pick(row.choices[index].id) }
        }
        KanteButton {
            objectName: "devicesAnew"
            text: Lang.t("Neu suchen", "Search again")
            busy: row.loading
            onClicked: row.load()
        }
    }
}
