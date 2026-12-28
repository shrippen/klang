import QtQuick
import QtCore

// What both windows hold of Milkdrop: the choices kept, and which of the two chooses the
// preset. The other shows the same one.
//
//   big window's picture ──chooses──► preset ──followed by──► miniplayer's
//   (unseen or gone: the miniplayer's chooses and goes on with the same)
QtObject {
    id: milk

    // Kept where the window keeps its choices (Main.qml `ui`).
    property Settings store: Settings {
        id: kept
        category: "ui"
        property string visual: "night"
        property string milkFolder: ""
        property string milkFavorites: "[]"
        property bool milkOnlyFavorites: false
        property bool milkDamped: false
        property bool milkHintSeen: false
    }
    /** The cover's visualizer: the miniplayer shows Milkdrop where the big window does. */
    property alias visual: kept.visual
    /** The folder the person chose, "" for none. */
    property alias chosenFolder: kept.milkFolder
    /** A JSON list of preset paths. */
    property alias favorites: kept.milkFavorites
    property alias onlyFavorites: kept.milkOnlyFavorites
    property alias damped: kept.milkDamped
    /** The person was told that presets may flash. */
    property alias hintSeen: kept.milkHintSeen

    /** Where distributions put projectM's collection. */
    readonly property string usualFolder: "/usr/share/projectM/presets"
    readonly property string folder: chosenFolder !== "" ? chosenFolder : usualFolder
    /** The preset stays. */
    property bool held: false

    // The files that need the app and Vulkan; tests put stand-ins here.
    property url stageFile: Qt.resolvedUrl("MilkdropStage.qml")
    property url countFile: Qt.resolvedUrl("PresetCount.qml")

    /** The pictures on screen (MilkdropDisplay), or null. */
    property var big: null
    property var mini: null
    readonly property var leader: big && big.seen ? big : mini && mini.seen ? mini : big || mini
    /** The leader that has taken the preset over, and chooses from there. */
    property var adopted: null
    /** The path of the preset shown; "" none yet. */
    property string preset: ""
    onFolderChanged: {
        preset = ""
        adopted = null
    }

    readonly property var favoritePaths: JSON.parse(favorites || "[]")
    readonly property bool favorite: preset !== "" && favoritePaths.indexOf(preset) >= 0

    function toggleFavorite() {
        if (preset === "") {
            return
        }
        var others = favoritePaths.filter(function (path) { return path !== preset })
        favorites = JSON.stringify(favorite ? others : others.concat([preset]))
    }

    /** Whether `path` lies in the folder. */
    function holds(path) {
        return path.indexOf(folder.replace(/\/+$/, "") + "/") === 0
    }

    /** `wish`: "next" or "previous", whichever window asked. */
    function ask(wish) {
        // one that is not drawn would keep the wish
        if (!leader || !leader.stage || !leader.seen) {
            return
        }
        adopted = leader
        leader.stage[wish]()
    }
}
