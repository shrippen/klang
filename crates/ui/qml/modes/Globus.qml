import QtQuick
import QtQuick.Layouts
import QtCore
import org.kde.kirigami as Kirigami
import Kante
import ".."
import "globus.js" as Globe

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
    needs: t("Die Senderliste von Radio Browser, einem freien Verzeichnis (nach deinem Einverständnis), und eine Grafikkarte mit Vulkan.",
             "The station list of Radio Browser, a free directory (after your yes), and a graphics card with Vulkan.")

    readonly property int restMs: 800
    readonly property int sunMs: 60000
    // A station that does not play gives way after this long, sooner once it has failed.
    property int stationWaitMs: 8000
    property int failedWaitMs: 1500
    // Pixels of a picture 1080 high that a click and a finger may miss a light by.
    readonly property real mouseReach: 12
    readonly property real fingerReach: 24
    // Of the picture's height a key press drags; the height changes by this factor.
    readonly property real keyDrag: 0.08
    readonly property real keyNearer: 0.8
    // Below this width the card spans the picture.
    readonly property int narrowBelow: KanteStyle.unit(560)

    property bool vulkan: GraphicsInfo.api === GraphicsInfo.Vulkan
    property url stageFile: "GlobusStage.qml"
    property url memoryFile: StandardPaths.writableLocation(StandardPaths.AppConfigLocation) + "/globus.conf"
    readonly property alias memory: seen
    readonly property var stage: loader.item
    readonly property bool motion: KanteStyle.motion && Kirigami.Units.longDuration > 0

    // ---- what there is -------------------------------------------------------------------

    readonly property var places: load.phase === "ok"
        ? Globe.written(JSON.parse(app.places), t("%1, ohne genauen Ort", "%1, exact place unknown")) : []
    readonly property var named: places.reduce(function (all, p) { all[p.id] = p; return all }, ({}))
    readonly property string stagePlaces: JSON.stringify(places)
    // The yes was taken back while the globe was open.
    property bool revoked: false
    readonly property bool unasked: revoked || (load.phase === "failed" && load.reason === "no-consent")

    // The station of the list that is on, and where.
    readonly property var listed: onAir && onAir.placeId ? onAir : null
    readonly property bool sounding: listed !== null && listed.state === "playing"

    // ---- what is chosen ------------------------------------------------------------------

    // The place whose stations were asked for, those held and the one among them.
    property string asked: ""
    property var held: ({ id: "", stations: [] })
    property int index: 0
    property int request: 0
    // Whether the stations asked for are to be played as they come.
    property bool toPlay: false
    readonly property string chosen: asked || (listed ? listed.placeId : held.id)
    readonly property var station: held.stations[index] || null

    function open(id, play) {
        giveUp()
        asked = id
        toPlay = play
        request = app.loadPlace(id)
    }

    // Plays the place, unless it plays already.
    function play(id) {
        var on = listed && listed.placeId === id && listed.state !== "failed"
        if (id === "" || (on && !asked)) {
            return
        }
        open(id, true)
    }

    property int tuneRequest: 0

    function tune(i) {
        passed(sounds())
        passed(held.stations[i].id)
        index = i
        tuneRequest = app.tuneStation(held.stations[i].id)
    }

    // To the next (1) or the one before (-1) of the place's stations.
    function step(by) {
        if (held.stations.length > 1) {
            seek(by)
        }
    }

    // ---- a station that does not play ----------------------------------------------------

    // While seeking, the next one follows: `way` round the list, `tried` of them so far.
    property bool seeking: false
    property int way: 1
    property int tried: 0
    // The one tuned last was on air; none of the place's plays.
    property bool heard: false
    property bool silent: false
    // What was on as we asked, and what we asked for: an old status may still name it.
    property var past: ({})

    // The station or song the status names, "" none. From `status` itself: what is bound to
    // it may still be behind while it changes.
    function sounds() {
        var air = status.onAir
        return air ? air.station || air.id : status.song ? status.song.id : ""
    }

    function passed(id) {
        if (id !== "") {
            past[id] = true
        }
    }

    // Tunes the station `by` places on and watches whether it plays.
    function seek(by) {
        giveUp()
        way = by || 1
        tried = 1
        start((index + by + held.stations.length) % held.stations.length)
    }

    function start(i) {
        seeking = true
        heard = false
        patience.restart()
        failing.stop()
        tune(i)
    }

    // The service says nothing else of a yes taken back: the globe asks for it again.
    function refused() {
        giveUp()
        asked = ""
        revoked = true
    }

    function giveUp() {
        seeking = false
        silent = false
        patience.stop()
        failing.stop()
    }

    function passOn() {
        var n = held.stations.length
        if (status.paused || n === 0) {
            giveUp()
            return
        }
        if (tried >= n) {
            giveUp()
            silent = true
            return
        }
        tried++
        start((index + way + n) % n)
    }

    // What the player says of the station tuned. Once it was on, anything else ends the search;
    // before, only what is neither old nor ours.
    function watch() {
        if (!seeking || !station) {
            return
        }
        var now = sounds()
        var air = status.onAir
        if (!air || !air.placeId || now !== station.id) {
            if (heard || (now !== "" && !past[now])) {
                giveUp()
            }
            return
        }
        heard = true
        past = ({})
        if (air.state === "playing") {
            giveUp()
        } else if (air.state !== "failed") {
            failing.stop()
        } else if (!failing.running) {
            failing.start()
        }
    }

    Timer { id: patience; interval: page.stationWaitMs; onTriggered: page.passOn() }
    Timer {
        id: failing
        interval: page.failedWaitMs
        onTriggered: page.passOn()
    }

    function brought() {
        var place = JSON.parse(app.place)
        if (place.id !== asked) {
            return
        }
        asked = ""
        held = place
        if (toPlay) {
            index = 0
            seek(0)
            return
        }
        var heard = listed ? held.stations.findIndex(function (s) { return s.id === listed.station }) : -1
        index = Math.max(0, heard)
    }

    // A station already on (the mode opened again): its place's stations, to step through.
    function follow() {
        if (listed && listed.placeId !== held.id && !asked && load.phase === "ok") {
            open(listed.placeId, false)
        }
    }
    onStatusChanged: watch()
    readonly property string listedPlace: listed ? listed.placeId : ""
    onListedPlaceChanged: follow()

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
        if (!stage || stage.moving || drag.active || pinch.active) {
            return
        }
        remember()
        if (!steered) {
            return
        }
        steered = false
        play(aimed || resting())
        aimed = ""
    }

    function playHere() {
        if (!stage) {
            return
        }
        rest.stop()
        steered = false
        aimed = ""
        play(other(stage.underCross(fingerReach)))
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
        if (vulkan && app && load.phase === "idle") {
            load.request = app.loadPlaces()
        }
    }
    onVulkanChanged: ask()
    Component.onCompleted: ask()

    Connections {
        target: page.app
        function onLoaded(id, kind, outcome, reason) {
            if ((id === page.request || id === page.tuneRequest) && reason === "no-consent") {
                page.refused()
                return
            }
            if (id !== page.request) {
                return
            }
            page.request = 0
            if (outcome === "ok") {
                page.brought()
            } else {
                page.asked = ""
            }
        }
    }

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

    // Space, while a station of the list is on; a failed one is tried again.
    function playPause() {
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

    function press(key) {
        switch (key) {
        case Qt.Key_Left: nudge(keyDrag, 0); return true
        case Qt.Key_Right: nudge(-keyDrag, 0); return true
        case Qt.Key_Up: nudge(0, keyDrag); return true
        case Qt.Key_Down: nudge(0, -keyDrag); return true
        case Qt.Key_Plus:
        case Qt.Key_Equal: nearer(keyNearer); return true
        case Qt.Key_Minus: nearer(1 / keyNearer); return true
        case Qt.Key_Return:
        case Qt.Key_Enter: playHere(); return true
        case Qt.Key_PageDown: step(1); return true
        case Qt.Key_PageUp: step(-1); return true
        case Qt.Key_Space: return playPause()
        }
        return false
    }
    // Ctrl with the arrows is the window's: skip and volume.
    Keys.onPressed: function (event) {
        if (!(event.modifiers & (Qt.ControlModifier | Qt.AltModifier))) {
            event.accepted = press(event.key)
        }
    }

    // A card over the globe: clicks and the wheel end here.
    component Shield: MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onWheel: function (event) { event.accepted = true }
    }

    // ---- the picture ---------------------------------------------------------------------

    Rectangle {
        id: view
        anchors.fill: parent
        color: KanteStyle.stageColor
        visible: page.vulkan

        Accessible.role: Accessible.Graphic
        Accessible.name: page.t("Globus", "Globe") + (card.visible ? ": " + placeName.text + ", " + stationName.text : "")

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
            onActiveChanged: {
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
                if (!active || !page.stage) {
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
            onActiveChanged: {
                last = 1
                if (active) {
                    page.aimed = ""
                } else {
                    page.steer()
                }
            }
            onActiveScaleChanged: {
                if (active && page.stage && activeScale > 0) {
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
                page.forceActiveFocus()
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

    KanteCard {
        objectName: "card"
        id: card
        visible: page.vulkan && !page.unasked && page.held.id !== "" && page.named[page.held.id] !== undefined
        anchors.left: parent.left
        anchors.bottom: parent.bottom
        anchors.margins: page.margin
        width: page.width < page.narrowBelow ? page.width - 2 * page.margin : KanteStyle.unit(420)
        // Opaque: names lie on the picture beneath.
        color: KanteStyle.backgroundColor
        implicitHeight: lines.implicitHeight + 2 * KanteStyle.unit(16)
        height: implicitHeight

        Shield {}

        ColumnLayout {
            id: lines
            anchors.fill: parent
            anchors.margins: KanteStyle.unit(16)
            spacing: KanteStyle.unit(4)

            KanteHeading {
                id: placeName
                objectName: "placeName"
                Layout.fillWidth: true
                elide: Text.ElideRight
                textFormat: Text.PlainText
                text: page.named[page.held.id] ? page.named[page.held.id].name : ""
            }
            Text {
                id: stationName
                objectName: "stationName"
                Layout.fillWidth: true
                elide: Text.ElideRight
                textFormat: Text.PlainText
                color: KanteStyle.textColor
                font: KanteStyle.defaultFont
                text: !page.station ? "" : page.listed && page.listed.station === page.station.id ? page.listed.name : page.station.name
            }
            Text {
                objectName: "aboutStation"
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                textFormat: Text.PlainText
                color: KanteStyle.mutedTextColor
                font: KanteStyle.defaultFont
                text: page.aboutStation()
            }
            RowLayout {
                spacing: KanteStyle.unit(8)
                KanteButton {
                    objectName: "previousStation"
                    text: page.t("Voriger Sender", "Previous station")
                    enabled: page.held.stations.length > 1
                    onClicked: page.step(-1)
                }
                KanteButton {
                    objectName: "nextStation"
                    text: page.t("Nächster Sender", "Next station")
                    enabled: page.held.stations.length > 1
                    onClicked: page.step(1)
                }
            }
        }
    }

    // "3 of 12", what the station's connection says, and that it is not encrypted.
    function aboutStation() {
        if (!station) {
            return ""
        }
        var words = [t("%1 von %2", "%1 of %2").replace("%1", index + 1).replace("%2", held.stations.length)]
        var states = {
            connecting: t("Verbinde …", "Connecting …"),
            buffering: t("Puffert …", "Buffering …"),
            retrying: t("Verbindung wird neu versucht", "Trying to connect again"),
            failed: t("Sender nicht abspielbar", "Station cannot be played")
        }
        if (silent) {
            words.push(t("Kein Sender dieses Orts spielt", "No station of this place plays"))
        } else if (listed && listed.station === station.id && states[listed.state]) {
            words.push(states[listed.state] + (listed.why ? " (" + listed.why + ")" : ""))
        }
        if (!station.secure) {
            words.push(t("unverschlüsselt", "not encrypted"))
        }
        return words.join(" · ")
    }

    // ---- what stands in the way ----------------------------------------------------------

    KanteEmptyState {
        objectName: "noVulkan"
        visible: !page.vulkan
        anchors.centerIn: parent
        width: Math.min(parent.width - 2 * page.margin, KanteStyle.unit(420))
        title: page.t("Der Globus braucht Vulkan", "The globe needs Vulkan")
        text: page.t("Auf diesem Rechner kann klang die Erdkugel nicht zeichnen. Die Radios deines Servers findest du unter „Sender“.",
                     "klang cannot draw the globe on this computer. Your server's radios are under “Stations”.")
    }

    KanteCard {
        objectName: "consent"
        visible: page.vulkan && page.unasked
        anchors.centerIn: parent
        width: Math.min(parent.width - 2 * page.margin, KanteStyle.unit(480))
        height: asking.implicitHeight + 2 * KanteStyle.unit(16)
        Shield {}
        RadioConsent {
            id: asking
            anchors.fill: parent
            anchors.margins: KanteStyle.unit(16)
            app: page.app
            onAgreed: {
                page.revoked = false
                if (load.phase !== "ok") {
                    load.request = page.app.loadPlaces()
                }
            }
        }
    }

    LoadState {
        id: load
        objectName: "load"
        app: page.app
        display: page.vulkan && !page.unasked
        loadingTitle: page.t("Lädt die Sender der Welt …", "Loading the world's stations …")
        emptyTitle: page.t("Keine Orte", "No places")
        emptyText: page.t("Radio Browser hat keine Sender geliefert.", "Radio Browser sent no stations.")
        onFinished: function (kind, outcome) {
            if (outcome === "ok") {
                page.follow()
                page.settle()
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
