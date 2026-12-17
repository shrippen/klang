import QtQuick
import QtQuick.Layouts
import Kante
import "lang.js" as Lang

// "Alben": the library's albums, newest, most played or last played first.
TabPages {
    id: tab

    first: Component {
        ColumnLayout {
            id: list
            spacing: KanteStyle.unit(12)

            readonly property var orders: ["newest", "frequent", "recent"]
            readonly property int pageSize: 60
            property int order: 0
            property var albums: []
            // The server has no more.
            property bool whole: false

            // The next answer takes the place of the list.
            property bool anew: false

            function ask() { load.request = tab.app.loadAlbums(orders[order], pageSize, albums.length) }
            function more() {
                if (!whole && load.phase === "ok") {
                    ask()
                }
            }
            // Plays change every order but the newest. Not while the person is further down.
            function refresh() {
                if (orders[order] !== "newest" && load.phase === "ok" && grid.atYBeginning) {
                    anew = true
                    load.request = tab.app.loadAlbums(orders[order], pageSize, 0)
                }
            }
            onVisibleChanged: {
                if (visible) {
                    refresh()
                }
            }
            function show(index) {
                order = index
                albums = []
                whole = false
                ask()
            }
            // While the order shifts (a song was played meanwhile) an album may come twice.
            function take() {
                var page = JSON.parse(tab.app.albums)
                var before = anew ? [] : albums
                var known = before.map(function (album) { return album.id })
                whole = page.length < pageSize
                albums = before.concat(page.filter(function (album) { return known.indexOf(album.id) < 0 }))
            }
            Component.onCompleted: ask()

            KanteSegmented {
                objectName: "order"
                Layout.alignment: Qt.AlignHCenter
                model: [Lang.t("Neu", "New"), Lang.t("Oft", "Often"), Lang.t("Zuletzt", "Recent")]
                currentIndex: list.order
                onActivated: function (index) { list.show(index) }
            }
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true
                AlbumGrid {
                    id: grid
                    objectName: "albums"
                    anchors.fill: parent
                    app: tab.app
                    albums: list.albums
                    onPicked: function (id) { tab.openAlbum(id) }
                    onEndNear: list.more()
                }
                LoadState {
                    id: load
                    app: tab.app
                    display: list.albums.length === 0
                    emptyTitle: Lang.t("Keine Alben", "No albums")
                    emptyText: Lang.t("Navidrome kennt hier noch keine.", "Navidrome knows none here yet.")
                    onFinished: function (kind, outcome) {
                        if (outcome === "ok") {
                            list.take()
                        }
                        list.anew = false
                        list.whole = list.whole || outcome === "empty"
                    }
                }
            }
            KanteButton {
                objectName: "again"
                visible: load.phase === "failed"
                Layout.alignment: Qt.AlignHCenter
                Layout.bottomMargin: KanteStyle.unit(8)
                text: Lang.t("Noch einmal laden", "Load again")
                onClicked: list.ask()
            }
        }
    }
}
