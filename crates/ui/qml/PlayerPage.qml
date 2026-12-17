import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang

// The everyday player: one narrow card with tabs, in some of the cover's colour.
//
//   ┌──────────────────────────┐
//   │  the open tab            │
//   ├──────────────────────────┤
//   │ Now Search Albums Modes  │
//   └──────────────────────────┘
Kirigami.Page {
    id: page

    /** The KlangApp object. */
    property var app
    /** The window: `modes` and `openMode(id)`. */
    property var window

    enum Tab {
        Now,
        Search,
        Albums,
        Modes
    }
    property int tab: PlayerPage.Tab.Now

    readonly property var settings: app ? JSON.parse(app.settings) : ({})
    readonly property var names: [
        Lang.t("Jetzt", "Now playing"),
        Lang.t("Suchen", "Search"),
        Lang.t("Alben", "Albums"),
        Lang.t("Modi", "Modes")
    ]

    // Every mode but this player.
    readonly property string self: "jetzt"
    readonly property var others: window ? window.modes.filter(function (mode) { return mode.id !== self }) : []

    // Opening a mode removes this page: not from within its own handler.
    function leaveFor(mode) { Qt.callLater(window.openMode, mode) }

    Shortcut {
        sequences: [StandardKey.Find]
        enabled: page.isCurrentPage
        onActivated: {
            page.tab = PlayerPage.Tab.Search
            search.item.toField()
        }
    }

    // What was put on is seen at once, from its cover on.
    function showNow() {
        tab = PlayerPage.Tab.Now
        now.home()
    }

    // The queue is this page's: what a mode sang over it gives way.
    readonly property real fadeBackS: 1.5
    Component.onCompleted: app.toQueue(fadeBackS)

    title: names[tab]
    padding: 0
    globalToolBarStyle: Kirigami.ApplicationHeaderStyle.ToolBar
    background: Rectangle { color: KanteStyle.backgroundColor }
    KanteScope { target: page }

    actions: [
        VolumeAction {
            app: page.app
            settings: page.settings
        }
    ]

    QtObject {
        id: sizes
        readonly property real cardWidth: KanteStyle.unit(420)
        readonly property real swatch: 32
        readonly property int coverPixels: 600
        // How much of the cover's colour the card takes on; text stays readable on white ones.
        readonly property real tint: 0.16
    }

    // The colour's source: the cover once more, small and beside the window. The one in "Jetzt"
    // cannot be read while another tab is open.
    property bool coloured: false
    function takeColour() {
        coloured = swatch.shown
        if (swatch.shown) {
            colors.source = swatch
            colors.update()
        }
    }
    Kirigami.ImageColors { id: colors }
    Cover {
        id: swatch
        x: -2 * width
        width: sizes.swatch
        height: sizes.swatch
        app: page.app
        art: now.song ? now.song.cover || null : null
        pixels: sizes.coverPixels
        onShownChanged: page.takeColour()
        onUrlChanged: page.takeColour()
    }

    // The card lies still behind what scrolls.
    KantePolygon {
        id: card
        anchors { top: parent.top; bottom: parent.bottom; horizontalCenter: parent.horizontalCenter }
        anchors.margins: KanteStyle.unit(12)
        width: Math.min(parent.width - KanteStyle.unit(24), sizes.cardWidth)
        cutTopRight: KanteStyle.chamfer * 2
        fillColor: page.coloured ? Qt.tint(KanteStyle.cardColor, Qt.alpha(colors.average, sizes.tint)) : KanteStyle.cardColor
        Behavior on fillColor { ColorAnimation { duration: Kirigami.Units.longDuration } }
    }

    ColumnLayout {
        anchors { fill: card; topMargin: KanteStyle.unit(16) }
        spacing: 0

        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: page.tab

            NowTab {
                id: now
                app: page.app
                onAlbumsWanted: page.tab = PlayerPage.Tab.Albums
            }
            LateTab {
                id: search
                sourceComponent: SearchTab {
                    app: page.app
                    onTop: page.isCurrentPage
                    modes: page.others
                    onPlayed: page.showNow()
                    onModePicked: function (id) { page.leaveFor(id) }
                }
            }
            LateTab {
                sourceComponent: AlbumsTab {
                    app: page.app
                    onTop: page.isCurrentPage
                    onPlayed: page.showNow()
                }
            }
            LateTab {
                sourceComponent: ModesTab {
                    modes: page.others
                    onPicked: function (id) { page.leaveFor(id) }
                }
            }
        }
        KanteTabBar {
            id: bar
            objectName: "tabBar"
            Layout.alignment: Qt.AlignHCenter
            Layout.maximumWidth: parent.width
            Layout.bottomMargin: KanteStyle.unit(6)
            look: KanteTabBar.Look.Underline
            edgeColor: card.fillColor
            accessibleName: Lang.t("Bereiche", "Sections")
            model: page.names
            icons: ["media-playback-start", "search", "view-media-album-cover", "view-grid"]
            onActivated: function (index) { page.tab = index }
            // The bar sets its index itself on a tap, which would end a plain binding.
            Binding on currentIndex {
                value: page.tab
                restoreMode: Binding.RestoreNone
            }
        }
    }

    // Built when first opened, then kept: the place in its list stays.
    component LateTab: Loader {
        active: false
        StackLayout.onIsCurrentItemChanged: active = active || StackLayout.isCurrentItem
    }

    TroubleMessage { app: page.app }
}
