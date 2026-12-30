import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "tempo.js" as Tempo

// The tempo's button: a symbol at normal tempo, the mark "110 %" at another one. In the player
// it opens the control; where there is no room for that (miniplayer) a tap resets.
KanteToolButton {
    id: button

    enum Tap { Opens, Resets }

    /** The KlangApp object. */
    property var app
    /** Percent, or null where the tempo cannot be changed. */
    property var tempo: null
    property int tap: TempoButton.Tap.Opens

    readonly property bool marked: tempo !== null && tempo !== Tempo.NORMAL
    readonly property string named: {
        var now = marked ? "Tempo " + Tempo.label(tempo) : "Tempo"
        if (tap === TempoButton.Tap.Opens) {
            return now
        }
        return now + Lang.t(", zurück auf normal", ", back to normal")
    }

    objectName: "tempo"
    display: marked ? QQC2.AbstractButton.TextOnly : QQC2.AbstractButton.IconOnly
    icon.name: "speedometer"
    text: marked ? Tempo.label(tempo) : "Tempo"
    checked: marked
    // `checked` only shows the mark: a tap does not toggle it.
    checkable: false
    Accessible.name: named
    QQC2.ToolTip.text: KanteStyle.tipText(named)
    QQC2.ToolTip.visible: hovered && !popup.visible
    onClicked: tap === TempoButton.Tap.Resets ? Tempo.reset(app) : popup.openAt(button)
    // Nothing left to change: the control goes with its button.
    onVisibleChanged: visible || popup.close()

    KantePopover {
        id: popup
        objectName: "tempoPopup"
        title: "Tempo"

        ColumnLayout {
            spacing: Kirigami.Units.smallSpacing

            RowLayout {
                Layout.fillWidth: true
                KanteButton {
                    objectName: "tempoSlower"
                    text: "−"
                    Accessible.name: Lang.t("Langsamer", "Slower")
                    enabled: button.tempo > Tempo.MIN
                    autoRepeat: true
                    onClicked: Tempo.set(button.app, button.tempo - Tempo.STEP)
                }
                QQC2.Label {
                    id: value
                    textFormat: Text.PlainText
                    objectName: "tempoValue"
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    text: Tempo.label(button.tempo || Tempo.NORMAL)
                    font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
                    // The focus stays on "−" or "+": a screen reader is told the value.
                    onTextChanged: {
                        if (popup.opened && Accessible.announce) {
                            Accessible.announce(value.text)
                        }
                    }
                }
                KanteButton {
                    objectName: "tempoFaster"
                    text: "+"
                    Accessible.name: Lang.t("Schneller", "Faster")
                    enabled: button.tempo < Tempo.MAX
                    autoRepeat: true
                    onClicked: Tempo.set(button.app, button.tempo + Tempo.STEP)
                }
            }
            KanteSegmented {
                id: presets
                objectName: "tempoPresets"
                model: Tempo.PRESETS.map(String)
                onActivated: function (index) { Tempo.set(button.app, Tempo.PRESETS[index]) }
                // At a tempo between the presets there is no index to step from: the arrows
                // go to the nearest preset on their side.
                function nextEnabled(dir) {
                    var side = Tempo.PRESETS.filter(function (p) { return (p - button.tempo) * dir > 0 })
                    if (side.length === 0) {
                        return currentIndex
                    }
                    return Tempo.PRESETS.indexOf(dir > 0 ? side[0] : side[side.length - 1])
                }
                // A tap sets the index itself: bound again here, so it follows the player.
                Binding {
                    target: presets
                    property: "currentIndex"
                    value: Tempo.PRESETS.indexOf(button.tempo)
                }
            }
            KanteButton {
                objectName: "tempoNormal"
                Layout.fillWidth: true
                text: Lang.t("Normal (100 %)", "Normal (100 %)")
                onClicked: Tempo.set(button.app, Tempo.NORMAL)
            }
        }
    }
}
