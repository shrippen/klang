import QtQuick
import org.kde.kirigami as Kirigami
import Kante
import "linie.js" as Line
import "../framerate.js" as Rate

// The window of the train: the 3D ride (LinieStage, on Vulkan) and, until its picture is
// there or where it cannot be, the drawn carriage (LinieCarriage). Turns the page into what
// the ride is told.
Item {
    id: view

    /** The Linie page. */
    required property var host

    readonly property var song: host.heard.song
    /** Pictures a second the ride draws at most, 0: as the screen. */
    readonly property int rate: Rate.limit(host.app.settings)
    // The ride's item draws with Vulkan only, and its type exists only in the app: a test
    // says otherwise and puts a stand-in.
    property bool vulkan: GraphicsInfo.api === GraphicsInfo.Vulkan
    property url stageFile: "LinieStage.qml"
    // The ride's picture is up.
    readonly property bool riding: stage.visible && stage.item !== null && stage.item.ready && !stage.item.failed

    // ---- what the ride is told -----------------------------------------------------------
    readonly property string stops: JSON.stringify(Line.ride(host.entries, host.catalog))
    readonly property string line: JSON.stringify({
        current: host.current,
        left: !host.onStation && host.songLength > 0 ? Math.max(0, host.songLength - host.position) / host.pace : null,
        again: host.looping,
        bpm: song && song.bpm || 0
    })
    readonly property bool running: !host.onStation && host.heard.running === true
    readonly property bool motion: KanteStyle.motion && Kirigami.Units.longDuration > 0
    // Where the pointer is, from the middle: the passenger leans that way.
    readonly property point lean: pointer.hovered
        ? Qt.point(pointer.point.position.x / width - 0.5, pointer.point.position.y / height - 0.5)
        : Qt.point(0, 0)

    readonly property var art: song ? song.cover || null : null
    readonly property int coverPixels: 300
    property string cover: ""
    function askCover() { cover = art && riding ? host.app.cover(art, coverPixels) : "" }
    onArtChanged: askCover()
    onRidingChanged: askCover()

    readonly property var worlds: [host.t("Stadt bei Nacht", "City by night"), host.t("Bergwerk", "Mine"),
                                   host.t("Schwarzes Loch", "Black hole"),
                                   host.t("Küste im Morgenlicht", "Coast in the morning")]
    Accessible.role: Accessible.Graphic
    Accessible.ignored: !riding || !song
    Accessible.name: riding && song ? song.title + ", " + song.artist + ". " + (worlds[stage.item.world] || "") : ""

    Connections {
        target: view.host.app
        function onCoverReady(id, size, url) {
            if (id === view.art && size === view.coverPixels) {
                view.cover = url
            }
        }
    }
    HoverHandler { id: pointer }

    LinieCarriage {
        objectName: "carriage"
        host: view.host
        visible: !view.riding
        anchors.fill: parent
    }
    // Loaded only on Vulkan and with a song: without one there is no world outside, the drawn
    // carriage stays, and the next ride begins anew.
    Loader {
        id: stage
        objectName: "stage"
        anchors.fill: parent
        readonly property bool wanted: view.vulkan && view.host.current >= 0
        visible: view.host.current >= 0
        function load() {
            if (!wanted) {
                source = ""
            } else if (source.toString() === "") {
                setSource(view.stageFile, { view: view })
            }
        }
        onWantedChanged: load()
        Component.onCompleted: load()
    }
}
