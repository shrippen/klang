import QtQuick
import org.kde.kirigami as Kirigami

// Scrolls `view` to `item` after the page has slid in: before, nothing lies where it stays.
Timer {
    property Flickable view
    property Item item

    interval: Kirigami.Units.longDuration
    onTriggered: {
        var top = item.mapToItem(view.contentItem, 0, 0).y
        view.contentY = Math.max(view.originY, Math.min(top, view.originY + view.contentHeight - view.height))
    }
}
