import QtQuick
import QtQuick.Window
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "radio.js" as Radio
import "framerate.js" as Rate

// Milkdrop in a square: the picture, in words why there is none, the bar over it, and the
// first time a word on flashing presets.
//
//   ┌Milkdrop ▾──┐
//   │   picture  │
//   │◀ ▶ ⚲ ★ name│  under the pointer or with the focus
//   ╲____________┘
Item {
    id: square

    /** Who shows it: the big window and the miniplayer choose presets, a preview never. */
    enum Role { Big, Mini, Preview, Full }

    // As MilkdropItem.status (milkdrop_item.h).
    enum Status { Scanning, NoFolder, Empty, Loading, Shown, Failed, Starting }

    property var app
    /** Pictures a second the picture draws at most, 0: as the screen. */
    readonly property int rate: Rate.limit(app ? app.settings : "")
    /** MilkdropState. */
    property var milk
    property int role: MilkdropDisplay.Role.Big
    property bool live: false
    property string songId: ""
    property real position: 0
    /** `status.onAir` while an internet radio is on, else null. */
    property var air: null
    // A station moves the picture only while its sound is heard; `live` alone says it is on.
    readonly property bool playing: live && (!air || air.state === "playing")
    /** What the station names as running; a new one is as a new song. */
    readonly property string title: air ? air.title || "" : ""
    /** The song's `cover`, shown while the paused picture is black; null: none. */
    property var art: null
    /** False where it is scrolled out of its list. */
    property bool inSight: true

    // Window.visibility alone misses a window minimized under Wayland: the picture knows.
    readonly property bool seen: visible && inSight && (!stage || stage.exposed)
        && Window.visibility !== Window.Hidden && Window.visibility !== Window.Minimized
    readonly property var stage: loader.item
    readonly property bool previews: role === MilkdropDisplay.Role.Preview
    readonly property bool ready: !!stage && stage.ready
    /** The preset this one is given; "": it chooses. */
    readonly property string follow: !milk ? ""
        : milk.leader === square && milk.adopted === square ? "" : milk.preset
    readonly property string shownPreset: stage ? stage.preset : ""
    readonly property string shownPrint: stage ? stage.fingerprint : ""
    /** Another picture of this window chooses: this one tells the show nothing. */
    readonly property bool mute: !!milk && !!milk.leader && milk.leader !== square
        && milk.leader.Window.window === square.Window.window

    Accessible.role: Accessible.Graphic
    Accessible.name: "Milkdrop"
    Accessible.description: trouble !== "" ? trouble : stage ? stage.presetName : ""

    /** Why there is no picture; "" where there is one or it is only loading. */
    readonly property string trouble: {
        if (!stage) {
            return ""
        }
        switch (stage.status) {
        case MilkdropDisplay.Status.NoFolder:
            return Lang.t("Den Preset-Ordner gibt es nicht. Wähl einen in den Einstellungen unter Milkdrop.",
                          "The preset folder does not exist. Choose one in the settings under Milkdrop.")
        case MilkdropDisplay.Status.Empty:
            return Lang.t("Im Ordner liegen keine Presets (.milk). Wähl einen anderen in den Einstellungen.",
                          "The folder holds no presets (.milk). Choose another in the settings.")
        case MilkdropDisplay.Status.Failed:
            return Lang.t("Kein Preset lädt. Wähl einen anderen Ordner in den Einstellungen.",
                          "No preset loads. Choose another folder in the settings.")
        }
        if (!stage.failed) {
            return ""
        }
        return Lang.t("Milkdrop braucht Vulkan, und das geht hier nicht.", "Milkdrop needs Vulkan, which does not work here.")
            + " " + Lang.t("Wähl einen anderen Visualizer.", "Choose another visualizer.")
    }
    /** A double click on it asks for the full screen, or leaves it. */
    readonly property bool turns: role === MilkdropDisplay.Role.Full
        || role === MilkdropDisplay.Role.Big && ready && trouble === ""

    readonly property bool loading: !!stage && !ready && trouble === ""
    readonly property bool covered: !previews && ready && trouble === "" && stage.dark
        // a station may have no picture: then its sign
        && (art !== null || air !== null)

    // The one chooser takes the preset over, then tells what it shows.
    function settle() {
        if (!milk || milk.leader !== square) {
            return
        }
        var gone = !!stage && stage.missing === milk.preset
        if (milk.adopted !== square && (milk.preset === "" || milk.preset === shownPreset || gone)) {
            milk.adopted = square
        }
        // nothing to keep while the shown one has no name
        if (milk.adopted === square && shownPrint === "") {
            milk.fingerprint = ""
        }
        // a picture may still show what another folder held
        if (milk.adopted === square && milk.holds(shownPreset)) {
            milk.fingerprint = stage.fingerprint
            milk.preset = shownPreset
        }
    }
    onShownPresetChanged: settle()
    // the same path may hold another text after a new collection
    onShownPrintChanged: settle()
    Connections {
        target: square.stage
        function onMissingChanged() { square.settle() }
    }
    Connections {
        target: square.milk || null
        function onLeaderChanged() { square.settle() }
        function onPresetChanged() { Qt.callLater(square.settle) }
    }

    // The samples are asked for only while pictures are drawn.
    property bool watching: false
    readonly property bool drawing: !!stage && stage.drawing
    function watch(wanted) {
        if (!app || wanted === watching) {
            return
        }
        watching = wanted
        if (wanted) {
            app.watchSamples()
        } else {
            app.unwatchSamples()
        }
    }
    onDrawingChanged: watch(drawing)

    // The song's bars, for changes on the beat.
    function askBars() {
        if (stage && !previews && songId !== "") {
            app.loadGrid(songId)
        }
    }
    onSongIdChanged: askBars()
    onStageChanged: askBars()

    function enter() {
        if (milk && role === MilkdropDisplay.Role.Full) {
            milk.full = square
        }
        if (milk && role === MilkdropDisplay.Role.Big) {
            milk.big = square
        }
        if (milk && role === MilkdropDisplay.Role.Mini) {
            milk.mini = square
        }
    }
    Component.onCompleted: {
        enter()
        build()
        settle()
    }
    Component.onDestruction: {
        watch(false)
        if (!milk) {
            return
        }
        if (milk.full === square) {
            milk.full = null
        }
        if (milk.big === square) {
            milk.big = null
        }
        if (milk.mini === square) {
            milk.mini = null
        }
    }

    // Nothing is made before the word on flashing was read.
    readonly property bool wanted: !!milk && milk.hintSeen
    onWantedChanged: build()
    function build() {
        if (wanted && loader.source.toString() === "") {
            loader.setSource(milk.stageFile, { view: square })
        }
    }

    Item {
        id: picture
        objectName: "milkPicture"
        anchors.fill: parent
        // an old picture under the words on why would make them hard to read; still drawn,
        // or it would never hear of a better folder
        opacity: square.trouble === "" ? 1 : 0
        readonly property real cut: square.role === MilkdropDisplay.Role.Full ? 0
            : Math.min(KanteStyle.chamfer * 2, width * 0.1)
        layer.enabled: square.ready && cut > 0
        layer.effect: ShaderEffect {
            property size size: Qt.size(picture.width, picture.height)
            property real cut: picture.cut
            fragmentShader: "qrc:/klang/shaders/vis-cut.frag.qsb"
        }
        Loader {
            id: loader
            objectName: "milkStage"
            anchors.fill: parent
            active: square.wanted
        }
        // Paused on a black picture: the cover until the music runs.
        Loader {
            objectName: "milkCover"
            anchors.fill: parent
            active: square.covered
            sourceComponent: Cover {
                app: square.app
                art: square.art
                note: square.air ? Radio.ICON : "media-album-cover"
                pixels: 600
            }
        }
        // under the bar, whose buttons keep their clicks
        MouseArea {
            anchors.fill: parent
            enabled: square.turns
            onDoubleClicked: square.milk.askFull()
        }
    }

    KantePolygon {
        anchors.fill: parent
        z: -1
        fillColor: KanteStyle.sunkenColor
        cutTopRight: KanteStyle.chamfer * 2
        cutBottomLeft: KanteStyle.chamfer * 2
    }

    QQC2.Label {
        textFormat: Text.PlainText
        objectName: "milkWord"
        anchors.centerIn: parent
        visible: square.previews && !square.wanted
        text: "Milkdrop"
        color: KanteStyle.mutedTextColor
    }

    // Over black no theme's text is sure to be read.
    Rectangle {
        objectName: "milkTroubleGround"
        anchors.fill: words
        anchors.margins: -KanteStyle.unit(12)
        visible: words.visible && square.role === MilkdropDisplay.Role.Full
        color: KantePalette.dark.ground
    }
    ColumnLayout {
        id: words
        anchors.centerIn: parent
        width: parent.width - KanteStyle.unit(24)
        visible: !square.previews && (square.loading || square.trouble !== "")
        spacing: KanteStyle.unit(8)

        KanteBusyIndicator {
            Layout.alignment: Qt.AlignHCenter
            visible: square.loading
            running: visible && square.seen
        }
        QQC2.Label {
            objectName: "milkTrouble"
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            color: square.role === MilkdropDisplay.Role.Full ? KantePalette.dark.strongText : KanteStyle.textColor
            font.pointSize: square.role === MilkdropDisplay.Role.Mini
                ? KanteStyle.smallFont.pointSize : KanteStyle.defaultFont.pointSize
            text: square.trouble !== "" ? square.trouble : Lang.t("Milkdrop lädt …", "Loading Milkdrop …")
        }
    }

    // Over the picture, which may be any colour.
    Rectangle {
        anchors.fill: unkept
        visible: unkept.visible
        color: KantePalette.dark.ground
    }
    QQC2.Label {
        id: unkept
        objectName: "milkNoFavorite"
        // above the bar: the top is the visualizer's name's (CoverDisplay)
        anchors.bottom: milkBar.top
        anchors.horizontalCenter: parent.horizontalCenter
        // full screen has its transport there (MilkdropFull)
        anchors.bottomMargin: KanteStyle.unit(square.role === MilkdropDisplay.Role.Full ? 56 : 4)
        width: parent.width - KanteStyle.unit(24)
        // the miniplayer's cover is too small for it; the settings say it
        visible: !square.previews && square.role !== MilkdropDisplay.Role.Mini && square.ready && square.trouble === "" && square.stage.noFavorite
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.WordWrap
        textFormat: Text.PlainText
        color: KantePalette.dark.strongText
        font: KanteStyle.smallFont
        text: Lang.t("Nur Favoriten: hier liegt keiner, darum laufen alle.",
                     "Favourites only: there is none here, so all of them play.")
    }

    HoverHandler { id: pointer }

    MilkdropBar {
        id: milkBar
        objectName: "milkBar"
        // the whole width; in the miniplayer only as wide as its buttons, in the middle
        anchors.left: compact ? undefined : parent.left
        anchors.right: compact ? undefined : parent.right
        anchors.horizontalCenter: compact ? parent.horizontalCenter : undefined
        anchors.bottom: parent.bottom
        anchors.margins: KanteStyle.unit(square.role === MilkdropDisplay.Role.Mini ? 2 : 8)
        // clear of the cut corner
        anchors.leftMargin: Math.max(anchors.margins, picture.cut - anchors.margins)
        visible: !square.previews && square.role !== MilkdropDisplay.Role.Full && square.ready
            && square.trouble === ""
        pointed: pointer.hovered
        compact: square.role === MilkdropDisplay.Role.Mini
        milk: square.milk
        name: square.stage ? square.stage.presetName : ""
    }

    Loader {
        anchors.centerIn: parent
        // never narrower than its words; beside a station in a low window the square is
        width: Math.max(parent.width - KanteStyle.unit(16), KanteStyle.unit(220))
        scale: Math.min(1, parent.width / width, parent.height / Math.max(1, height))
        active: !!square.milk && !square.milk.hintSeen && square.role === MilkdropDisplay.Role.Big
        sourceComponent: KanteHintCard {
            objectName: "milkHint"
            tier: KanteHintCard.Tier.Yellow
            tierText: Lang.t("Vorsicht", "Caution")
            titleText: Lang.t("Manche Presets blitzen", "Some presets flash")

            RowLayout {
                spacing: KanteStyle.unit(8)
                KanteSwitch {
                    id: damp
                    objectName: "milkHintDamp"
                    Accessible.name: dampWord.text
                    checked: square.milk.damped
                    onToggled: square.milk.damped = checked
                }
                QQC2.Label {
                    id: dampWord
                    textFormat: Text.PlainText
                    text: Lang.t("Blitze dämpfen", "Soften flashes")
                }
            }
            KanteButton {
                objectName: "milkHintOk"
                emphasis: KanteButton.Emphasis.Primary
                text: Lang.t("Zeigen", "Show")
                onClicked: square.milk.hintSeen = true
            }
        }
    }
}
