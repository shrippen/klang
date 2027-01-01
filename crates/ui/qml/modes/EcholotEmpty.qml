import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import ".."

// Echolot while it has nothing to show: loading, or why there is nothing. `host` is the page.
ColumnLayout {
    required property var host
    anchors.centerIn: parent
    width: Math.min(parent.width - KanteStyle.unit(32), KanteStyle.unit(420))
    visible: host.songs.length === 0
    spacing: KanteStyle.unit(12)

    // A step of the chain asks the next one at once, so the request is out until the last ends.
    readonly property bool loading: host.loadState.running

    KanteBusyIndicator {
        Layout.alignment: Qt.AlignHCenter
        running: loading
        visible: running
    }
    KanteEmptyState {
        Layout.fillWidth: true
        visible: !loading
        title: host.t("Nichts zu orten", "Nothing to locate")
        text: !host.app.muse
            ? host.t("AudioMuse-AI fehlt, und " + host.logWords(true) + ": ohne Analyse weiß klang nicht, wo ein Lied steht.",
                     "AudioMuse-AI is missing, and " + host.logWords(false) + ": without analysis klang does not know where a song stands.")
            : host.loadState.phase === "failed"
                ? host.t("Die Lieder ließen sich nicht laden; oben steht, warum.", "The songs could not be loaded; the reason is at the top.")
                : host.t("Die Sammlung ist leer oder noch nicht analysiert, und " + host.logWords(true) + ".",
                         "The library is empty or not analysed yet, and " + host.logWords(false) + ".")
    }
    QQC2.Label {
        textFormat: Text.PlainText
        Layout.fillWidth: true
        visible: !loading && host.notes.length > 0
        text: host.notes.join(" ")
        color: KanteStyle.warningColor
        font: KanteStyle.smallFont
        wrapMode: Text.WordWrap
    }
    HistoryNote {
        Layout.fillWidth: true
        visible: !loading
        app: host.app
        told: host.told
        worded: false
        stage: host.stage
        onAgreed: host.begin()
    }
}
