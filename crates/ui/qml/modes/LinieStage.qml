import QtQuick
import Kante
import org.shrippen.klang.stage

// The 3D ride itself (crates/ui/src/train_ride.cpp), told by LinieRide.
TrainRide {
    required property var view
    readonly property var app: view.host.app

    rate: view.rate
    stops: view.stops
    line: view.line
    running: view.running
    motion: view.motion
    lean: view.lean
    cover: view.cover
    level: app.level
    low: app.low
    mid: app.mid
    high: app.high
    beats: app.beats
    spectrum: app.spectrum

    signFont: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize)
    signGround: KanteStyle.stageTextColor
    signInk: KanteStyle.stageColor
    signStripe: KanteStyle.stageLabelColor("red")

    // tools/modes-check.sh waits for this line.
    onReadyChanged: {
        if (ready) {
            console.info("linie: the ride is up")
        }
    }
}
