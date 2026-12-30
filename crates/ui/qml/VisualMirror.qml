import QtQuick

// The big window's choice of visualizer (`value`), put into MilkdropState (`target`) so
// that the miniplayer shows the same.
Binding {
    property: "visual"
    // Gone with its window, it leaves the choice: going back to the old one would be kept.
    restoreMode: Binding.RestoreNone
}
