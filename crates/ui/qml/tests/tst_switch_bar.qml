import QtQuick

// From mode to mode over the bar's list: one round over the whole list.
Item {
    id: root
    width: 100
    height: 100

    ShellCase {
        name: "SwitchFromTheBar"
        host: root

        function test_the_list_leads_from_each_mode_to_the_next() {
            var modes = listed()
            var t = start(modes[modes.length - 1].id)
            arrive(t, modes[modes.length - 1].id)
            modes.forEach(function (mode) {
                openFromBar(t, mode.id)
                compare(bar(t).shown, true, mode.id + " shows no bar")
                verify(findChild(page(t), "barModes").text.length > 0)
            })
        }

        function test_the_open_mode_is_marked() {
            var t = start("puls")
            arrive(t, "puls")
            var popup = part(t, "barList")
            tryVerify(function () { return part(t, "barStrip").y === 0 })
            mouseClick(part(t, "barModes"))
            tryCompare(popup, "opened", true)
            var tab = findChild(popup.contentItem, "modes")
            compare(row(tab, "puls").selected, true)
            compare(row(tab, "wetter").selected, false)
            compare(tab.modes.filter(function (m) { return m.id === "jetzt" }).length, 0)
        }
    }
}
