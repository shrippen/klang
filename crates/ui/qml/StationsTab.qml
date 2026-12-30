import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "commands.js" as Commands
import "lang.js" as Lang
import "stations.js" as Stations

// "Sender": the dial over the library's fixed cuts. Turned to one, it plays on without end;
// other music turns the dial off. Under it, or beside it where there is room, the stations
// kept from the globe (`KeptList`) and the internet radios (`RadioList`). The dial keeps its size on a low window: the tab scrolls.
//
//   narrow                      wide
//        ( dial )                    ( dial )         | INTERNET RADIO
//   what the station plays      what the station plays | rows
//   INTERNET RADIO              what is heard now      |
//   rows
Item {
    id: tab

    /** The KlangApp object. */
    property var app
    /** A `tuneLive` asked by the command palette. */
    property int liveAsked: 0

    readonly property var stations: Stations.sorted(JSON.parse(app.stations))
    readonly property var status: JSON.parse(app.status)
    /** The station that plays; "" for none. */
    readonly property string current: status.station || ""
    readonly property int currentIndex: stations.map(function (s) { return s.id }).indexOf(current)
    readonly property var shown: stations[dial.hovered >= 0 ? dial.hovered : dial.chosen] || null
    // The list costs the server a few requests: asked anew only after this long.
    readonly property int staleMs: 300000
    property real askedAt: 0
    // The share of the dial's height that stays empty below it.
    readonly property real openShare: 0.12
    /** Room for the radios beside the dial. */
    readonly property bool listed: radioList.stations.length > 0 || keptList.rows.length > 0
    readonly property bool beside: listed && width >= KanteStyle.unit(700)
    // The dial's part: of the width beside the radios, of the height above them.
    readonly property real dialShare: beside ? 0.55 : 0.6

    function ask() {
        askedAt = Date.now()
        list.request = app.loadStations()
    }
    function tune(index) {
        var station = stations[index]
        // Back on the one that plays: the one still loading must not come.
        if (station && (station.id !== current || load.running)) {
            load.request = app.tune(station.id)
        }
    }
    // The station that runs is paused or goes on; another is tuned to.
    function press(index) {
        if (index !== currentIndex || load.running) {
            tune(index)
            return
        }
        Commands.playPause(app, !!status.song && !status.paused)
    }
    function follow() {
        if (!dial.turning) {
            dial.show(currentIndex)
        }
    }

    Component.onCompleted: {
        ask()
        follow()
    }
    onVisibleChanged: {
        if (visible && Date.now() - askedAt > staleMs) {
            ask()
        }
        // No server is asked: the file, and the list on disk.
        if (visible) {
            keptList.ask()
        }
    }
    // By the index: it is current once the list and the status both are.
    onCurrentIndexChanged: {
        // What went wrong with another one is over.
        if (!load.running) {
            load.request = 0
        }
        follow()
    }

    // Room the dial and its words need.
    readonly property real dialNeeds: words.implicitHeight + KanteStyle.unit(8)

    Flickable {
        id: scroll
        objectName: "tabScroll"
        anchors.fill: parent
        contentWidth: width
        contentHeight: !tab.beside ? pane.height + keptList.height + radioList.height
            : keptList.height > 0 ? Math.max(height, keptList.height + radioList.height) : height
        clip: true
        QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
        // A finger scrolls, the mouse does not; what gets the focus comes into sight.
        Wheel { target: scroll }

        Item {
            id: pane
            width: tab.beside ? Math.round(tab.width * tab.dialShare) : tab.width
            // Without internet radios the dial has all the tab but their hint.
            height: tab.beside ? tab.height : Math.max(tab.dialNeeds, tab.listed
                ? Math.round(tab.height * tab.dialShare) : tab.height - radioList.natural)

            LoadState {
                id: list
                objectName: "load"
                app: tab.app
                display: tab.stations.length === 0
                emptyTitle: Lang.t("Keine Sender", "No stations")
                emptyText: Lang.t("Ein Sender braucht mindestens 15 Songs.", "A station needs at least 15 songs.")
            }
            // The station being tuned: its words are the line below the dial.
            LoadState {
                id: load
                app: tab.app
                display: false
                onFinished: function (kind, outcome) {
                    if (outcome === "failed" || outcome === "empty") {
                        tab.follow()
                    }
                    // Other music was chosen meanwhile: nothing went wrong.
                    if (load.replaced) {
                        load.request = 0
                    }
                }
            }

            ColumnLayout {
                id: words
                anchors { fill: parent; leftMargin: KanteStyle.unit(8); rightMargin: KanteStyle.unit(8) }
                visible: tab.stations.length > 0
                spacing: KanteStyle.unit(8)

                // In the middle of the card, a little above it.
                Item {
                    Layout.fillHeight: true
                    Layout.preferredHeight: 2
                }
                StationDial {
                    id: dial
                    objectName: "dial"
                    Layout.alignment: Qt.AlignHCenter
                    Layout.preferredWidth: Math.min(parent.width, KanteStyle.unit(380), tab.height - KanteStyle.unit(120))
                    Layout.preferredHeight: Layout.preferredWidth
                    // Open below: the words come up into that room.
                    Layout.bottomMargin: -Math.round(Layout.preferredWidth * tab.openShare)
                    visible: tab.stations.length > 0
                    stations: tab.stations
                    wheels: scroll.contentHeight <= scroll.height + 1
                    onTune: function (index) { tab.tune(index) }
                    onPressed: function (index) { tab.press(index) }

                    Text {
                        objectName: "stationName"
                        anchors.centerIn: parent
                        width: dial.knob * 1.5
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        fontSizeMode: Text.HorizontalFit
                        text: KanteStyle.caps(tab.shown ? Lang.t(tab.shown.de, tab.shown.en) : Lang.t("Aus", "Off"), font)
                        textFormat: Text.PlainText
                        font: KanteStyle.titleFont(KanteStyle.defaultFont.pointSize * 1.7)
                        color: tab.shown ? KanteStyle.textColor : KanteStyle.mutedTextColor
                        Accessible.ignored: true
                    }
                }
                Text {
                    objectName: "line"
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    text: load.phase === "loading" ? Lang.t("Sender wird geladen …", "Tuning …")
                        : load.phase === "failed" ? Lang.t("Sender nicht geladen: %1", "The station did not load: %1").arg(load.reason)
                        : load.phase === "empty" ? Lang.t("Dieser Sender hat gerade keine Songs", "This station has no songs right now")
                        : tab.shown ? Lang.t(tab.shown.lineDe, tab.shown.lineEn)
                        : Lang.t("Dreh auf einen Sender", "Turn to a station")
                    textFormat: Text.PlainText
                    color: KanteStyle.textColor
                }
                Text {
                    objectName: "playing"
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    elide: Text.ElideRight
                    text: tab.status.song ? tab.status.song.title + " · " + tab.status.song.artist : ""
                    textFormat: Text.PlainText
                    color: KanteStyle.mutedTextColor
                }
                Item {
                    Layout.fillHeight: true
                    Layout.preferredHeight: 3
                }
            }
        }
        KeptList {
            id: keptList
            objectName: "keptList"
            x: radioList.x
            y: tab.beside ? 0 : pane.height
            width: radioList.width
            app: tab.app
            onEmptied: {
                if (!radioList.enter()) {
                    dial.forceActiveFocus()
                }
            }
        }
        RadioList {
            id: radioList
            x: tab.beside ? pane.width : 0
            y: keptList.y + keptList.height
            width: tab.beside ? tab.width - pane.width : tab.width
            // Beside the dial and alone there, the radios scroll in themselves.
            height: tab.beside && keptList.height === 0 ? tab.height : Math.max(natural, tab.height - y)
            app: tab.app
            asked: tab.liveAsked
        }
    }
}
