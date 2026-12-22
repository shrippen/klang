.pragma library

// Where a title goes beside its point without touching what is taken. Draws nothing.
//
//       [Title]        spot [0, -1]: a row above; [0, -2]: one row further up
//  [Title] • [Title]   spot [-1, 0] and [1, 0]: beside
//       [Title]        spot [0, 1]: below

// What a title does that fits nowhere: sit in the last spot all the same, or stay away.
var Full = { Last: 0, Drop: 1 }

// `text` cut with "…" until it is at most `max` px wide in the context `g`.
function shorten(g, text, max) {
    while (text.length > 1 && g.measureText(text).width > max) {
        text = text.slice(0, -2) + "…"
    }

    return text
}

function touches(taken, x, y, w, h) {
    for (var i = 0; i < taken.length; i++) {
        var o = taken[i]
        if (x < o.x + o.w && o.x < x + w && y < o.y + o.h && o.y < y + h) {
            return true
        }
    }

    return false
}

// Puts a title of width `w` at the first of the rule's spots that is free and adds its box to
// `taken`: {x, y, w, h} with its middle (cx, cy) and the spot's index; null when dropped.
//   rule = { spots: [[side, row]], h: the title's height, gapX, gapY: to the point,
//            left, right, top, bottom: the room titles stay in, full: Full }
function place(point, w, rule, taken) {
    var h = rule.h
    for (var i = 0; i < rule.spots.length; i++) {
        var side = rule.spots[i][0]
        var row = rule.spots[i][1]
        var cx = point.x + side * (w / 2 + rule.gapX)
        var cy = point.y + (row === 0 ? 0 : Math.sign(row) * (h / 2 + rule.gapY + (Math.abs(row) - 1) * h))
        cx = Math.max(rule.left + w / 2, Math.min(rule.right - w / 2, cx))
        cy = Math.max(rule.top + h / 2, Math.min(rule.bottom - h / 2, cy))

        var last = i === rule.spots.length - 1
        if (touches(taken, cx - w / 2, cy - h / 2, w, h) && !(last && rule.full === Full.Last)) {
            continue
        }

        var box = { x: cx - w / 2, y: cy - h / 2, w: w, h: h, cx: cx, cy: cy, spot: i }
        taken.push(box)
        return box
    }

    return null
}
