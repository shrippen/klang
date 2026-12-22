import QtQuick
import QtTest
import org.kde.kirigami as Kirigami
import ".."

// Ctrl+Q asks to quit instead of Kirigami's closing of the window.
Item {
    width: 460
    height: 800

    Component {
        id: windowComponent
        Kirigami.ApplicationWindow {
            id: window
            width: 460
            height: 800
            visible: true
            property int asked: 0
            QuitKey { window: window; onActivated: window.asked++ }
        }
    }

    TestCase {
        name: "QuitKey"
        when: windowShown

        function test_ctrl_q_asks_and_leaves_the_window() {
            var window = createTemporaryObject(windowComponent, parent)
            window.requestActivate()
            tryCompare(window, "active", true)
            keyClick(Qt.Key_Q, Qt.ControlModifier)
            tryCompare(window, "asked", 1)
            verify(window.visible, "Kirigami closed it")
            // Under a desktop's theme both would hold Ctrl+Q.
            verify(!window.quitAction.enabled)
        }
    }
}
