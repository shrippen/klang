import QtQuick
import org.kde.layershell as LayerShell

// The miniplayer on Wayland: a layer surface anchored to the corner, above the windows and
// beside the panel. Loaded by URL: without the module `MiniWindow.qml` serves.
MiniWindow {
    id: window

    LayerShell.Window.scope: "klang-mini"
    LayerShell.Window.layer: LayerShell.Window.LayerTop
    LayerShell.Window.anchors: (corner.top ? LayerShell.Window.AnchorTop : LayerShell.Window.AnchorBottom)
        | (corner.left ? LayerShell.Window.AnchorLeft : LayerShell.Window.AnchorRight)
    // The panel's room is respected, none is taken.
    LayerShell.Window.exclusionZone: 0
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityOnDemand
    LayerShell.Window.margins.top: window.gap
    LayerShell.Window.margins.bottom: window.gap
    LayerShell.Window.margins.left: window.gap
    LayerShell.Window.margins.right: window.gap

    /** The compositor shows it on the screen with the pointer, where the click was. */
    property bool onActiveScreen: false
    // Set by hand: a layer-shell-qt without the property still loads this file.
    function prepare() {
        if (!("wantsToBeOnActiveScreen" in LayerShell.Window)) {
            return
        }
        LayerShell.Window.wantsToBeOnActiveScreen = true
        onActiveScreen = true
    }
}
