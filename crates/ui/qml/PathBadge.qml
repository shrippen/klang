import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import Kante
import "signalpath.js" as Path
import "lang.js" as Lang

// The badge beside the song: whether it arrives unchanged. A tap, Enter or Space opens the
// card with its way.
//
//   [✓ Unverändert]  ─▶  File
//                          ↓
//                        Transfer
//                          ↓
//                        klang
//                          ↓
//                        Output     each with its values, a "≠" line per change
KanteToolButton {
    id: badge

    /** The KlangApp object. */
    property var app
    /** The player's parsed status. */
    property var status: ({})
    /** The song that plays, as the app lists it; null on a station. */
    property var song: null

    // Set only when they change: the status comes ten times a second.
    property var path: null
    property var stations: []

    // After a jump or a skip the path is null until the new one is decoded: the last one
    // stays while a song or a station is named, but not for a song that never gets one.
    readonly property int holdMs: 3000
    property Timer held: Timer {
        interval: badge.holdMs
        onTriggered: badge.path = null
    }

    function keep() {
        var next = status.path || null
        var named = song !== null || !!status.onAir
        if (next === null && named) {
            if (path !== null && !held.running) {
                held.start()
            }
            return
        }
        held.stop()
        if (JSON.stringify(next) !== JSON.stringify(path)) {
            path = next
        }
    }

    function refresh() {
        keep()
        var made = path && card.visible
            ? Path.stations(path, song, app ? JSON.parse(app.settings) : {}, status) : []
        if (JSON.stringify(made) !== JSON.stringify(stations)) {
            stations = made
        }
    }
    onStatusChanged: refresh()
    onSongChanged: refresh()
    Connections {
        target: badge.app
        function onSettingsChanged() { badge.refresh() }
    }

    objectName: "pathBadge"
    visible: path !== null
    display: QQC2.AbstractButton.TextBesideIcon
    readonly property var icons: ({ unchanged: "checkmark", decoded: "checkmark",
                                    changed: "adjustlevels", mixed: "media-playlist-shuffle" })
    icon.name: path ? icons[Path.verdict(path)] : ""
    text: path ? Path.verdictText(path) : ""
    Accessible.name: path ? Path.spoken(path) : ""
    QQC2.ToolTip.text: text
    QQC2.ToolTip.visible: hovered && !card.visible
    onClicked: card.openAt(badge)
    onVisibleChanged: visible || card.close()

    KantePopover {
        id: card
        objectName: "pathCard"
        title: Lang.t("Signalweg", "Signal path")
        onAboutToShow: badge.refresh()
        onOpened: {
            badge.refresh()
            scroll.forceActiveFocus()
        }

        // No wider than the window lets it be, and scrolling where it is taller.
        Flickable {
            id: scroll
            objectName: "pathScroll"
            readonly property Item window_: badge.QQC2.Overlay.overlay
            readonly property real room: window_ ? window_.width - KanteStyle.unit(48) : KanteStyle.unit(300)
            implicitWidth: Math.max(0, Math.min(KanteStyle.unit(320), room))
            implicitHeight: Math.min(way.implicitHeight,
                                     window_ ? window_.height - KanteStyle.unit(96) : way.implicitHeight)
            contentHeight: way.implicitHeight
            contentWidth: width
            clip: true
            activeFocusOnTab: true
            Accessible.role: Accessible.Pane
            Accessible.name: Lang.t("Signalweg", "Signal path")
            QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
            Wheel { target: scroll }
            Keys.onUpPressed: flick(0, KanteStyle.unit(300))
            Keys.onDownPressed: flick(0, -KanteStyle.unit(300))

            ColumnLayout {
                id: way
                width: scroll.width
                spacing: KanteStyle.unit(4)

                QQC2.Label {
                    objectName: "pathVerdict"
                    textFormat: Text.PlainText
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: badge.text
                }
                Repeater {
                    model: badge.stations
                    delegate: ColumnLayout {
                        id: station
                        required property var modelData
                        required property int index
                        objectName: "station " + modelData.key
                        Layout.fillWidth: true
                        spacing: KanteStyle.unit(2)

                        QQC2.Label {
                            textFormat: Text.PlainText
                            visible: station.index > 0
                            Layout.alignment: Qt.AlignHCenter
                            text: "↓"
                            color: KanteStyle.mutedTextColor
                            Accessible.ignored: true
                        }
                        KanteSectionLabel {
                            Layout.fillWidth: true
                            text: station.modelData.label
                        }
                        Repeater {
                            model: station.modelData.lines
                            delegate: QQC2.Label {
                                required property string modelData
                                objectName: "line"
                                textFormat: Text.PlainText
                                Layout.fillWidth: true
                                wrapMode: Text.Wrap
                                text: modelData
                            }
                        }
                        // Marked by a sign, not by colour alone.
                        Repeater {
                            model: station.modelData.changes
                            delegate: QQC2.Label {
                                required property string modelData
                                objectName: "change"
                                textFormat: Text.PlainText
                                Layout.fillWidth: true
                                wrapMode: Text.Wrap
                                text: "≠ " + modelData
                                color: KanteStyle.accentTextColor
                                Accessible.name: Lang.t("Ändert: ", "Changes: ") + modelData
                            }
                        }
                    }
                }
            }
        }
    }
}
