import QtQuick
import Kante
import "outputs.js" as Outputs
import "lang.js" as Lang

// Whether each output device has its own equalizer, and which one it belongs to now.
KanteSettingRow {
    id: row

    /** The KlangApp object. */
    property var app
    /** The setting `eq-per-device`. */
    property bool on: true

    /** Which device is open is not known right now. */
    property bool unsure: false
    /** No device was ever known, so there is none to keep a change for. */
    property bool never: false

    signal toggled(bool on)

    // {id, name}: the device heard on; null while there is one for all, or unknown.
    readonly property var device: app ? JSON.parse(app.status).eqFor || null : null

    function named() {
        if (device.name) {
            return device.name
        }
        var choices = Outputs.choices(JSON.parse(app.outputs), null, Lang.de)
        var known = choices.find(function (c) { return c.id === device.id })
        if (known) {
            return known.label
        }
        // The default device, where the sound server cannot be asked.
        return device.id === "alsa:default" ? Lang.t("Standardgerät", "Default device") : device.id
    }

    title: Lang.t("Je Ausgabegerät", "Per output device")
    hint: on && device ? Lang.t("Gilt jetzt für: ", "Now for: ") + named()
        : on && unsure ? Lang.t("Gerät gerade nicht bekannt. Änderungen gelten, bis es feststeht, und bleiben nur, wenn es dasselbe ist.",
                                "Device not known right now. Changes apply until it is, and stay only if it is the same one.")
        : on && never ? Lang.t("Gerät noch nicht bekannt. Änderungen bleiben bis dahin nicht sicher.",
                               "Device not known yet. Changes made until then may not stay.")
        : on ? Lang.t("Jedes Gerät behält seinen Equalizer, seine Vorverstärkung und seine Kopfhörerkurve.",
                      "Each device keeps its own equalizer, preamp and headphone curve.")
        : Lang.t("Ein Klang für alle Geräte.", "One sound for all devices.")

    KanteSwitch {
        objectName: "eqPerDevice"
        Accessible.name: row.title
        Accessible.description: row.hint
        checked: row.on
        onToggled: row.toggled(checked)
    }
}
