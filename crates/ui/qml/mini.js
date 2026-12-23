.pragma library

// Where the miniplayer goes: the corner of the screen beside the click that asked for it.

/** The click as `--at` gives it ("x,y"); null if none or unknown (the panel says 0,0). */
function point(text) {
    var parts = text.split(",").map(Number)
    if (parts.length !== 2 || !parts.every(Number.isInteger) || (parts[0] === 0 && parts[1] === 0)) {
        return null
    }
    return { x: parts[0], y: parts[1] }
}

/**
 * {screen: index in `screens`, top, left}: the half of the screen clicked, each way. Without
 * a click, or one on no screen: the first screen's bottom right.
 */
function corner(at, screens) {
    for (var i = 0; at && i < screens.length; i++) {
        var x = at.x - screens[i].virtualX
        var y = at.y - screens[i].virtualY
        if (x >= 0 && x < screens[i].width && y >= 0 && y < screens[i].height) {
            return { screen: i, top: y < screens[i].height / 2, left: x < screens[i].width / 2 }
        }
    }
    return { screen: 0, top: false, left: false }
}
