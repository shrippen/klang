import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import Kante
import "booklet.js" as Rows
import "lang.js" as Lang

// "Alben": the library's albums, by one of the server's sorts, or the albums of a decade or genre.
TabPages {
    id: tab

    first: Component {
        ColumnLayout {
            id: list
            spacing: KanteStyle.unit(12)

            // Sorts by one key of the server, in the order of the chooser.
            readonly property var sorts: ["newest", "frequent", "recent", "name", "artist", "highest", "random", "starred"]
            // Plays and ratings change these; the others stay as they are while the list is open.
            readonly property var playOrders: ["frequent", "recent", "highest"]
            readonly property int pageSize: 60
            readonly property int decade: 10
            readonly property int firstDecade: 1950
            readonly property int lastDecade: 2020
            property int sort: 0
            // Index in the decade chooser, 0: all years.
            property int span: 0
            // The genre asked for, "" for all.
            property string genre: ""
            property var genreNames: []
            // The server sorts by one key: a year or genre filter takes the place of the sort.
            readonly property bool filtered: span > 0 || genre !== ""
            // The later year first: the newest of the decade leads.
            readonly property string order: genre !== "" ? "genre:" + genre
                : span > 0 ? "years:" + (decadeFrom(span) + decade - 1) + ":" + decadeFrom(span)
                : sorts[sort]
            property var albums: []
            // The server has no more.
            property bool whole: false

            // The next answer takes the place of the list.
            property bool anew: false

            function ask() { load.request = tab.app.loadAlbums(order, pageSize, albums.length) }
            function decadeFrom(index) { return lastDecade - (index - 1) * decade }
            function more() {
                if (!whole && load.phase === "ok") {
                    ask()
                }
            }
            // Not while the person is further down.
            function refresh() {
                if (!filtered && playOrders.indexOf(order) >= 0 && load.phase === "ok" && grid.atYBeginning) {
                    anew = true
                    load.request = tab.app.loadAlbums(order, pageSize, 0)
                }
            }
            onVisibleChanged: {
                if (visible) {
                    refresh()
                }
            }
            function show() {
                albums = []
                whole = false
                ask()
            }
            function pickSort(index) {
                sort = index
                show()
            }
            // One filter at a time: the other one is cleared.
            function pickDecade(index) {
                span = index
                genre = ""
                genreBox.currentIndex = 0
                show()
            }
            function pickGenre(index) {
                genre = index > 0 ? genreNames[index - 1] : ""
                span = 0
                decadeBox.currentIndex = 0
                show()
            }
            function decadeModel() {
                var names = [Lang.t("Alle Jahre", "All years")]
                for (var from = lastDecade; from >= firstDecade; from -= decade) {
                    names.push(Rows.decadeName(from))
                }
                return names
            }
            function takeGenres() {
                genreNames = JSON.parse(tab.app.genres).map(function (one) { return one.name })
            }
            // While the order shifts (a song was played meanwhile) an album may come twice.
            function take() {
                var page = JSON.parse(tab.app.albums)
                var before = anew ? [] : albums
                var known = before.map(function (album) { return album.id })
                whole = page.length < pageSize
                albums = before.concat(page.filter(function (album) { return known.indexOf(album.id) < 0 }))
            }
            Component.onCompleted: {
                // Last the albums: the page's first question is what a test reads first.
                genreLoad.request = tab.app.loadGenres()
                ask()
            }

            // The sort, then the filters; a filter set leaves the sort without effect.
            RowLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: KanteStyle.unit(8)

                KanteComboBox {
                    id: sortBox
                    objectName: "order"
                    enabled: !list.filtered
                    model: [Lang.t("Neu", "New"), Lang.t("Oft", "Often"), Lang.t("Zuletzt", "Recent"),
                            Lang.t("Titel A–Z", "Title A–Z"), Lang.t("Künstler A–Z", "Artist A–Z"),
                            Lang.t("Bewertung", "Rating"), Lang.t("Zufall", "Random"), Lang.t("Favoriten", "Starred")]
                    currentIndex: list.sort
                    onActivated: function (index) { list.pickSort(index) }
                    function select(index) {
                        currentIndex = index
                        activated(index)
                    }
                }
                KanteComboBox {
                    id: decadeBox
                    objectName: "decade"
                    model: list.decadeModel()
                    onActivated: function (index) { list.pickDecade(index) }
                    function select(index) {
                        currentIndex = index
                        activated(index)
                    }
                }
                KanteComboBox {
                    id: genreBox
                    objectName: "genre"
                    model: [Lang.t("Alle Genres", "All genres")].concat(list.genreNames)
                    onActivated: function (index) { list.pickGenre(index) }
                    function select(index) {
                        currentIndex = index
                        activated(index)
                    }
                }
            }
            QQC2.Label {
                objectName: "filterHint"
                visible: list.filtered
                Layout.alignment: Qt.AlignHCenter
                text: Lang.t("Der Server sortiert nach einem Schlüssel: ein Filter ersetzt die Sortierung.",
                             "The server sorts by one key: a filter replaces the sort.")
                color: KanteStyle.mutedTextColor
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
                // The genres are a nicety: if they fail, the chooser stays at "all".
                LoadState {
                    id: genreLoad
                    app: tab.app
                    display: false
                    onFinished: function (kind, outcome) {
                        if (outcome === "ok") {
                            list.takeGenres()
                        }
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
