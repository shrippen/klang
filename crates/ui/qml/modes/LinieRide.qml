import QtQuick
import org.kde.kirigami as Kirigami
import Kante
import "linie.js" as Line

// The window of the train: the 3D ride (LinieStage, on Vulkan) and, until its picture is
// there or where it cannot be, the drawn carriage (LinieCarriage). Turns the page into what
// the ride is told.
Item {
    id: view

    /** The Linie page. */
    required property var host

    readonly property var song: host.heard.song
    // The ride's picture is up.
    readonly property bool riding: stage.visible && stage.item !== null && stage.item.ready && !stage.item.failed

    // ---- what the ride is told -----------------------------------------------------------
    readonly property string stops: JSON.stringify(Line.ride(host.entries, host.catalog))
    readonly property string line: JSON.stringify({
        current: host.current,
        left: host.songLength > 0 ? Math.max(0, host.songLength - host.position) : null,
        again: host.looping,
        bpm: song && song.bpm || 0
    })
    readonly property bool running: host.heard.running === true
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
                                   host.t("Schwarzes Loch", "Black hole")]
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
    // Loaded only on Vulkan: the item's type exists only in the app.
    Loader {
        id: stage
        objectName: "stage"
        anchors.fill: parent
        active: GraphicsInfo.api === GraphicsInfo.Vulkan
        // Without a song there is no world outside: the drawn carriage stays.
        visible: view.host.current >= 0
        Component.onCompleted: setSource("LinieStage.qml", { view: view })
    }
}
