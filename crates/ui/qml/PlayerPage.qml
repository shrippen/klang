import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import Kante
import "headtracking.js" as Tracking
import "lang.js" as Lang
import "commands.js" as Commands
import "theme.js" as Theme
import "comingqueue.js" as Coming
import "stations.js" as Stations
import "volume.js" as Volume
import "tempo.js" as Tempo

// The everyday player: one narrow card with tabs, in some of the cover's colour. Drawn wider,
// "Jetzt" stays on the card and the other tabs open beside it.
//
//   ┌──────────────────────────┐      ┌───────────┐ ┌──────────────────────┐
//   │  the open tab            │      │           │ │ [ search field     ] │
//   │                          │      │  Jetzt    │ │ Start Albums … Modes │
//   ├──────────────────────────┤      │           │ ├──────────────────────┤
//   │ Now Search Albums Modes  │      │           │ │  the open tab        │
//   └──────────────────────────┘      └───────────┘ └──────────────────────┘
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
        Stations,
        Modes
    }
    property int tab: PlayerPage.Tab.Now
    /** No server set up yet: the greeting stands in the cards' place. */
    readonly property bool greets: !!window && window.firstRun === true
    /** Room for two cards. */
    readonly property bool wide: width >= sizes.wideFrom
    /** What the second card shows. */
    readonly property int sideTab: tab === PlayerPage.Tab.Now ? PlayerPage.Tab.Search : tab

    readonly property var names: Commands.TABS.map(function (tab) { return Lang.t(tab.de, tab.en) })

    readonly property var icons: ["media-playback-start", "search", "view-media-album-cover", "radio", "view-grid"]

    // Every mode but this player.
    readonly property string self: "jetzt"
    readonly property var others: window ? window.modes.filter(function (mode) { return mode.id !== self }) : []

    // While an internet radio is on: the ids of the modes it plays on under, as JSON; else
    // "null". Without the modes' ambience a `queue` mode leaves it in every state; the others'
    // scenes still take its place.
    readonly property string staying: {
        var now = JSON.parse(page.app.status)
        var station = now.onAir || now.airWaits
        if (!station) {
            return "null"
        }
        var ambience = JSON.parse(page.app.settings).ambience !== false
        var spared = others.filter(function (mode) {
            return mode.opens === "queue" && (!ambience || Coming.keeps(mode.opens, now))
        })
        return JSON.stringify(spared.map(function (mode) { return mode.id }))
    }

    readonly property bool stationStands: {
        var station = JSON.parse(page.app.status).onAir
        return !!station && (station.state === "paused" || station.state === "failed")
    }

    // By this name for the tabs: an item's own `palette` hides the id there.
    readonly property bool commandsOpen: palette.visible

    // Opening a mode removes this page: not from within its own handler.
    function leaveFor(mode) { Qt.callLater(window.openMode, mode) }

    Shortcut {
        sequences: [StandardKey.Find]
        enabled: page.isCurrentPage && !page.greets
        onActivated: {
            page.searching().home()
            field.forceActiveFocus()
            field.selectAll()
        }
    }

    // As KanteTabBar draws a tab: icon, gap, word, padding.
    readonly property real tabPad: KanteStyle.unit(24)
    function barWidth(words, around) {
        return words.reduce(function (sum, name) {
            return sum + around + tabWords.advanceWidth(KanteStyle.caps(name, tabWords.font))
        }, 0)
    }
    function iconsFit(words, room) {
        return barWidth(words, Kirigami.Units.iconSizes.small + KanteStyle.unit(8) + tabPad) <= room
    }
    // The narrow bar: where its five words do not fit, "Now playing" is "Now".
    function barNames(room) {
        if (barWidth(names, tabPad) <= room) {
            return names
        }
        return [Lang.t("Jetzt", "Now")].concat(names.slice(1))
    }
    FontMetrics {
        id: tabWords
        font: KanteStyle.labelFont()
    }

    // The window's keys. Space stays a space in a text field (the field takes it first) and
    // works a control that the keys reached (`PlayKey`).
    readonly property real volumeStep: Volume.STEP
    component Key: Shortcut {
        objectName: "key " + sequence
        enabled: page.isCurrentPage && !page.greets
        // Held down, it acts once: Space would pause and play on and on.
        autoRepeat: false
    }
    function louder(change) { Volume.nudge(app, change) }
    // Beside the player "Jetzt" is always there: its key leaves the side card alone.
    function goTo(name) {
        var index = Commands.tabIndex(name)
        if (wide && index === PlayerPage.Tab.Now) {
            return
        }
        if (!wide) {
            tab = index
            return
        }
        openSide(index)
    }

    // Nothing out of sight takes Enter, and no control takes the keys by itself:
    //
    //   keys on what got hidden ─▶ `neutral`: Space pauses, Enter does nothing, Tab leads into
    //                              the tab shown; seen again (while it is still there), they
    //                              go back
    //
    // Only the search takes them into its field. What is still seen keeps them. Popups, menus
    // and dialogs lie outside the page: theirs are never touched.
    property Item lost: null
    onTabChanged: Qt.callLater(bringKeys)
    onWideChanged: Qt.callLater(bringKeys)
    // Coming back to this page, they may be set on a hidden item only later: asked once more then.
    property bool returned: false
    onIsCurrentPageChanged: {
        returned = isCurrentPage
        Qt.callLater(bringKeys)
    }
    // A command changes the tab under the palette, which hands the keys back as it closes.
    onCommandsOpenChanged: Qt.callLater(bringKeys)
    Connections {
        target: page.Window.window
        enabled: page.returned
        function onActiveFocusItemChanged() {
            if (page.within(page.Window.activeFocusItem, page)) {
                page.returned = false
                Qt.callLater(page.bringKeys)
            }
        }
    }
    function within(item, outer) {
        for (var i = item; i; i = i.parent) {
            if (i === outer) {
                return true
            }
        }
        return false
    }
    function bringKeys() {
        var at = page.Window.activeFocusItem
        if (commandsOpen || !isCurrentPage || !within(at, page)) {
            return
        }
        if (at === neutral && lost && lost.visible) {
            lost.forceActiveFocus(Qt.TabFocusReason)
            return
        }
        if (at.visible) {
            return
        }
        lost = at
        // The search's words are ready to be typed.
        if (sideTab === PlayerPage.Tab.Search && (wide || tab === PlayerPage.Tab.Search)) {
            field.forceActiveFocus(Qt.TabFocusReason)
            return
        }
        neutral.forceActiveFocus(Qt.OtherFocusReason)
    }
    // Outside every scope: none hands the keys on to a control it had before.
    Item {
        id: neutral
        objectName: "neutral"
        Keys.onTabPressed: function (event) {
            var shows = !page.wide && page.tab === PlayerPage.Tab.Now ? now : stack.children[stack.currentIndex]
            var first = shows.nextItemInFocusChain(true)
            if (page.within(first, shows)) {
                first.forceActiveFocus(Qt.TabFocusReason)
                return
            }
            // Nothing there: Tab goes on, to the bar.
            event.accepted = false
        }
    }
    PlayKey {
        armed: page.isCurrentPage && !page.greets
        onActivated: now.toggle()
    }
    Key { sequence: Commands.keys("skip", "en"); onActivated: app.skip() }
    Key { sequence: Commands.keys("back", "en"); onActivated: app.back() }
    Key { sequence: Commands.keys("louder", "en"); autoRepeat: true; onActivated: page.louder(page.volumeStep) }
    Key { sequence: Commands.keys("quieter", "en"); autoRepeat: true; onActivated: page.louder(-page.volumeStep) }
    Key { sequence: Commands.keys("faster", "en"); autoRepeat: true; onActivated: Tempo.nudge(app, Tempo.STEP) }
    // The key of "+" without Shift, on layouts that put "=" there.
    Key { sequence: "Ctrl+="; autoRepeat: true; onActivated: Tempo.nudge(app, Tempo.STEP) }
    Key { sequence: Commands.keys("slower", "en"); autoRepeat: true; onActivated: Tempo.nudge(app, -Tempo.STEP) }
    Key { sequence: Commands.keys("normalTempo", "en"); onActivated: Tempo.reset(app) }
    Key { sequence: Commands.keys("settings", "en"); enabled: page.isCurrentPage; onActivated: page.window.openSettings() }
    Key { sequence: "Ctrl+K"; enabled: page.isCurrentPage && !page.greets && !palette.opened; onActivated: palette.open() }
    Key { sequence: "Ctrl+Shift+P"; enabled: page.isCurrentPage && !page.greets && !palette.opened; onActivated: palette.open() }
    Key { sequence: Commands.keys("tab:now", "en"); onActivated: page.goTo("now") }
    Key { sequence: Commands.keys("tab:search", "en"); onActivated: page.goTo("search") }
    Key { sequence: Commands.keys("tab:albums", "en"); onActivated: page.goTo("albums") }
    Key { sequence: Commands.keys("tab:stations", "en"); onActivated: page.goTo("stations") }
    Key { sequence: Commands.keys("tab:modes", "en"); onActivated: page.goTo("modes") }

    function playPause() { now.toggle() }
    // From the palette: at the button where it is in sight, else at the card.
    function openMagic() {
        if (!wide) {
            tab = PlayerPage.Tab.Now
        }
        magic.openAt(now.magicButton && now.magicButton.visible ? now.magicButton : card)
    }
    // From the palette: the station plays, and its dial is shown.
    function tuneTo(station) {
        app.tune(station)
        goTo("stations")
    }
    // The same for an internet radio; its list says if it did not start.
    property int liveAsked: 0
    function tuneLiveTo(radio) {
        liveAsked = app.tuneLive(radio)
        goTo("stations")
    }
    // The search tab with these words typed in.
    function searchFor(words) {
        searching().home()
        field.text = words
        field.forceActiveFocus()
    }

    MagicPopup {
        id: magic
        app: page.app
        onSetUp: page.window.openSettings("equalizer")
    }

    KanteCommandPalette {
        id: palette
        objectName: "palette"
        commands: Commands.commands({ modes: page.others, stations: Stations.sorted(JSON.parse(page.app.stations)),
                                      radios: JSON.parse(page.app.radios), live: now.air !== null, muse: page.app.muse,
                                      serverWays: JSON.parse(page.app.connection).serverWays === true,
                                      tempo: Tempo.changeable(page.app) !== null,
                                      head: Tracking.films(Tracking.of(JSON.parse(page.app.status))),
                                      follow: Tracking.switchable(JSON.parse(page.app.settings || "{}")) },
                                    Lang.t("de", "en"))
        // The stations are asked for when the list of them is first wanted.
        onOpenedChanged: {
            if (opened && page.app.stations === "[]") {
                page.app.loadStations()
            }
            if (opened && page.app.radios === "[]") {
                page.app.loadRadios()
            }
        }
        fallback: Commands.fallback(query, Lang.t("de", "en"))
        placeholderText: Lang.t("Befehl suchen …", "Search commands …")
        emptyText: Lang.t("Keine Treffer", "No matches")
        accessibleName: Lang.t("Befehle", "Commands")
        onTriggered: function (id) { Commands.run(page, id, query) }
    }

    // The search tab, opened: it is built by that.
    function searching() {
        tab = PlayerPage.Tab.Search
        return search.item
    }
    // Words typed lead to their hits from wherever the second card is.
    function look(words) {
        if (words === "" && !search.item) {
            return
        }
        var found = words === "" ? search.item : searching()
        found.home()
        found.words = words
    }
    function openLookBack() {
        field.clear()
        var found = searching()
        found.home()
        found.openLookBack()
    }
    function openMix() {
        field.clear()
        var found = searching()
        found.home()
        found.openMix()
    }
    function openSide(index) {
        tab = index
        if (index === PlayerPage.Tab.Search) {
            field.clear()
        }
        if (index === PlayerPage.Tab.Search || index === PlayerPage.Tab.Albums) {
            [search, albums][stack.currentIndex].item.home()
        }
    }

    // The booklet in sight on the side card, else null.
    readonly property Item bookletShown: {
        var pages = [search.item, albums.item][stack.currentIndex]
        return rest.visible && pages ? pages.bookletOnTop : null
    }
    // The button's second press leads back; for another song it turns the booklet to that one.
    function toggleBooklet(song) {
        if (bookletShown && bookletShown.song.id === song.id) {
            [search, albums][stack.currentIndex].item.back()
            return
        }
        openBooklet(song)
    }
    // The booklet opens on the side card: where one is open already, else over the albums if
    // they are shown, else over the search.
    function openBooklet(song) {
        var over = tab === PlayerPage.Tab.Albums ? [albums, search] : [search, albums]
        var held = over.find(function (late) { return late.item && late.item.hasBooklet() })
        var late = held || (tab === PlayerPage.Tab.Albums ? albums : search)
        tab = late === albums ? PlayerPage.Tab.Albums : PlayerPage.Tab.Search
        late.item.openBooklet(song)
    }

    // What was put on is seen at once, from its cover on.
    function showNow() {
        if (!wide) {
            tab = PlayerPage.Tab.Now
        }
        now.home()
    }

    // The queue is this page's: what a mode sang over it gives way.
    readonly property real fadeBackS: 1.5
    Component.onCompleted: app.toQueue(fadeBackS)

    title: names[wide ? PlayerPage.Tab.Now : tab]
    padding: 0
    globalToolBarStyle: Kirigami.ApplicationHeaderStyle.None
    background: Rectangle { color: KanteStyle.backgroundColor }
    KanteScope { target: page }

    QtObject {
        id: sizes
        readonly property real cardWidth: KanteStyle.unit(420)
        readonly property real wideFrom: KanteStyle.unit(760)
        readonly property real wideCard: KanteStyle.unit(384)
        readonly property real edge: KanteStyle.unit(12)
        readonly property real top: KanteStyle.unit(16)
        readonly property real margin: KanteStyle.unit(20)
        readonly property real barGap: KanteStyle.unit(6)
        readonly property real swatch: 32
        readonly property int coverPixels: 600
        // How much of the cover's colour the card takes on at most (`Theme.cardFill`).
        readonly property real tint: 0.16
    }

    // The colour's source: the cover once more, small and beside the window. The one in "Jetzt"
    // cannot be read while another tab is open. The colour before stays until the next is known.
    property bool coloured: false
    function takeColour() {
        if (swatch.shown) {
            colors.source = swatch
            colors.update()
            coloured = true
        } else if (!swatch.art) {
            coloured = false
        }
    }
    // Unless the next cover fails, or is not told at all: it failed before.
    property int colourWaitMs: 4000
    Connections {
        target: page.app
        function onCoverReady(id, size, url) {
            if (url === "" && id === swatch.art && size === swatch.pixels) {
                page.coloured = false
            }
        }
    }
    Timer {
        interval: page.colourWaitMs
        running: page.coloured && !swatch.shown
        onTriggered: page.coloured = false
    }
    Kirigami.ImageColors { id: colors }
    // The colour the card takes on.
    property color coverTint: colors.average
    Cover {
        id: swatch
        x: -2 * width
        width: sizes.swatch
        height: sizes.swatch
        app: page.app
        art: now.air ? now.air.cover : now.song ? now.song.cover || null : null
        pixels: sizes.coverPixels
        change: Cover.Change.AtOnce
        onShownChanged: page.takeColour()
        onArtChanged: page.takeColour()
    }

    // The cards lie still behind what scrolls.
    KantePolygon {
        id: card
        objectName: "card"
        visible: !page.greets
        x: page.wide ? sizes.edge : (parent.width - width) / 2
        y: sizes.edge
        height: parent.height - 2 * sizes.edge
        width: page.wide ? sizes.wideCard : Math.min(parent.width - 2 * sizes.edge, sizes.cardWidth)
        cutTopRight: KanteStyle.chamfer * 2
        fillColor: page.coloured ? Theme.cardFill(KanteStyle, KantePalette.light, page.coverTint, sizes.tint)
            : KanteStyle.cardColor
        Behavior on fillColor { ColorAnimation { duration: Kirigami.Units.longDuration } }
    }
    KantePolygon {
        id: side
        visible: page.wide && !page.greets
        anchors { left: card.right; right: parent.right; top: card.top; bottom: card.bottom }
        anchors { leftMargin: sizes.edge; rightMargin: sizes.edge }
        cutTopRight: KanteStyle.chamfer * 2
        fillColor: KanteStyle.cardColor
    }

    NowTab {
        id: now
        objectName: "now"
        anchors { fill: card; topMargin: sizes.top; bottomMargin: page.wide ? 0 : bar.height + sizes.barGap }
        visible: !page.greets && (page.wide || page.tab === PlayerPage.Tab.Now)
        app: page.app
        wide: page.wide
        // Kept by the window, among its other choices of look.
        display: page.window && page.window.uiDisplay || "wave"
        onDisplayPicked: function (name) { page.window.uiDisplay = name }
        visual: page.window && page.window.uiVisual || "night"
        onVisualPicked: function (name) { page.window.uiVisual = name }
        milk: page.window && page.window.milk || null
        coverColor: page.coloured ? colors.average : "transparent"
        onAlbumsWanted: page.tab = PlayerPage.Tab.Albums
        bookletOpen: page.bookletShown !== null
        magicOpen: magic.visible
        onBookletWanted: function (song) { page.toggleBooklet(song) }
        onMagicWanted: function (anchor) { magic.openAt(anchor) }
        onHeadphonesWanted: page.window.openSettings("headphones")
    }

    // Everything but "Jetzt": in its place, or beside it.
    ColumnLayout {
        id: rest
        objectName: "rest"
        anchors { fill: page.wide ? side : card; topMargin: sizes.top; bottomMargin: page.wide ? 0 : bar.height + sizes.barGap }
        visible: !page.greets && (page.wide || page.tab !== PlayerPage.Tab.Now)
        spacing: KanteStyle.unit(12)

        KanteTextField {
            id: field
            objectName: "words"
            visible: page.wide || page.tab === PlayerPage.Tab.Search
            Layout.fillWidth: true
            Layout.leftMargin: sizes.margin
            Layout.rightMargin: sizes.margin
            placeholderText: Lang.t("Songs, Alben, Künstler, Modi", "Songs, albums, artists, modes")
            Accessible.name: Lang.t("Suchen", "Search")
            inputMethodHints: Qt.ImhNoPredictiveText
            // Ready to type whenever its tab is opened; beside the player it waits to be asked.
            onVisibleChanged: {
                if (visible && !page.wide) {
                    forceActiveFocus()
                }
            }
            onTextChanged: page.look(text.trim())
            onAccepted: {
                page.searching().home()
                search.item.accepted()
            }
            Keys.onEscapePressed: clear()
        }
        Item {
            visible: page.wide
            Layout.fillWidth: true
            implicitHeight: sideBar.implicitHeight

            KanteTabBar {
                id: sideBar
                objectName: "sideBar"
                // Centred, but clear of the gear.
                x: Math.max(0, Math.min((parent.width - width) / 2, sideGear.x - width))
                width: Math.min(implicitWidth, sideGear.x)
                look: KanteTabBar.Look.Underline
                edgeColor: side.fillColor
                accessibleName: Lang.t("Bereiche", "Sections")
                model: [Lang.t("Start", "Start")].concat(page.names.slice(PlayerPage.Tab.Albums))
                icons: page.icons.slice(PlayerPage.Tab.Search)
                onActivated: function (index) { page.openSide(index + PlayerPage.Tab.Search) }
                // Over hits or an album's page no section is chosen, so a tap on it leads back.
                readonly property bool away: {
                    var open = [search.item, albums.item][stack.currentIndex]
                    return !!open && (open.depth > 1 || (stack.currentIndex === 0 && field.text.trim() !== ""))
                }
                Binding on currentIndex {
                    value: sideBar.away ? -1 : stack.currentIndex
                    restoreMode: Binding.RestoreNone
                }
            }
            Gear {
                id: sideGear
                objectName: "sideGear"
                anchors { right: parent.right; rightMargin: sizes.edge; verticalCenter: parent.verticalCenter }
            }
        }
        StackLayout {
            id: stack
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: page.sideTab - PlayerPage.Tab.Search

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
                id: albums
                sourceComponent: AlbumsTab {
                    app: page.app
                    onTop: page.isCurrentPage
                    onPlayed: page.showNow()
                }
            }
            LateTab {
                sourceComponent: StationsTab {
                    app: page.app
                    liveAsked: page.liveAsked
                }
            }
            LateTab {
                sourceComponent: ModesTab {
                    modes: page.others
                    staying: page.staying
                    stationStands: page.stationStands
                    covered: page.commandsOpen
                    onPicked: function (id) { page.leaveFor(id) }
                }
            }
        }
    }
    KanteTabBar {
        id: bar
        objectName: "tabBar"
        visible: !page.wide && !page.greets
        anchors { bottom: card.bottom; bottomMargin: sizes.barGap }
        // Centred, but clear of the gear.
        x: card.x + Math.max(0, Math.min((card.width - width) / 2, gear.x - card.x - width))
        width: Math.min(implicitWidth, gear.x - card.x)
        look: KanteTabBar.Look.Underline
        edgeColor: card.fillColor
        accessibleName: Lang.t("Bereiche", "Sections")
        model: page.barNames(gear.x - card.x)
        // Beside the gear the words may not fit with their icons: the icons go then.
        icons: page.iconsFit(model, gear.x - card.x) ? page.icons : []
        onActivated: function (index) { page.tab = index }
        // The bar sets its index itself on a tap, which would end a plain binding.
        Binding on currentIndex {
            value: page.tab
            restoreMode: Binding.RestoreNone
        }
    }

    Gear {
        id: gear
        objectName: "gear"
        visible: !page.wide && !page.greets
        anchors { right: card.right; rightMargin: sizes.barGap; verticalCenter: bar.verticalCenter }
    }
    // To the settings, from every tab. A click leaves the keys where they are.
    component Gear: KanteToolButton {
        display: QQC2.AbstractButton.IconOnly
        icon.name: "settings-configure"
        text: Lang.t("Einstellungen", "Settings")
        focusPolicy: Qt.TabFocus
        Accessible.name: text
        QQC2.ToolTip.text: KanteStyle.tipText(text + " (" + Commands.keys("settings", Lang.t("de", "en")) + ")")
        QQC2.ToolTip.visible: hovered
        onClicked: page.window.openSettings()
    }

    // Built when first opened, then kept: the place in its list stays. Not while greeting, which
    // nothing is asked of a server for.
    component LateTab: Loader {
        readonly property bool due: !page.greets && StackLayout.isCurrentItem && (page.wide || page.tab !== PlayerPage.Tab.Now)
        active: false
        onDueChanged: active = !page.greets && (active || due)
        Component.onCompleted: active = due
    }

    UndoToast {
        app: page.app
        anchors {
            bottom: card.bottom
            bottomMargin: (bar.visible ? bar.height : 0) + 2 * sizes.barGap
            horizontalCenter: card.horizontalCenter
        }
        width: Math.min(implicitWidth, card.width - 2 * sizes.edge)
    }

    Welcome {
        anchors.fill: parent
        visible: page.greets
        app: page.app
        onSettingsWanted: page.window.openSettings()
    }

    TroubleMessage { app: page.app }
}
