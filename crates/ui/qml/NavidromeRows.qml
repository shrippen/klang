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
    /** Room for long addresses: wide fields, under their titles where the rows are narrow. */
    property bool roomy: false

    /** Enter in one of the fields. */
    signal accepted()

    readonly property var all: app ? JSON.parse(app.settings) : ({})
    readonly property var settings: all.navidrome || ({})
    readonly property int read: all.read || 0
    readonly property var connection: app ? JSON.parse(app.connection) : ({})
    readonly property var check: connection.navidrome
    readonly property bool narrow: roomy && width < KanteStyle.unit(460)
    // 0: the field's own width.
    readonly property real fieldWidth: !roomy ? 0 : narrow ? width : KanteStyle.unit(280)
    readonly property string answer: fresh && check && check.problem === "missing" ? "" : Connection.said(check)

    function setSetting(key, value) { app.setSetting(key, JSON.stringify(value)) }
    function takeKeys() { address.field.forceActiveFocus(Qt.TabFocusReason) }

    spacing: 0

    KanteSettingRow {
        Layout.fillWidth: true
        narrow: rows.narrow || width < KanteStyle.unit(360)
        title: "Navidrome"
        hint: Lang.t("Adresse, z. B. http://musik.lan:4533", "Address, e.g. http://music.lan:4533")
            + (rows.answer === "" ? "" : "\n" + rows.answer)
        AddressField {
            id: address
            field.objectName: "address"
            name: "Navidrome"
            fieldWidth: rows.fieldWidth
            check: rows.answer === "" ? undefined : rows.check
            value: rows.settings.url || ""
            read: rows.read
            onEdited: function (text) { rows.setSetting("navidrome.url", text) }
            onAccepted: rows.accepted()
        }
    }
    KanteSettingRow {
        objectName: "readable"
        Layout.fillWidth: true
        narrow: rows.narrow || width < KanteStyle.unit(360)
        // Only of the address that was asked: another may stand in the field by now.
        visible: !!rows.check && !!rows.check.readable && rows.check.readable === rows.settings.url
        title: Lang.t("Im Netz lesbar", "Readable in the network")
        hint: Lang.t("Die Adresse beginnt mit http. Wer in deinem Netz mitliest, sieht, was du hörst, und kann sich mit dem Gelesenen an Navidrome anmelden.",
                     "The address begins with http. Whoever reads along in your network sees what you hear and can sign in to Navidrome with what they read.")
            + (rows.check && rows.check.https
               ? "\n" + Lang.t("Dein Server ist auch über %1 erreichbar. Danach „Verbinden“.", "Your server also answers at %1. Then “Connect”.").arg(rows.check.https)
               : "")
        KanteButton {
            objectName: "takeHttps"
            visible: !!rows.check && !!rows.check.https
            text: Lang.t("https nehmen", "Use https")
            onClicked: rows.setSetting("navidrome.url", rows.check.https)
        }
    }
    KanteSettingRow {
        Layout.fillWidth: true
        narrow: rows.narrow || width < KanteStyle.unit(360)
        title: Lang.t("Benutzer", "User")
        SentField {
            objectName: "user"
            width: rows.fieldWidth > 0 ? rows.fieldWidth : implicitWidth
            Accessible.name: Lang.t("Benutzer", "User")
            value: rows.settings.user || ""
            read: rows.read
            onEdited: function (text) { rows.setSetting("navidrome.user", text) }
            // `editingFinished` comes after `accepted`.
            onAccepted: Qt.callLater(rows.accepted)
        }
    }
    KanteSettingRow {
        Layout.fillWidth: true
        narrow: rows.narrow || width < KanteStyle.unit(360)
        title: Lang.t("Passwort", "Password")
        hint: rows.connection.keyless === true
            ? Lang.t("Kein Schlüsselspeicher antwortet. Das Passwort gilt vielleicht nur, bis klang beendet wird.", "No key store answers. The password may hold only until klang ends.")
            : Lang.t("Liegt im Schlüsselspeicher des Systems, nie in einer Datei.", "Kept in the system's key store, never in a file.")
        SecretField {
            objectName: "password"
            width: rows.fieldWidth > 0 ? rows.fieldWidth : implicitWidth
            Accessible.name: Lang.t("Passwort", "Password")
            value: rows.settings.password || ""
            read: rows.read
            onEdited: function (text) { rows.setSetting("navidrome.password", text) }
            onAccepted: Qt.callLater(rows.accepted)
        }
    }
}
