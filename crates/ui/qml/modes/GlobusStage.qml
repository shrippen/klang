import QtQuick
import Kante
import org.shrippen.klang.stage

// The globe itself (crates/ui/src/globe_item.cpp), told by Globus.
GlobeView {
    required property var view

    places: view.stagePlaces
    chosen: view.chosen
    playing: view.sounding
    level: view.sounding ? view.app.level : 0
    motion: view.motion
    nameFont: Qt.font({ family: KanteStyle.defaultFont.family, weight: Font.Medium })

    Component.onCompleted: view.begin(this)

    // tools/modes-check.sh and the window's test wait for this line.
    onReadyChanged: {
        if (ready) {
            console.info("globus: the globe is up")
        }
    }
}
