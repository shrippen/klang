import QtQuick
import org.shrippen.klang.stage

// Milkdrop's picture itself (crates/ui/src/milkdrop_item.cpp), told by MilkdropDisplay.
MilkdropItem {
    required property var view
    readonly property var app: view.app
    readonly property var milk: view.milk

    rate: view.rate
    folder: milk.folder
    stocked: milk.stocked
    follow: view.follow
    mute: view.mute
    song: view.songId
    position: view.position
    grid: app.grid
    samples: app.samples
    live: view.playing
    title: view.title
    held: milk.held
    damped: milk.damped
    favorites: milk.favorites
    onlyFavorites: milk.onlyFavorites
}
