import QtQuick
import QtCore

// What the windows hold of Milkdrop: the choices kept, and which of the two chooses the
// preset. The other shows the same one.
//
//   big window's picture ──chooses──► preset ──followed by──► miniplayer's
//   (unseen or gone: the miniplayer's chooses and goes on with the same)
//   Full screen, while it is seen, chooses before both.
QtObject {
    id: milk

    /** `KlangApp.memoryFile`. */
    property url memoryFile
    // Kept where the window keeps its choices (Main.qml `ui`).
    property Settings store: Settings {
        id: kept
        location: milk.memoryFile
        category: "ui"
        property string visual: "night"
        property string milkFolder: ""
        property string milkFavorites: "[]"
        property bool milkOnlyFavorites: false
        property bool milkDamped: false
        property bool milkHintSeen: false
        property bool milkAwaits: false
    }
    /** The cover's visualizer: the miniplayer shows Milkdrop where the big window does. */
    property alias visual: kept.visual
    /** The folder the person chose, "" for none. */
    property alias chosenFolder: kept.milkFolder
    /** A JSON list of preset fingerprints: favorites are known by content, not by path. */
    property alias favorites: kept.milkFavorites
    property alias onlyFavorites: kept.milkOnlyFavorites
    property alias damped: kept.milkDamped
    /** The person was told that presets may flash. */
    property alias hintSeen: kept.milkHintSeen

    /** The person asked for the collection and has not got it yet. */
    property alias awaits: kept.milkAwaits
    /** `KlangApp.presets`, how fetching it stands. */
    property string fetched: ""
    /** Collections that have arrived: a folder may hold other presets at the same path. */
    property int stocked: 0
    onFetchedChanged: {
        var told = JSON.parse(fetched || "{}")
        if (told.state === "done" && told.why !== "there") {
            stocked++
        }
        if (!awaits || !told.state || told.state === "loading") {
            return
        }
        awaits = false
        if (told.state === "done") {
            chosenFolder = told.folder
        }
    }

    /** Where distributions put projectM's collection. */
    readonly property string usualFolder: "/usr/share/projectM/presets"
    readonly property string folder: chosenFolder !== "" ? chosenFolder : usualFolder
    /** The preset stays. */
    property bool held: false

    // The files that need the app and Vulkan; tests put stand-ins here.
    property url stageFile: Qt.resolvedUrl("MilkdropStage.qml")
    property url countFile: Qt.resolvedUrl("PresetCount.qml")

    /** A picture asks for the full screen, or to leave it (`Windows.qml`). */
    signal fullAsked()
    function askFull() {
        fullAsked()
    }

    /** The pictures on screen (MilkdropDisplay), or null. */
    property var full: null
    property var big: null
    property var mini: null
    readonly property var leader: full && full.seen ? full : big && big.seen ? big : mini && mini.seen ? mini
        : full || big || mini
    /** The leader that has taken the preset over, and chooses from there. */
    property var adopted: null
    /** The path of the preset shown; "" none yet. */
    property string preset: ""
    /** Of its content; "" none yet. */
    property string fingerprint: ""
    onFolderChanged: {
        preset = ""
        fingerprint = ""
        adopted = null
    }

    /** `favorites` read; null where it is no list, which is then left as it is. */
    readonly property var readable: {
        try {
            var list = JSON.parse(favorites || "[]")
            return Array.isArray(list) ? list : null
        } catch (e) {
            return null
        }
    }
    readonly property var favoriteList: readable || []
    /** Without what is no fingerprint, e.g. a path from before whose file is gone. */
    readonly property var keptPrints: favoriteList.filter(function (kept) { return /^[0-9a-f]{16}$/.test(kept) })
    readonly property bool favorite: fingerprint !== "" && favoriteList.indexOf(fingerprint) >= 0

    function toggleFavorite() {
        if (fingerprint === "" || readable === null) {
            return
        }
        var others = favoriteList.filter(function (kept) { return kept !== fingerprint })
        favorites = JSON.stringify(favorite ? others : others.concat([fingerprint]))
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
