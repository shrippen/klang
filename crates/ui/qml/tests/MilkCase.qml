import QtQuick
import QtTest

// What the tests of Milkdrop share: the fake app and the state the windows hold, with a
// stand-in for the picture. `parent` is the item the things are made in.
TestCase {
    id: base

    when: windowShown

    property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
    property Component stateMaker: Qt.createComponent(Qt.resolvedUrl("../MilkdropState.qml"))

    // a pointer left over a picture would show its bar in the next test
    function cleanup() {
        mouseMove(base.parent, base.parent.width - 1, base.parent.height - 1)
    }

    function state(props) {
        var milk = createTemporaryObject(stateMaker, base.parent, Object.assign({
            stageFile: Qt.resolvedUrl("FakeMilk.qml"), countFile: Qt.resolvedUrl("FakeCount.qml") }, props || {}))
        verify(milk, stateMaker.errorString())
        // Without the app's name nothing is kept between tests; start from the defaults.
        milk.hintSeen = true
        // set here, not only as it is made: what is kept would overwrite it
        milk.visual = props && props.visual || "night"
        milk.damped = false
        milk.onlyFavorites = false
        milk.favorites = "[]"
        // where FakeMilk's presets lie
        milk.chosenFolder = "/p"
        return milk
    }

    function find(item, name) {
        var found = findChild(item, name)
        verify(found, name)
        return found
    }
}
