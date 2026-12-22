import QtQuick
import "commands.js" as Commands

// Ctrl+Q on every page. Kirigami's own only closes the window, which lets the music play on:
// it is switched off. Not StandardKey.Quit: without a desktop's theme that is no key.
Shortcut {
    id: key

    /** The Kirigami.ApplicationWindow. */
    required property var window

    property Binding instead: Binding { target: key.window.quitAction; property: "enabled"; value: false }

    sequence: Commands.keys("quit", "en")
    context: Qt.ApplicationShortcut
}
