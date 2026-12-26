import QtQuick

// A display of the samples themselves. It asks the player for them only while it draws, and
// each asking has its end: unseen or at rest, nothing is sent.
LiveDisplay {
    id: display

    /** The samples are asked for. */
    property bool watching: false

    // The last report, parsed once.
    property string heardText: ""
    property int rate: 0

    /** The samples of a report not seen yet, else null. */
    function fresh() {
        var text = app ? app.samples : ""
        if (text === heardText) {
            return null
        }
        heardText = text
        var heard = JSON.parse(text || "{}")
        if (!heard.samples || !heard.samples.length) {
            return null
        }
        rate = heard.rate
        return heard.samples
    }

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

    onRunningChanged: watch(running)
    Component.onCompleted: watch(running)
    Component.onDestruction: watch(false)
}
