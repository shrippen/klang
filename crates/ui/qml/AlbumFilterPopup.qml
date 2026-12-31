import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "albumfilter.js" as Filter
import "lang.js" as Lang

// Picks values for the album filters: a kind, then its values with the number of albums each
// would leave. Stays open, so several are picked.
//
//   [Jahrzehnt] [Genre] [Label] …
//   [ search                     ]
//   ✓ Jazz                     12
//     Soul                      4
KantePopover {
    id: popup

    /** The AlbumLibrary. */
    property var library
    /** Per kind the values left (`Filter.view`); null while the library is read. */
    property var facets: null
    property var picks: []
    /** The section open, of `Filter.SECTIONS`. */
    property string section: "decade"

    signal toggled(string kind, var value)

    readonly property var sections: library && library.albums ? Filter.sections(library.albums) : []
    readonly property var current: sections.find(function (one) { return one.id === popup.section }) || sections[0] || null
    readonly property var rows: valueRows(search.text)
    // As high as its rows, at most this; a row is compact.
    property real listHeight: KanteStyle.unit(256)

    // The values left, and the picked ones even if they leave none: they are taken off here.
    function valueRows(words) {
        if (!current || !facets) {
            return []
        }
        var all = current.kinds.reduce(function (found, kind) {
            var left = facets[kind]
            var gone = picks.filter(function (pick) {
                return pick.kind === kind && !left.some(function (one) { return one.value === pick.value })
            }).map(function (pick) { return { kind: kind, value: pick.value, count: 0 } })
            return found.concat(left, gone)
        }, [])
        var wanted = words.trim().toLocaleLowerCase()
        return all.filter(function (one) {
            return Filter.valueName(one.kind, one.value).toLocaleLowerCase().indexOf(wanted) >= 0
        })
    }

    // The list is built anew by a pick: the keys stay at their row.
    function toggle(row) {
        var at = values.currentIndex
        toggled(row.kind, row.value)
        values.currentIndex = Math.min(at, values.count - 1)
        values.positionViewAtIndex(values.currentIndex, ListView.Contain)
    }

    onOpened: search.forceActiveFocus()

    ColumnLayout {
        width: popup.availableWidth
        spacing: KanteStyle.unit(8)

        AlbumReadLine {
            Layout.fillWidth: true
            visible: popup.library !== undefined && popup.library.albums === null && popup.library.running
            read: popup.library ? popup.library.read : 0
        }
        QQC2.Label {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            visible: failedAgain.visible
            text: popup.library ? popup.library.reason : ""
            wrapMode: Text.WordWrap
        }
        KanteButton {
            id: failedAgain
            objectName: "filterAgain"
            visible: !!popup.library && popup.library.albums === null && popup.library.phase === "failed"
            text: Lang.t("Noch einmal laden", "Load again")
            onClicked: popup.library.load()
        }
        QQC2.Label {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            visible: !!popup.library && popup.library.albums !== null && popup.sections.length === 0
            text: Lang.t("Die Alben sagen nichts, wonach sich filtern ließe.", "The albums say nothing to filter by.")
            wrapMode: Text.WordWrap
        }

        Flow {
            Layout.fillWidth: true
            visible: popup.sections.length > 0
            spacing: KanteStyle.unit(6)
            Repeater {
                model: popup.sections
                delegate: KanteChip {
                    required property var modelData
                    objectName: "section:" + modelData.id
                    text: Lang.t(modelData.de, modelData.en)
                    chipColor: KanteStyle.mutedTextColor
                    checkable: true
                    choice: true
                    checked: popup.current !== null && popup.current.id === modelData.id
                    onClicked: {
                        popup.section = modelData.id
                        search.clear()
                    }
                }
            }
        }
        KanteTextField {
            id: search
            objectName: "filterSearch"
            Layout.fillWidth: true
            visible: popup.sections.length > 0
            placeholderText: popup.current ? Lang.t("In %1 suchen", "Search %1").arg(Lang.t(popup.current.de, popup.current.en)) : ""
            Accessible.name: placeholderText
            inputMethodHints: Qt.ImhNoPredictiveText
            Keys.onDownPressed: {
                values.currentIndex = 0
                values.forceActiveFocus()
            }
            onAccepted: {
                if (popup.rows.length > 0) {
                    popup.toggle(popup.rows[0])
                }
            }
        }
        ListView {
            id: values
            objectName: "filterValues"
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(popup.listHeight, Math.max(1, count) * KanteStyle.heightSmall)
            visible: popup.sections.length > 0
            model: popup.rows
            clip: true
            activeFocusOnTab: true
            boundsBehavior: Flickable.StopAtBounds
            QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
            // The keys move the current row.
            Wheel {
                target: values
                keys: false
            }
            Accessible.role: Accessible.List
            Accessible.name: popup.current ? Lang.t(popup.current.de, popup.current.en) : ""

            function toggleCurrent() {
                if (currentIndex >= 0 && currentIndex < popup.rows.length) {
                    popup.toggle(popup.rows[currentIndex])
                }
            }
            Keys.onReturnPressed: toggleCurrent()
            Keys.onSpacePressed: toggleCurrent()

            // Where the keys are.
            highlightMoveDuration: 0
            highlight: Rectangle {
                z: 2
                visible: values.activeFocus
                color: "transparent"
                border.width: 2
                border.color: KanteStyle.focusColor
            }

            QQC2.Label {
                textFormat: Text.PlainText
                anchors.centerIn: parent
                visible: values.count === 0
                text: Lang.t("Nichts gefunden", "Nothing found")
                color: KanteStyle.mutedTextColor
            }

            delegate: KanteListRow {
                required property var modelData
                required property int index
                readonly property string name: Filter.valueName(modelData.kind, modelData.value)
                readonly property bool chosen: Filter.picked(popup.picks, modelData.kind, modelData.value)

                width: values.width
                density: KanteListRow.Density.Compact
                text: name
                count: String(modelData.count)
                leadingText: chosen ? "✓" : " "
                leadingWidth: KanteStyle.unit(14)
                selected: chosen
                // The list has the keys, not its rows.
                activeFocusOnTab: false
                focusOnClick: false
                Accessible.role: Accessible.CheckBox
                Accessible.name: name + ", " + Filter.albumCount(modelData.count)
                Accessible.checked: chosen
                Accessible.onPressAction: popup.toggle(modelData)
                onClicked: {
                    values.currentIndex = index
                    popup.toggle(modelData)
                }
            }
        }
    }
}
