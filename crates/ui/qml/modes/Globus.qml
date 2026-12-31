import QtQuick
import QtQuick.Layouts
import QtCore
import org.kde.kirigami as Kirigami
import Kante
import ".."
import "globus.js" as Globe
import "../kept.js" as Kept
import "../framerate.js" as Rate

// Globus: the world's internet radios as lights on the night earth. Turn it; where it comes to
// rest under the crosshair, that place plays.
//
//   drag, wheel, pinch, keys ──► GlobusStage (buehne's globe) ──► rest 0.8 s ──► loadPlace
//        click a light ──► flies there ──┘                                        └► tuneStation
//
// The card says place and station and goes through the place's stations.
ModePage {
    id: page
    byPointer: true
    ofRadio: true

    title: t("Globus", "Globe")
    thought: t("Radio ist ein Ort: dreh die Erde, und wo sie ruht, hörst du, was dort gerade läuft.",
               "Radio is a place: turn the earth, and where it rests you hear what is on there.")
    needs: t("Die Senderliste von Radio Browser, einem freien Verzeichnis (nach deinem Einverständnis), und für die Erdkugel eine Grafikkarte mit Vulkan.",
             "The station list of Radio Browser, a free directory (after your yes), and, for the globe, a graphics card with Vulkan.")

    readonly property int restMs: 800
    readonly property int sunMs: 60000
    // Pixels of a picture 1080 high that a click and a finger may miss a light by.
    readonly property real mouseReach: 12
    readonly property real fingerReach: 24
    // Of the picture's height a key press drags; the height changes by this factor.
    readonly property real keyDrag: 0.08
    readonly property real keyNearer: 0.8
    // Below this width the card spans the picture.
    readonly property int narrowBelow: KanteStyle.unit(560)

    property bool vulkan: GraphicsInfo.api === GraphicsInfo.Vulkan
    // The window draws without it. Not the same as `!vulkan`: until the page stands in a
    // window, how it draws is not known, and `pageStack.push` makes it before that.
    readonly property bool flat: !vulkan && GraphicsInfo.api !== GraphicsInfo.Unknown
    property url stageFile: "GlobusStage.qml"
    property url memoryFile: app.memoryFile
    readonly property alias memory: seen
    readonly property var stage: loader.item
    readonly property bool motion: KanteStyle.motion && Kirigami.Units.longDuration > 0
    /** Pictures a second the globe draws at most, 0: as the screen. */
    readonly property int rate: Rate.limit(app.settings)

    // ---- what there is -------------------------------------------------------------------

    readonly property var places: load.phase === "ok"
        ? Globe.written(JSON.parse(app.places), t("%1, ohne genauen Ort", "%1, exact place unknown")) : []
    readonly property var named: places.reduce(function (all, p) { all[p.id] = p; return all }, ({}))
    readonly property var kept: app ? JSON.parse(app.kept) : []
    readonly property string stagePlaces: JSON.stringify(places)
    readonly property bool unasked: radio.revoked || (load.phase === "failed" && load.reason === "no-consent")
    // The person's yes as the settings have it.
    readonly property bool agreed: settings["radio-browser"] === true
    onAgreedChanged: {
        // Asked anew once the yes changed; with the places otherwise.
        if (load.phase === "ok") {
            app.loadKept()
        }
        if (agreed && unasked) {
            allow()
        }
    }

    // ---- what is chosen ------------------------------------------------------------------

    property alias stationWaitMs: radio.stationWaitMs
    property alias failedWaitMs: radio.failedWaitMs
    readonly property alias held: radio.held
    readonly property alias index: radio.index
    readonly property alias station: radio.station
    readonly property alias listed: radio.listed
    readonly property alias chosen: radio.chosen
    readonly property bool silent: radio.wish === "given"
    readonly property bool sounding: listed !== null && listed.state === "playing"

    GlobusRadio {
        id: radio
        app: page.app
        status: page.status
        ready: load.phase === "ok"
    }

    function step(by) {
        radio.step(by)
    }
    // Keeps the station `id`, or drops it.
    function keep(id) {
        Kept.toggle(app, kept, id)
    }
    function keepOn() {
        if (station) {
            keep(station.id)
        }
        return station !== null
    }
    function pick(i) {
        radio.pick(i)
    }
    function refused() {
        radio.refused()
    }

    // The yes is there again, maybe given in the settings: the keys stay where they are.
    function allow() {
        radio.revoked = false
        if (load.phase !== "ok") {
            load.request = app.loadPlaces()
        }
    }

    function takeKeys() {
        if (flat) {
            side.enter()
        } else {
            view.forceActiveFocus()
        }
    }

    // ---- the side card -------------------------------------------------------------------

    // "" none, "find" the search, "place" the stations of the place held. Without the globe
    // the search is there unasked.
    property string opened: ""
    readonly property string panel: opened !== "" ? opened : flat ? "find" : ""
    // From here the card stands beside the globe, below it lies over it.
    readonly property int sheetBelow: KanteStyle.unit(840)
    readonly property bool sheet: width < sheetBelow || !vulkan
    // What the card says of the station, for where the card cannot be.
    readonly property string stateLine: card.line
    readonly property real panelWidth: KanteStyle.unit(360)
    // The share of the picture under the card: the globe stands in the rest.
    readonly property real beside: panel !== "" && !sheet ? panelWidth / width : 0
    property var dice: Math.random

    function show(view) {
        opened = view
        Qt.callLater(side.enter)
    }
    function find() {
        show("find")
    }
    function showPlace() {
        show("place")
    }

    // Closed; without the globe the search is what is left. False: nothing to close.
    function back() {
        // Under the question for the yes the card cannot be seen.
        if (unasked || flat && panel === "find") {
            return false
        }
        if (flat) {
            show("find")
            return true
        }
        opened = ""
        takeKeys()
        return true
    }

    // Flies to the place and plays it, or the one station of it.
    function choose(id, stationId) {
        fresh = false
        steered = false
        aimed = ""
        rest.stop()
        if (stage) {
            stage.fly(id)
        }
        radio.choose(id, stationId)
        if (flat) {
            show("place")
        } else if (sheet) {
            back()
        }
    }

    function random() {
        var id = Globe.random(places, chosen, dice)
        if (id !== "") {
            choose(id, "")
        }
    }

    // ---- turning -------------------------------------------------------------------------

    // The person has moved the globe: once it rests, its place plays.
    property bool steered: false
    // The light a click flies to: it goes before whatever else lies under the crosshair.
    property string aimed: ""

    function steer() {
        fresh = false
        steered = true
        rest.restart()
    }

    function arrive() {
        // A drag or two fingers on a card do not hold the globe.
        var held = (drag.active && !drag.off) || (pinch.active && !pinch.off)
        if (!stage || stage.moving || held) {
            return
        }
        remember()
        if (!steered) {
            return
        }
        steered = false
        radio.play(aimed || resting())
        aimed = ""
    }

    function playHere() {
        if (!stage) {
            return
        }
        rest.stop()
        steered = false
        aimed = ""
        radio.go(other(stage.underCross(fingerReach)))
    }

    // A town and an area may share a spot: asked for again, the other one.
    function other(id) {
        var twin = id ? stage.twin(id) : ""
        return twin && chosen === id ? twin : id
    }

    // The place to rest on; one chosen on that spot stays.
    function resting() {
        var id = stage.underCross(fingerReach)
        return id && chosen && stage.twin(id) === chosen ? chosen : id
    }

    function nudge(dx, dy) {
        if (!stage) {
            return
        }
        aimed = ""
        stage.drag(dx, dy)
        steer()
    }

    function nearer(factor) {
        if (!stage) {
            return
        }
        aimed = ""
        stage.zoom(factor)
        steer()
    }

    // ---- where one was -------------------------------------------------------------------

    Settings {
        id: seen
        category: "globus"
        location: page.memoryFile
        property real lat: 0
        property real lon: 0
        property real height: -1
    }

    // No view from before, and the person has not moved yet.
    property bool fresh: false

    function begin(item) {
        fresh = seen.height <= 0
        var year = new Date().getFullYear()
        var eye = Globe.start(seen, new Date(year, 0, 1).getTimezoneOffset(),
                              new Date(year, 6, 1).getTimezoneOffset())
        item.look(eye.lat, eye.lon, eye.height)
    }

    // The first view again once the places are there: the south by its town.
    function settle() {
        if (!fresh || !stage) {
            return
        }
        var town = Globe.southern(places, stage.zoneCity())
        if (town) {
            stage.look(town.lat, town.lon, Globe.FIRST_HEIGHT)
        }
    }

    function remember() {
        if (!stage) {
            return
        }
        var eye = stage.eye()
        seen.lat = eye.x
        seen.lon = eye.y
        seen.height = eye.z
    }

    // ---- loading -------------------------------------------------------------------------

    function ask() {
        if (app && load.phase === "idle") {
            load.request = app.loadPlaces()
        }
    }
    onVulkanChanged: ask()
    Component.onCompleted: ask()

    Connections {
        target: page.stage
        function onMovingChanged() {
            if (!page.stage.moving) {
                rest.restart()
            }
        }
    }

    Timer { id: rest; interval: page.restMs; onTriggered: page.arrive() }
    Timer {
        interval: page.sunMs
        repeat: true
        running: page.stage !== null && page.visible
        onTriggered: page.stage.tick()
    }

    // ---- the keys ------------------------------------------------------------------------

    // Space: a station given up is tried again, as a failed one; else pause and play.
    function playPause() {
        if (silent) {
            radio.retry()
            return true
        }
        if (!listed) {
            return false
        }
        if (status.paused || listed.state === "failed") {
            app.resume()
        } else {
            app.pause()
        }
        return true
    }

    // The keys that turn and zoom the globe.
    function turn(key) {
        switch (key) {
        case Qt.Key_Left: nudge(keyDrag, 0); return true
        case Qt.Key_Right: nudge(-keyDrag, 0); return true
        case Qt.Key_Up: nudge(0, keyDrag); return true
        case Qt.Key_Down: nudge(0, -keyDrag); return true
        case Qt.Key_Plus:
        case Qt.Key_Equal: nearer(keyNearer); return true
        case Qt.Key_Minus: nearer(1 / keyNearer); return true
        }
        return false
    }

    function press(key) {
        if (key === Qt.Key_Escape) {
            return panel !== "" && back()
        }
        switch (key) {
        case Qt.Key_Slash: find(); return true
        case Qt.Key_Z: random(); return true
        case Qt.Key_Return:
        case Qt.Key_Enter: playHere(); return true
        case Qt.Key_PageDown: step(1); return true
        case Qt.Key_PageUp: step(-1); return true
        case Qt.Key_Space: return playPause()
        case Qt.Key_S: return keepOn()
        }
        return turn(key)
    }
    // Ctrl with the arrows is the window's: skip and volume.
    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_F && event.modifiers & Qt.ControlModifier) {
            find()
            event.accepted = true
            return
        }
        if (!(event.modifiers & (Qt.ControlModifier | Qt.AltModifier))) {
            // A held S keeps once.
            event.accepted = Kept.sKey(event) === "held" || press(event.key)
        }
    }

    // A card over the globe: clicks and the wheel end here.
    component Shield: MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onWheel: function (event) { event.accepted = true }
    }

    // Whether a card lies at this point of the picture.
    function covered(at) {
        return [card, side, tools, asking].some(function (over) {
            return over.visible && over.contains(over.mapFromItem(view, at.x, at.y))
        })
    }

    // ---- the picture ---------------------------------------------------------------------

    Rectangle {
        id: view
        anchors.fill: parent
        color: KanteStyle.stageColor
        visible: page.vulkan

        Accessible.role: Accessible.Graphic
        Accessible.name: page.t("Globus", "Globe") + (card.visible ? ": " + card.placeText + ", " + card.stationText : "")

        Loader {
            id: loader
            objectName: "stage"
            anchors.fill: parent
            Component.onCompleted: {
                if (page.vulkan) {
                    setSource(page.stageFile, { view: page })
                }
            }
        }
        Connections {
            target: page
            function onVulkanChanged() {
                if (page.vulkan && loader.source.toString() === "") {
                    loader.setSource(page.stageFile, { view: page })
                }
            }
        }

        DragHandler {
            id: drag
            target: null
            property point last
            property bool off: false
            onActiveChanged: {
                if (active) {
                    off = page.covered(centroid.pressPosition)
                }
                if (off) {
                    return
                }
                if (active) {
                    last = Qt.point(0, 0)
                    page.aimed = ""
                    rest.stop()
                    return
                }
                if (page.stage) {
                    page.stage.glide(centroid.velocity.x / view.height, centroid.velocity.y / view.height)
                    page.steer()
                }
            }
            onActiveTranslationChanged: {
                if (!active || off || !page.stage) {
                    return
                }
                page.stage.drag((activeTranslation.x - last.x) / view.height, (activeTranslation.y - last.y) / view.height)
                last = Qt.point(activeTranslation.x, activeTranslation.y)
            }
        }
        PinchHandler {
            id: pinch
            target: null
            property real last: 1
            property bool off: false
            onActiveChanged: {
                last = 1
                if (active) {
                    off = page.covered(centroid.position)
                }
                if (off) {
                    return
                }
                if (active) {
                    page.aimed = ""
                } else {
                    page.steer()
                }
            }
            onActiveScaleChanged: {
                if (active && !off && page.stage && activeScale > 0) {
                    page.stage.zoom(last / activeScale)
                    last = activeScale
                }
            }
        }
        WheelHandler {
            objectName: "wheel"
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            // A notch is 120.
            onWheel: function (event) { page.nearer(Math.pow(page.keyNearer, event.angleDelta.y / 120)) }
        }
        TapHandler {
            onTapped: function (point, button) {
                view.forceActiveFocus()
                if (!page.stage) {
                    return
                }
                var reach = point.device.type === PointerDevice.TouchScreen ? page.fingerReach : page.mouseReach
                var id = page.other(page.stage.placeAt(point.position.x, point.position.y, reach))
                if (id === "") {
                    return
                }
                page.aimed = id
                page.stage.fly(id)
                page.steer()
            }
        }
    }

    // ---- place and station ---------------------------------------------------------------

    GlobusCard {
        objectName: "card"
        id: card
        page: page
        // Narrow or without the globe, the side card takes its place.
        visible: !page.unasked && page.held.id !== "" && page.named[page.held.id] !== undefined
                 && (page.panel === "" || !page.sheet)
        anchors.left: parent.left
        anchors.bottom: parent.bottom
        anchors.margins: page.margin
        width: page.width < page.narrowBelow ? page.width - 2 * page.margin : KanteStyle.unit(420)
    }

    // Backed, to be read on the night and the day of the globe.
    KanteCard {
        id: tools
        visible: page.vulkan && !page.unasked && load.phase === "ok"
        x: page.margin
        y: page.headRoom
        color: KanteStyle.backgroundColor
        width: toolRow.implicitWidth + 2 * KanteStyle.unit(8)
        height: toolRow.implicitHeight + 2 * KanteStyle.unit(8)
        Shield {}
        Row {
        id: toolRow
        anchors.centerIn: parent
        spacing: KanteStyle.unit(8)
        KanteButton {
            objectName: "searchButton"
            text: page.t("Suchen", "Search")
            onClicked: page.find()
        }
        KanteButton {
            objectName: "randomButton"
            text: page.t("Zufallsort", "Random place")
            onClicked: page.random()
        }
        }
    }

    GlobusPanel {
        id: side
        objectName: "panel"
        page: page
        visible: page.panel !== "" && !page.unasked && load.phase === "ok"
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: page.margin
        width: page.sheet ? page.width - 2 * page.margin : page.panelWidth
        height: page.height - page.headRoom - page.margin - (page.sheet ? KanteStyle.unit(48) : 0)
    }

    // ---- what stands in the way ----------------------------------------------------------

    KanteCard {
        id: asking
        objectName: "consent"
        visible: page.unasked
        anchors.centerIn: parent
        width: Math.min(parent.width - 2 * page.margin, KanteStyle.unit(480))
        height: consent.implicitHeight + 2 * KanteStyle.unit(16)
        Shield {}
        RadioConsent {
            id: consent
            anchors.fill: parent
            anchors.margins: KanteStyle.unit(16)
            app: page.app
            onAgreed: {
                page.allow()
                // The button just pressed keeps the keys.
                page.takeKeys()
            }
        }
    }

    LoadState {
        id: load
        objectName: "load"
        app: page.app
        display: !page.unasked
        loadingTitle: page.t("Lädt die Sender der Welt …", "Loading the world's stations …")
        emptyTitle: page.t("Keine Orte", "No places")
        emptyText: page.t("Radio Browser hat keine Sender geliefert.", "Radio Browser sent no stations.")
        onFinished: function (kind, outcome) {
            if (outcome === "ok") {
                page.settle()
                // Looked up in the list just read.
                page.app.loadKept()
            }
        }
    }
    KanteButton {
        visible: load.phase === "failed" && !page.unasked
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: load.bottom
        anchors.topMargin: KanteStyle.unit(12)
        text: page.t("Erneut versuchen", "Try again")
        onClicked: load.request = page.app.loadPlaces()
    }
}
