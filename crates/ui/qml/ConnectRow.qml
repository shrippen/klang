import QtQuick
import Kante
import "connection.js" as Connection
import "lang.js" as Lang

// "Connect" and how it stands: on the settings page and at the first start.
KanteSettingRow {
    id: row

    /** The KlangApp object. */
    property var app
    readonly property var connection: app ? JSON.parse(app.connection) : ({})

    /** The button was pressed. */
    signal asked()

    title: Lang.t("Verbindung", "Connection")
    hint: Connection.failed(connection.player)
        ? Lang.t("Wiedergabe konnte nicht starten: ", "Playback could not start: ") + connection.player.detail
        : (app && app.ready ? Lang.t("Bereit.", "Ready.") : Lang.t("Nicht verbunden.", "Not connected."))

    KanteButton {
        objectName: "connect"
        text: Lang.t("Verbinden", "Connect")
        busy: !!row.connection.navidrome && row.connection.navidrome.state === "checking"
        onClicked: {
            row.app.reconnect()
            row.asked()
        }
    }
}
