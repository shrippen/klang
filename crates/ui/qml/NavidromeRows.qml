import QtQuick
import QtQuick.Layouts
import Kante
import "connection.js" as Connection
import "lang.js" as Lang

// Where Navidrome is and who asks: the rows of the settings page and of the first start.
ColumnLayout {
    id: rows

    /** The KlangApp object. */
    property var app
    /** Says nothing while no address is set: nothing went wrong yet. */
    property bool fresh: false

    /** Enter in one of the fields. */
    signal accepted()

    readonly property var settings: app ? JSON.parse(app.settings).navidrome || ({}) : ({})
    readonly property var check: app ? JSON.parse(app.connection).navidrome : undefined
    readonly property string answer: fresh && check && check.problem === "missing" ? "" : Connection.said(check)

    function setSetting(key, value) { app.setSetting(key, JSON.stringify(value)) }
    function takeKeys() { address.field.forceActiveFocus(Qt.TabFocusReason) }

    spacing: 0

    KanteSettingRow {
        Layout.fillWidth: true
        title: "Navidrome"
        hint: Lang.t("Adresse, z. B. http://musik.lan:4533", "Address, e.g. http://music.lan:4533")
            + (rows.answer === "" ? "" : "\n" + rows.answer)
        AddressField {
            id: address
            field.objectName: "address"
            check: rows.answer === "" ? undefined : rows.check
            value: rows.settings.url || ""
            onEdited: function (text) { rows.setSetting("navidrome.url", text) }
            onAccepted: rows.accepted()
        }
    }
    KanteSettingRow {
        Layout.fillWidth: true
        title: Lang.t("Benutzer", "User")
        KanteTextField {
            objectName: "user"
            text: rows.settings.user || ""
            onEditingFinished: rows.setSetting("navidrome.user", text)
            // `editingFinished` comes after `accepted`.
            onAccepted: Qt.callLater(rows.accepted)
        }
    }
    KanteSettingRow {
        Layout.fillWidth: true
        title: Lang.t("Passwort", "Password")
        hint: Lang.t("Liegt im Schlüsselspeicher des Systems, nie in einer Datei.", "Kept in the system's key store, never in a file.")
        KanteTextField {
            objectName: "password"
            echoMode: TextInput.Password
            text: rows.settings.password || ""
            onEditingFinished: rows.setSetting("navidrome.password", text)
            onAccepted: Qt.callLater(rows.accepted)
        }
    }
}
