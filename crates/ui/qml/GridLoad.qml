import QtQuick

// One reader's loads of bar grids. The window has one load of the kind: a newer one, another
// reader's too, replaces it. The service says so only once the old load is done, so the newer
// one may have come before or may still be on its way.
//
//   mine ──────────────▶ replaced          mine ────────▶ replaced
//     other ──▶ ok          └─▶ again          other ─────────▶ ok ─▶ again
QtObject {
    id: grids

    /** The KlangApp object. */
    property var app: null
    // Its own load while it runs, else 0.
    property int request: 0
    // Replaced, and the other load still runs: asked now it would replace that one.
    property bool displaced: false
    // Another load ended while its own ran.
    property bool overtaken: false
    readonly property bool busy: request !== 0 || displaced

    /** Its own load is done: `outcome` as `loaded` says it, never "replaced". */
    signal done(string outcome)
    /** Its load was replaced and may be asked for anew. */
    signal again()

    function load(song) {
        overtaken = false
        request = app.loadGrid(song)
    }

    function drop() {
        request = 0
        displaced = false
    }

    function ended(outcome) {
        request = 0
        if (outcome !== "replaced") {
            done(outcome)
        } else if (overtaken) {
            again()
        } else {
            displaced = true
        }
    }

    property Connections heard: Connections {
        target: grids.app
        function onLoaded(id, kind, outcome) {
            if (kind !== "grid") {
                return
            }
            if (id === grids.request) {
                grids.ended(outcome)
                return
            }
            if (outcome === "replaced") {
                return
            }
            grids.overtaken = true
            if (grids.displaced) {
                grids.displaced = false
                grids.again()
            }
        }
    }
}
