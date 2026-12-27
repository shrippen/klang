import QtQuick
import Kante
import "outputs.js" as Outputs
import "soundpath.js" as Sound
import "lang.js" as Lang

// Whether klang has the chosen card to itself. Under the output device; shown only for a
// card that can be had so, or while it is switched on. Says what is open, or why not.
//
//   Exclusive                                        [ on ]
//   klang has the device to itself, …          [ Open again ]   (only if it is not open so)
//   Open at 48 kHz, 32-bit.
KanteSettingRow {
    id: row

    /** The KlangApp object. */
    property var app
    /** The setting `output.device`; null is the default. */
    property var chosen: null
    /** The setting `output.sharing`: "shared" or "exclusive". */
    property string sharing: "shared"

    signal picked(string sharing)

    readonly property bool on: sharing === "exclusive"
    readonly property var devices: app ? JSON.parse(app.outputs) : []
    readonly property bool offered: devices
        .some(function (one) { return one.id === row.chosen && one.exclusive === true })
    // Without a player the last status still stands: it says nothing then.
    readonly property bool playing: app !== null && app !== undefined
                                    && (app.ready || (JSON.parse(app.connection).player || {}).state === "ok")
    readonly property var status: playing ? JSON.parse(app.status) : ({})
    readonly property var open: status.output || null
    readonly property bool alone: open !== null && open.sharing === "exclusive" && open.held === "asked"
    // Wanted alone, and it is not: a reason came, or another device stands in.
    readonly property bool refused: on && chosen !== null && open !== null && !alone
                                    && (!!status.notExclusive || open.held === "fallback")

    function reason() {
        switch (status.notExclusive) {
        case "busy": return Lang.t("Ein anderes Programm benutzt das Gerät.", "Another program is using the device.")
        case "reserved": return Lang.t("Ein anderes Programm gibt das Gerät nicht frei.",
                                       "Another program does not give the device up.")
        case "taken": return Lang.t("Ein anderes Programm wollte das Gerät haben.", "Another program wanted the device.")
        case "no-card": return Lang.t("Dieser Ausgang ist kein eigenes Gerät.", "This output is not a device of its own.")
        }
        return Lang.t("Das Gerät ließ sich nicht allein öffnen.", "The device did not open for klang alone.")
    }

    function said() {
        var lines = [Lang.t("klang benutzt das Gerät allein, ohne Umrechnung durch das System. Andere Programme sind darauf nicht zu hören.",
                            "klang has the device to itself, without conversion by the system. Other programs are not heard on it.")]
        if (on && chosen === null) {
            lines.push(Lang.t("Auf dem Standardgerät spielt klang geteilt.", "On the default device klang plays shared."))
        }
        if (on && alone) {
            lines.push(Lang.t("Offen mit ", "Open at ") + Sound.khz(open.rate) + ", " + Sound.bits(open.format) + ".")
        }
        // Of a device that is not there the row above tells.
        if (refused && !Outputs.missing(devices, chosen)) {
            lines.push(reason())
        }
        return lines.join("\n")
    }

    visible: offered || on
    title: Lang.t("Exklusiv", "Exclusive")
    hint: said()

    Column {
        spacing: KanteStyle.unit(8)
        KanteSwitch {
            objectName: "exclusive"
            anchors.right: parent.right
            Accessible.name: row.title
            checked: row.on
            onToggled: row.picked(checked ? "exclusive" : "shared")
        }
        KanteButton {
            objectName: "exclusiveAgain"
            anchors.right: parent.right
            visible: row.refused
            text: Lang.t("Noch einmal öffnen", "Open again")
            onClicked: row.app.reopenOutput()
        }
    }
}
