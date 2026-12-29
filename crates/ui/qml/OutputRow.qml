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
    // What klang plays into, {id, held}; null without a player, whose last status
    // still stands then.
    readonly property var open: playing ? JSON.parse(app.status).output || null : null
    // The player is there and has given up on every device.
    readonly property bool mute: playing && JSON.parse(app.status).output === null
    // A device is chosen and klang plays elsewhere.
    readonly property bool elsewhere: chosen !== null && open !== null && open.held === "fallback"
    // The player is there: a choice applies at once, with or without Navidrome.
    // `ready` alone also asks for Navidrome.
    readonly property bool playing: app !== null && app !== undefined
                                    && (app.ready || (JSON.parse(app.connection).player || {}).state === "ok")
    // ALSA's default, also where the list leaves it out.
    readonly property string defaultId: "alsa:default"
    readonly property bool back: elsewhere && listed && !gone
    property bool made: false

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

    // The device klang plays into, as a sentence names it.
    function where() {
        var one = list.find(function (d) { return d.id === open.id })
        if (one ? one.isDefault : open.id === defaultId) {
            return Lang.t("dem Standardgerät", "the default device")
        }
        // The silent device is listed but not offered.
        var offered = choices.find(function (c) { return c.id === open.id })
        return offered ? offered.label : one ? one.name : open.id
    }

    function said() {
        var lines = []
        if (back) {
            lines.push(Lang.t("klang spielt noch auf ", "klang still plays on ") + where() + ".")
        } else if (elsewhere && gone) {
            lines.push(Lang.t("Das gewählte Gerät ist nicht da, klang spielt auf ",
                              "The chosen device is not there, klang plays on ") + where() + ".")
        } else if (open === null && gone) {
            lines.push(Lang.t("Das gewählte Gerät ist nicht da.", "The chosen device is not there."))
        }
        if (mute) {
            lines.push(Lang.t("klang spielt gerade auf keinem Gerät.", "klang plays on no device right now."))
        }
        if (app && !playing) {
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

    Component.onCompleted: {
        if (app) {
            load()
        }
        made = true
    }

    // Lost while the settings are open: the list may still have it.
    onElsewhereChanged: {
        if (made && elsewhere) {
            load()
        }
    }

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

    Column {
        width: row.width
        spacing: KanteStyle.unit(8)
        RowLayout {
            width: parent.width
            spacing: KanteStyle.unit(8)
            KanteComboBox {
                // The desktop's style turns a drop-down by the wheel, which belongs to the page.
                wheelEnabled: false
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
        KanteButton {
            objectName: "backToDevice"
            visible: row.back || row.mute
            width: Math.min(implicitWidth, parent.width)
            text: row.mute ? Lang.t("Noch einmal öffnen", "Open again")
                : row.back ? Lang.t("Zurück zu ", "Back to ")
                             + row.choices.find(function (c) { return c.id === row.chosen }).label : ""
            onClicked: row.app.reopenOutput()
        }
    }
}
