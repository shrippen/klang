import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "magic.js" as Magic

// "Klangzauber": one of four fixed sounds, or off, and how much of it. A shortcut: whoever
// wants to set more goes to the equalizer.
//
//   ← Klangzauber
//   [ Zimmer ] [ Konzertsaal ] [ Alte Platte ] [ Traum ]
//   [ Aus ]
//   Stärke ──●────── 50 %
//   Selbst einstellen: Equalizer
Kirigami.Page {
    id: page

    /** The KlangApp object. */
    property var app
    /** The window: `closeMagic()` and `openSettings(show)`. */
    property var window

    readonly property var dsp: (app ? JSON.parse(app.settings).dsp : null) || ({})
    /** The variant heard, null while off. */
    readonly property var chosen: Magic.chosen(dsp)
    readonly property real amount: chosen ? Magic.amount(dsp, chosen.id) : 0

    objectName: "magic"
    title: t("Klangzauber", "Sound magic")
    globalToolBarStyle: Kirigami.ApplicationHeaderStyle.None
    background: Rectangle { color: KanteStyle.backgroundColor }
    KanteScope { target: page }

    function t(de, en) { return Lang.t(de, en) }
    function set(key, value) { app.setSetting(key, JSON.stringify(value)) }

    header: RowLayout {
        BackButton {
            Layout.margins: Kirigami.Units.smallSpacing
            onClicked: page.window.closeMagic()
        }
        KanteHeading {
            Layout.fillWidth: true
            text: page.title
            elide: Text.ElideRight
        }
    }
    Shortcut {
        sequence: "Escape"
        enabled: page.isCurrentPage
        onActivated: page.window.closeMagic()
    }

    QtObject {
        id: sizes
        readonly property real widest: KanteStyle.unit(900)
        /** From these widths on four, or two, cards stand side by side. */
        readonly property real four: KanteStyle.unit(700)
        readonly property real two: KanteStyle.unit(300)
        readonly property real picture: KanteStyle.unit(72)
        readonly property real step: 0.05
    }

    // One sound: its drawing, name and sentence. The whole card is the button.
    component SoundCard: QQC2.AbstractButton {
        id: card
        property var variant
        readonly property bool current: !!page.chosen && page.chosen.id === variant.id

        objectName: "magic-" + variant.id
        padding: KanteStyle.unit(12)
        Accessible.role: Accessible.RadioButton
        Accessible.name: page.t(variant.de, variant.en)
        Accessible.description: page.t(variant.saysDe, variant.saysEn)
        Accessible.checkable: true
        Accessible.checked: current
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        onClicked: page.set("dsp.magic.variant", variant.id)

        background: KanteCard {
            barColor: card.current ? KanteStyle.accentColor : "transparent"
            borderColor: card.visualFocus ? KanteStyle.focusColor
                : card.current ? KanteStyle.accentColor
                : card.hovered ? KanteStyle.mutedTextColor : KanteStyle.sunkenColor
        }
        contentItem: ColumnLayout {
            spacing: KanteStyle.unit(8)
            MagicPicture {
                Layout.fillWidth: true
                Layout.preferredHeight: sizes.picture
                variant: card.variant.id
                ink: card.current ? KanteStyle.accentColor : KanteStyle.mutedTextColor
            }
            KanteHeading {
                Layout.fillWidth: true
                level: 3
                text: page.t(card.variant.de, card.variant.en)
                wrapMode: Text.WordWrap
            }
            QQC2.Label {
                Layout.fillWidth: true
                Layout.fillHeight: true
                textFormat: Text.PlainText
                text: page.t(card.variant.saysDe, card.variant.saysEn)
                color: KanteStyle.mutedTextColor
                wrapMode: Text.WordWrap
                verticalAlignment: Text.AlignTop
            }
        }
    }

    property Wheel pager: Wheel { target: flickable }

    Flickable {
        id: flickable
        // Its keys scroll from the start.
        focus: true
        anchors.fill: parent
        contentWidth: width
        contentHeight: column.implicitHeight
        clip: true
        QQC2.ScrollBar.vertical: QQC2.ScrollBar {}

        ColumnLayout {
            id: column
            width: Math.min(flickable.width, sizes.widest)
            x: (flickable.width - width) / 2
            spacing: KanteStyle.unit(12)

            GridLayout {
                Layout.fillWidth: true
                columns: column.width >= sizes.four ? 4 : column.width >= sizes.two ? 2 : 1
                columnSpacing: column.spacing
                rowSpacing: column.spacing

                Repeater {
                    model: Magic.VARIANTS
                    SoundCard {
                        required property var modelData
                        variant: modelData
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        // Equal columns, whatever the words.
                        Layout.preferredWidth: 1
                    }
                }
            }

            KanteButton {
                id: off
                objectName: "magicOff"
                Layout.fillWidth: true
                text: page.t("Aus", "Off")
                checked: page.chosen === null
                // `checked` only shows the mark: a click does not toggle it.
                checkable: false
                // Plasma's style marks no button that cannot be toggled: a tick in the
                // accent says it. In Kante the button itself does, and the tick keeps its ink.
                icon.name: checked ? "checkmark" : ""
                icon.color: checked && !KanteStyle.themed ? KanteStyle.accentColor : "transparent"
                Accessible.name: page.chosen === null ? page.t("Aus, gewählt", "Off, chosen") : text
                onClicked: page.set("dsp.magic.variant", null)
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: KanteStyle.unit(8)
                QQC2.Label {
                    textFormat: Text.PlainText
                    text: page.t("Stärke", "Amount")
                    opacity: slider.enabled ? 1 : 0.5
                }
                PageSlider {
                    id: slider
                    pager: page.pager
                    objectName: "magicAmount"
                    Layout.fillWidth: true
                    enabled: page.chosen !== null
                    from: 0
                    to: 1
                    stepSize: sizes.step
                    value: page.amount
                    Accessible.name: page.t("Stärke", "Amount")
                    onMoved: page.set(Magic.key(page.chosen.id), value)
                }
                QQC2.Label {
                    id: percent
                    objectName: "magicPercent"
                    Layout.minimumWidth: widest.width
                    horizontalAlignment: Text.AlignRight
                    textFormat: Text.PlainText
                    text: page.chosen ? Math.round(page.amount * 100) + " %" : "–"
                    TextMetrics {
                        id: widest
                        font: percent.font
                        text: "100 %"
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                QQC2.Label {
                    Layout.fillWidth: true
                    textFormat: Text.PlainText
                    text: page.t("Mehr selbst einstellen:", "To set more yourself:")
                    color: KanteStyle.mutedTextColor
                    wrapMode: Text.WordWrap
                }
                KanteButton {
                    objectName: "magicEqualizer"
                    text: "Equalizer"
                    onClicked: page.window.openSettings("equalizer")
                }
            }
        }
    }
}
