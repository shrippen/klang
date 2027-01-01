import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "magic.js" as Magic

// "Klangzauber": one of four fixed sounds, or off, and how much of it. A shortcut: whoever
// wants to set more goes to the equalizer. Opens at a button (`openAt`).
//
//   [ Zimmer      ] [ Konzertsaal ]
//   [ Alte Platte ] [ Traum       ]
//   what the chosen one does
//   [ Aus ]
//   Stärke ──●────── 50 %
//   [ Equalizer ]
KantePopover {
    id: popup

    /** The KlangApp object. */
    property var app
    /** The way to the equalizer was taken. */
    signal setUp()

    readonly property var dsp: (app ? JSON.parse(app.settings).dsp : null) || ({})
    /** The variant heard, null while off. */
    readonly property var chosen: Magic.chosen(dsp)
    readonly property real amount: chosen ? Magic.amount(dsp, chosen.id) : 0

    objectName: "magicPopup"
    title: t("Klangzauber", "Sound magic")

    function t(de, en) { return Lang.t(de, en) }
    function set(key, value) { app.setSetting(key, JSON.stringify(value)) }

    // One sound: its drawing and name. The whole card is the button.
    component SoundCard: QQC2.AbstractButton {
        id: card
        property var variant
        readonly property bool current: !!popup.chosen && popup.chosen.id === variant.id

        objectName: "magic-" + variant.id
        padding: KanteStyle.unit(8)
        Accessible.role: Accessible.RadioButton
        Accessible.name: popup.t(variant.de, variant.en)
        Accessible.description: popup.t(variant.saysDe, variant.saysEn)
        Accessible.checkable: true
        Accessible.checked: current
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        onClicked: popup.set("dsp.magic.variant", variant.id)

        // KanteCard centres its 1 px frame on its edge: inset by half, or the scroll area
        // cuts the outer half off.
        background: Item {
            KanteCard {
                objectName: card.objectName + "-frame"
                anchors { fill: parent; margins: 0.5 }
                barColor: card.current ? KanteStyle.accentColor : "transparent"
                borderColor: card.visualFocus ? KanteStyle.focusColor
                    : card.current ? KanteStyle.accentColor
                    : card.hovered ? KanteStyle.mutedTextColor : KanteStyle.sunkenColor
            }
        }
        contentItem: ColumnLayout {
            spacing: KanteStyle.unit(4)
            MagicPicture {
                Layout.fillWidth: true
                Layout.preferredHeight: KanteStyle.unit(32)
                variant: card.variant.id
                ink: card.current ? KanteStyle.accentColor : KanteStyle.mutedTextColor
            }
            QQC2.Label {
                Layout.fillWidth: true
                textFormat: Text.PlainText
                text: popup.t(card.variant.de, card.variant.en)
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
            }
        }
    }

    // In a low window it scrolls.
    Flickable {
        id: view
        objectName: "magicView"
        width: KanteStyle.unit(280)
        readonly property real room: popup.anchorItem
            ? popup.anchorItem.Window.height - popup.topPadding - popup.bottomPadding - KanteStyle.unit(40) : 0
        height: room > 0 ? Math.min(column.implicitHeight, room) : column.implicitHeight
        contentHeight: column.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        property Wheel pager: Wheel { target: view }

        ColumnLayout {
            id: column
            width: view.width
            spacing: KanteStyle.unit(8)

            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: column.spacing
                rowSpacing: column.spacing

                Repeater {
                    model: Magic.VARIANTS
                    SoundCard {
                        required property var modelData
                        variant: modelData
                        Layout.fillWidth: true
                        // Equal columns, whatever the words.
                        Layout.preferredWidth: 1
                    }
                }
            }
            // Two lines held: choosing another moves nothing.
            QQC2.Label {
                objectName: "magicSays"
                Layout.fillWidth: true
                Layout.preferredHeight: lines.height * 2
                textFormat: Text.PlainText
                text: popup.chosen ? popup.t(popup.chosen.saysDe, popup.chosen.saysEn)
                    : popup.t("Der Klang bleibt, wie er ist.", "The sound stays as it is.")
                color: KanteStyle.mutedTextColor
                wrapMode: Text.WordWrap
                maximumLineCount: 2
                elide: Text.ElideRight
                verticalAlignment: Text.AlignTop
                FontMetrics { id: lines }
            }

            KanteButton {
                objectName: "magicOff"
                Layout.fillWidth: true
                text: popup.t("Aus", "Off")
                checked: popup.chosen === null
                // `checked` only shows the mark: a click does not toggle it.
                checkable: false
                // Plasma's style marks no button that cannot be toggled: a tick in the
                // accent says it. In Kante the button itself does, and the tick keeps its ink.
                icon.name: checked ? "checkmark" : ""
                icon.color: checked && !KanteStyle.themed ? KanteStyle.accentColor : "transparent"
                Accessible.name: popup.chosen === null ? popup.t("Aus, gewählt", "Off, chosen") : text
                onClicked: popup.set("dsp.magic.variant", null)
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: KanteStyle.unit(8)
                QQC2.Label {
                    textFormat: Text.PlainText
                    text: popup.t("Stärke", "Amount")
                    opacity: slider.enabled ? 1 : 0.5
                }
                PageSlider {
                    id: slider
                    pager: view.pager
                    objectName: "magicAmount"
                    Layout.fillWidth: true
                    enabled: popup.chosen !== null
                    from: 0
                    to: 1
                    stepSize: 0.05
                    value: popup.amount
                    Accessible.name: popup.t("Stärke", "Amount")
                    onMoved: popup.set(Magic.key(popup.chosen.id), value)
                }
                QQC2.Label {
                    id: percent
                    objectName: "magicPercent"
                    Layout.minimumWidth: widest.width
                    horizontalAlignment: Text.AlignRight
                    textFormat: Text.PlainText
                    text: popup.chosen ? Math.round(popup.amount * 100) + " %" : "–"
                    TextMetrics {
                        id: widest
                        font: percent.font
                        text: "100 %"
                    }
                }
            }

            KanteButton {
                objectName: "magicEqualizer"
                Layout.alignment: Qt.AlignRight
                text: "Equalizer"
                onClicked: {
                    popup.close()
                    popup.setUp()
                }
            }
        }
    }
}
