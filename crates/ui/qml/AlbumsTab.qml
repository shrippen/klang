import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import Kante
import "albumfilter.js" as Filter
import "lang.js" as Lang

// "Alben": the library's albums by one of the server's sorts, or, once a filter is set, the whole
// library filtered and sorted here by two keys.
//
//   [kept filter] [kept filter]
//   [sort] [Filter +] [pick x] [pick x]  48 albums  [Keep]
//   covers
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
            readonly property real edge: KanteStyle.unit(12)
            readonly property bool narrow: width < KanteStyle.unit(560)
            readonly property real dimmed: 0.4
            // The quick list's sort.
            property int sort: 0
            readonly property string order: sorts[sort]

            // The filters and their sort.
            property var picks: []
            property var sortBy: Filter.defaultOrder()
            readonly property bool filtered: picks.length > 0
            // The filtered grid's length: it grows as it is scrolled.
            property int shownCount: pageSize
            // Computed once per change; the popup counts from it too.
            readonly property var matched: library.albums && (filtered || popup.visible)
                ? Filter.view(library.albums, picks, sortBy) : null
            // Filtered, but the library is still to come: the old list stays.
            readonly property bool waiting: filtered && matched === null
            // The quick list's load was dropped for the library's: both ask `albums`.
            property bool cut: false

            // Kept by the window, among its other choices; without one that can, here.
            property string keptText: ""
            readonly property var window: Window.window
            readonly property bool stored: !!window && window.uiAlbumFilters !== undefined
            readonly property var kept: Filter.parse(stored ? window.uiAlbumFilters : keptText)

            property var albums: []
            // The server has no more.
            property bool whole: false

            // The next answer takes the place of the list.
            property bool anew: false

            function ask() { load.request = tab.app.loadAlbums(order, pageSize, anew ? 0 : albums.length) }
            function more() {
                if (!whole && load.phase === "ok" && !library.running) {
                    ask()
                }
            }
            // Not while the person is further down.
            function refresh() {
                if (!filtered && !library.running && playOrders.indexOf(order) >= 0 && load.phase === "ok" && grid.atYBeginning) {
                    anew = true
                    ask()
                }
            }
            onVisibleChanged: {
                if (!visible) {
                    popup.close()
                    return
                }
                refresh()
                if (filtered) {
                    library.want()
                }
            }
            function show() {
                albums = []
                anew = false
                whole = false
                ask()
            }
            function pickSort(index) {
                popup.close()
                library.stop()
                cut = false
                sort = index
                show()
            }

            // ---- filters ------------------------------------------------------------

            function choose(next) {
                picks = next
                shownCount = pageSize
                if (filtered) {
                    library.want()
                    return
                }
                if (!popup.opened) {
                    library.stop()
                }
                resume()
                refresh()
            }
            function sortAt(at, key, desc) {
                var next = sortBy.slice()
                next[at] = { key: key, desc: desc }
                sortBy = next
                shownCount = pageSize
            }
            function apply(entry) {
                sortBy = entry.order
                choose(entry.picks)
            }
            function store(filters) {
                if (stored) {
                    window.uiAlbumFilters = Filter.serialize(filters)
                    return
                }
                keptText = Filter.serialize(filters)
            }
            function grow() {
                if (filtered && matched && shownCount < matched.albums.length) {
                    shownCount += pageSize
                }
            }
            // The quick list asks again for what the library's load took from it.
            function resume() {
                if (cut && !filtered && !library.running) {
                    cut = false
                    ask()
                }
            }
            function openFilters() {
                if (popup.opened) {
                    popup.close()
                    return
                }
                library.want()
                popup.listHeight = Math.max(KanteStyle.unit(96), Math.min(KanteStyle.unit(256), Window.height - KanteStyle.unit(360)))
                popup.open()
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

            // The wheel over a drop-down scrolls the albums below, it does not choose.
            component Under: MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.NoButton
                onWheel: function (wheel) { grid.pager.turn(wheel) }
            }

            // One key of a filtered list's sort, and its direction.
            component SortKey: Row {
                id: sortKey
                required property int at
                readonly property var by: list.sortBy[at]
                spacing: KanteStyle.unit(4)

                KanteComboBox {
                    objectName: "sort" + sortKey.at
                    Under {}
                    model: Filter.SORTS.map(function (one) { return Lang.t(one.de, one.en) })
                    Accessible.name: sortKey.at === 0 ? Lang.t("Sortieren nach", "Sort by") : Lang.t("Dann nach", "Then by")
                    Binding on currentIndex {
                        value: Filter.SORTS.indexOf(Filter.sortNamed(sortKey.by.key))
                        restoreMode: Binding.RestoreNone
                    }
                    onActivated: function (index) { list.sortAt(sortKey.at, Filter.SORTS[index].key, Filter.SORTS[index].desc) }
                    function select(index) {
                        currentIndex = index
                        activated(index)
                    }
                }
                KanteButton {
                    objectName: "dir" + sortKey.at
                    text: sortKey.by.desc ? "↓" : "↑"
                    Accessible.name: sortKey.by.desc ? Lang.t("Absteigend", "Descending") : Lang.t("Aufsteigend", "Ascending")
                    QQC2.ToolTip.text: KanteStyle.tipText(Accessible.name)
                    QQC2.ToolTip.visible: hovered
                    onClicked: list.sortAt(sortKey.at, sortKey.by.key, !sortKey.by.desc)
                }
            }

            KeptFilters {
                objectName: "keptFilters"
                visible: list.kept.length > 0
                Layout.fillWidth: true
                Layout.leftMargin: grid.margin
                Layout.rightMargin: grid.margin
                filters: list.kept
                picks: list.picks
                order: list.sortBy
                onPicked: function (entry) { list.apply(entry) }
                onRemoved: function (name) {
                    list.store(Filter.drop(list.kept, name))
                    addButton.forceActiveFocus()
                }
            }
            // The sort, the filters set and what they leave.
            Flow {
                id: header
                Layout.fillWidth: true
                Layout.leftMargin: grid.margin
                Layout.rightMargin: grid.margin
                spacing: KanteStyle.unit(8)

                KanteComboBox {
                    id: sortBox
                    objectName: "order"
                    Under {}
                    visible: !list.filtered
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
                SortKey {
                    at: 0
                    visible: list.filtered
                }
                Row {
                    visible: list.filtered
                    spacing: KanteStyle.unit(8)
                    QQC2.Label {
                        textFormat: Text.PlainText
                        height: KanteStyle.heightMedium
                        verticalAlignment: Text.AlignVCenter
                        text: Lang.t("dann", "then")
                        color: KanteStyle.mutedTextColor
                    }
                    SortKey { at: 1 }
                }
                KanteButton {
                    id: addButton
                    objectName: "addFilter"
                    text: Lang.t("Filter +", "Filter +")
                    Accessible.name: Lang.t("Filter hinzufügen", "Add a filter")
                    onClicked: list.openFilters()
                }
                Repeater {
                    model: list.picks
                    // As high as the buttons beside it, the chip in its middle.
                    delegate: Item {
                        id: slot
                        required property var modelData
                        width: chip.width
                        height: KanteStyle.heightMedium

                        KanteChip {
                            id: chip
                            objectName: "pick:" + Filter.chipName(slot.modelData)
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.min(implicitWidth, header.width)
                            text: Filter.chipName(slot.modelData)
                            removable: true
                            // A press leads to the others of its kind.
                            onClicked: {
                                popup.section = Filter.sectionOf(slot.modelData.kind)
                                if (!popup.opened) {
                                    list.openFilters()
                                }
                            }
                            onRemoveRequested: {
                                addButton.forceActiveFocus()
                                list.choose(Filter.toggle(list.picks, slot.modelData.kind, slot.modelData.value))
                            }
                            Keys.onShortcutOverride: function (event) { event.accepted = event.key === Qt.Key_Space }
                        }
                    }
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "count"
                    visible: list.filtered && list.matched !== null
                    height: KanteStyle.heightMedium
                    verticalAlignment: Text.AlignVCenter
                    text: visible ? Filter.albumCount(list.matched.albums.length) : ""
                    color: KanteStyle.mutedTextColor
                }
                KanteButton {
                    objectName: "keepFilter"
                    // Not what is kept already.
                    visible: list.filtered && !list.kept.some(function (one) { return Filter.isSet(one, list.picks, list.sortBy) })
                    enabled: list.kept.length < Filter.MOST_KEPT
                    text: Lang.t("Merken", "Keep")
                    Accessible.name: Lang.t("Filter merken", "Keep this filter")
                    onClicked: naming.ask(Filter.suggest(list.picks))
                }
            }
            AlbumFilterPopup {
                id: popup
                objectName: "filterPopup"
                parent: header
                // Under the chips, also when a pick adds a line of them.
                y: header.height + KanteStyle.unit(4)
                x: list.narrow ? list.edge - header.x : Math.max(0, Math.min(addButton.x, header.width - width))
                width: list.narrow ? list.width - 2 * list.edge : KanteStyle.unit(360)
                // A press on the chips or "Filter +" leaves it open.
                closePolicy: QQC2.Popup.CloseOnEscape | QQC2.Popup.CloseOnPressOutsideParent
                library: library
                facets: list.matched ? list.matched.facets : null
                picks: list.picks
                onToggled: function (kind, value) { list.choose(Filter.toggle(list.picks, kind, value)) }
                onClosed: {
                    if (!list.filtered) {
                        library.stop()
                    }
                    list.resume()
                }
            }
            PlaylistNaming {
                id: naming
                objectName: "filterNaming"
                title: Lang.t("Filter merken", "Keep filter")
                anchors.centerIn: QQC2.Overlay.overlay
                acceptText: Lang.t("Merken", "Keep")
                onNamed: function (name) {
                    list.store(Filter.keep(list.kept, { name: name, picks: list.picks, order: list.sortBy }))
                }
            }
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true
                AlbumGrid {
                    id: grid
                    objectName: "albums"
                    anchors.fill: parent
                    visible: !(list.waiting && library.phase === "failed")
                    opacity: list.waiting ? list.dimmed : 1
                    app: tab.app
                    albums: list.filtered && list.matched ? list.matched.albums.slice(0, list.shownCount) : list.albums
                    onPicked: function (id) { tab.openAlbum(id) }
                    // Later: the grid must not grow while it takes these.
                    onEndNear: list.filtered ? Qt.callLater(list.grow) : list.more()
                }
                AlbumReadLine {
                    objectName: "readProgress"
                    visible: list.waiting && library.running
                    anchors { top: parent.top; horizontalCenter: parent.horizontalCenter }
                    width: Math.min(parent.width - 2 * grid.margin, KanteStyle.unit(320))
                    read: library.read
                }
                KanteEmptyState {
                    anchors.centerIn: parent
                    width: Math.min(parent.width - 2 * grid.margin, KanteStyle.unit(420))
                    visible: list.filtered && !!list.matched && list.matched.albums.length === 0
                    title: Lang.t("Keine Alben", "No albums")
                    text: Lang.t("Kein Album passt zu allen Filtern.", "No album matches all filters.")
                }
                LoadState {
                    id: load
                    app: tab.app
                    display: !list.filtered && list.albums.length === 0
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
                AlbumLibrary {
                    id: library
                    objectName: "library"
                    app: tab.app
                    display: list.waiting && phase === "failed"
                    needed: list.filtered || popup.visible
                    onRunningChanged: {
                        if (!running) {
                            list.resume()
                        } else if (load.running) {
                            list.cut = true
                            load.request = 0
                        }
                    }
                }
            }
            KanteButton {
                objectName: "again"
                visible: list.filtered ? library.visible : load.phase === "failed"
                Layout.alignment: Qt.AlignHCenter
                Layout.bottomMargin: KanteStyle.unit(8)
                text: Lang.t("Noch einmal laden", "Load again")
                onClicked: list.filtered ? library.load() : list.ask()
            }
        }
    }
}
