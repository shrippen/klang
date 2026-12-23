import QtQuick

// Every mode of modes.yaml is opened from the player's modes tab and left by its bar.
Item {
    id: root
    width: 100
    height: 100

    ShellCase {
        name: "SwitchFromTheTab"
        host: root

        function test_each_mode_opens_and_leads_back() {
            var modes = listed()
            verify(modes.length > 30, "modes.yaml reads " + modes.length)
            var t = start("jetzt")
            arrive(t, "jetzt")
            modes.forEach(function (mode) {
                openFromPlayer(t, mode.id)
                compare(bar(t).shown, true, mode.id + " shows no bar")
                backByBar(t)
            })
        }
    }
}
