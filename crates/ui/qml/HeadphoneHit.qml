import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "eq.js" as Eq
import "lang.js" as Lang

// One pair of headphones found: its name, its profiles with who made them, and under the
// chosen one its curve, what was left out, and "Apply".
ColumnLayout {
    id: found

    property var app
    /** {id, vendor, model, profiles} of `headphones`. */
    property var hit
    /** Its place among the hits. */
    property int at: 0
    /** The profile previewed, "hit/profile"; "" for none. */
    property string chosen: ""

    signal chose(string key)
    signal apply(var profile)

    readonly property string name: hit.vendor + " " + hit.model

    function t(de, en) { return Lang.t(de, en) }

    spacing: KanteStyle.unit(8)

    QQC2.Label {
        textFormat: Text.PlainText
        objectName: "hit-" + found.at
        Layout.fillWidth: true
        wrapMode: Text.WordWrap
        font: KanteStyle.titleFont(KanteStyle.defaultFont.pointSize * 1.2)
        text: found.name
        Accessible.role: Accessible.Heading
    }

    Repeater {
        model: found.hit.profiles
        delegate: ColumnLayout {
            id: row
            required property var modelData
            required property int index
            readonly property string key: found.at + "/" + index
            readonly property string tail: found.at + "-" + index
            readonly property bool open: found.chosen === key

            Layout.fillWidth: true
            spacing: KanteStyle.unit(8)

            RowLayout {
                Layout.fillWidth: true
                spacing: KanteStyle.unit(8)
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0
                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: "author-" + row.tail
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        font.bold: true
                        text: row.modelData.author
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: "details-" + row.tail
                        Layout.fillWidth: true
                        visible: text !== ""
                        wrapMode: Text.WordWrap
                        color: KanteStyle.mutedTextColor
                        font: KanteStyle.smallFont
                        text: row.modelData.details
                    }
                }
                KanteButton {
                    objectName: "profile-" + row.tail
                    size: KanteButton.Size.Small
                    emphasis: row.open ? KanteButton.Emphasis.Primary : KanteButton.Emphasis.Normal
                    text: found.t("Ansehen", "Preview")
                    Accessible.name: found.t("Profil ansehen: ", "Preview profile: ") + found.name + ", "
                        + row.modelData.author + ", " + row.modelData.details
                    onClicked: found.chose(row.key)
                }
            }

            Loader {
                Layout.fillWidth: true
                active: row.open
                visible: active
                sourceComponent: preview
            }

            Component {
                id: preview
                ColumnLayout {
                    id: shown
                    readonly property var fitted: Eq.fitted(row.modelData, found.app)
                    readonly property var frequencies: Eq.frequencies(fitted.bands)
                    readonly property string note: [Eq.leftOut(row.modelData, fitted.limited, Lang.de),
                                                   Eq.loweredSaid(fitted, Lang.de)]
                        .filter(function (said) { return said !== "" }).join(" ")

                    spacing: KanteStyle.unit(8)

                    EqGraph {
                        objectName: "previewGraph"
                        Layout.fillWidth: true
                        frequencies: shown.frequencies
                        // The app goes first when the page is closed.
                        curve: found.app ? JSON.parse(found.app.eqCurve(
                            JSON.stringify({ enabled: true, bands: shown.fitted.bands }),
                            JSON.stringify(shown.frequencies))) : []
                        Accessible.role: Accessible.Graphic
                        Accessible.name: found.t("Vorschau der Kurve", "Preview of the curve")
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: found.t("Vorschau, noch nicht übernommen. Vorverstärkung: ", "Preview, not applied yet. Preamp: ")
                            + Eq.written(shown.fitted.preamp, Lang.de) + " dB"
                    }
                    KanteCallout {
                        objectName: "profileNote"
                        Layout.fillWidth: true
                        visible: shown.note !== ""
                        kind: KanteCallout.Kind.Warn
                        text: shown.note
                    }
                    KanteButton {
                        objectName: "profileApply"
                        emphasis: KanteButton.Emphasis.Primary
                        text: found.t("Übernehmen", "Apply")
                        onClicked: found.apply(row.modelData)
                    }
                }
            }
        }
    }
}
