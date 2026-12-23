.pragma library

// Albums as the windows of a house: floors, places, brightness and times. Draws nothing.
//
//   storey  [sign][ a ][ . ][ b ] |stair| [ c ][ . ][pipe]     . = an empty flat
//   one decade has one or more storeys; its sign hangs on the first

var ATTIC = -1

// A window's glass as a share of its place; a storey, the roof and the ground floor in places.
var GLASS = 0.76
var STOREY = 1.24
var ROOF = 0.9
var GROUND = 1.15
var STAIR = 0.5

// The place of a window, px: the largest at which the house stands whole, else COMFORT.
var CELLS = [108, 104, 100, 96, 92, 88, 84, 80, 76, 72]
var COMFORT = 84
var NARROW_CELL = 58
// Below this a house has no stairwell and tries for five windows side by side.
var STAIR_FROM = 560
var NARROW_COLUMNS = 5
var MIN_COLUMNS = 3
var LEAST_WIDE = 6
var MOST_WIDE = 12
// Empty places beside the fullest decade of a small house.
var SPARE = 3

// Heard within FRESH_DAYS a window burns full; after DIM_DAYS it is out.
var FRESH_DAYS = 2
var DIM_DAYS = 365
// What the bell into the dark calls long unheard.
var DARK_DAYS = 180

// ---- floors and places -------------------------------------------------------------

// The year the record was made, else the one of this release; 0: unknown.
function yearOf(album) {
    return album.originalYear || album.year || 0
}

// [{decade, albums}] from the roof down: the attic (no year), then newest first.
function floors(albums) {
    var by = new Map()
    albums.forEach(function (album) {
        var year = yearOf(album)
        var decade = year > 0 ? Math.floor(year / 10) * 10 : ATTIC
        if (!by.has(decade)) {
            by.set(decade, [])
        }
        by.get(decade).push(album)
    })
    var rank = function (decade) { return decade === ATTIC ? Infinity : decade }
    return Array.from(by.keys()).sort(function (a, b) { return rank(b) - rank(a) }).map(function (decade) {
        var list = by.get(decade).slice().sort(function (a, b) {
            return yearOf(a) - yearOf(b) || String(a.artist).localeCompare(String(b.artist))
                || String(a.name).localeCompare(String(b.name))
        })
        return { decade: decade, albums: list }
    })
}

// The same for the same three numbers, every run.
function hash(a, b, c) {
    var h = Math.imul(a | 0, 374761393) ^ Math.imul(b | 0, 668265263) ^ Math.imul(c | 0, 2246822519)
    h = Math.imul(h ^ (h >>> 13), 1274126177)
    return (h ^ (h >>> 16)) >>> 0
}

var FLATS = ["curtain", "plant", "cat", "dark", "blinds", "curtain", "lamp", "plant", "blinds", "tv"]

function flatKind(h) {
    return FLATS[h % FLATS.length]
}

// Albums on one storey: some flats stay empty even where the house is full.
function capacity(columns) {
    return columns - Math.floor(columns / 6)
}

// `count` of `columns` places, chosen by the storey: [0, 2, 3].
function taken(decade, row, count, columns) {
    var places = []
    for (var i = 0; i < columns; i++) {
        places.push(i)
    }
    places.sort(function (a, b) { return hash(decade, row, a) - hash(decade, row, b) })
    return places.slice(0, count).sort(function (a, b) { return a - b })
}

// The storeys from the roof down: [{decade, row, sign, places: [album | null]}].
function storeys(floorList, columns) {
    var out = []
    floorList.forEach(function (floor) {
        var rows = Math.ceil(floor.albums.length / capacity(columns))
        var next = 0
        for (var row = 0; row < rows; row++) {
            var count = Math.ceil((floor.albums.length - next) / (rows - row))
            var places = new Array(columns).fill(null)
            taken(floor.decade, row, count, columns).forEach(function (place) {
                places[place] = floor.albums[next++]
            })
            out.push({ decade: floor.decade, row: row, sign: row === 0, places: places })
        }
    })
    return out
}

function rowsOf(floorList, columns) {
    return floorList.reduce(function (sum, f) { return sum + Math.ceil(f.albums.length / capacity(columns)) }, 0)
}

function houseHeight(floorList, fit) {
    return rowsOf(floorList, fit.columns) * Math.round(fit.cell * STOREY)
        + Math.round(fit.cell * ROOF) + Math.round(fit.cell * GROUND)
}

function houseWidth(fit, gutter) {
    return gutter + fit.columns * fit.cell + fit.stair
}

// {columns, cell, stair} for a page `width` x `height`, `gutter` px of wall beside the windows.
function fit(floorList, width, height, gutter) {
    var wide = width >= STAIR_FROM
    var fullest = floorList.reduce(function (most, f) { return Math.max(most, f.albums.length) }, 0)
    var most = Math.max(LEAST_WIDE, Math.min(MOST_WIDE, fullest + SPARE))
    var at = function (cell) {
        var stair = wide ? Math.round(cell * STAIR) : 0
        var columns = Math.floor((width - gutter - stair) / cell)
        return { cell: cell, stair: stair, columns: Math.max(MIN_COLUMNS, Math.min(most, columns)) }
    }
    if (!wide) {
        var cell = Math.floor((width - gutter) / NARROW_COLUMNS)
        return at(Math.max(NARROW_CELL, Math.min(COMFORT, cell)))
    }
    var whole = CELLS.map(at).find(function (one) { return houseHeight(floorList, one) <= height })
    return whole || at(COMFORT)
}

// ---- light and time ----------------------------------------------------------------

// 0 (out) .. 1 (burning) by the days since it was last heard; never heard: 0.
function light(days) {
    if (days === null || days === undefined) {
        return 0
    }
    var fade = Math.log(Math.max(FRESH_DAYS, days) / FRESH_DAYS) / Math.log(DIM_DAYS / FRESH_DAYS)
    return Math.max(0, 1 - fade)
}

// {unit, n}: unit is "never", "today", "yesterday", "days", "weeks", "months" or "years".
function ago(days) {
    if (days === null || days === undefined) {
        return { unit: "never", n: 0 }
    }
    if (days < 2) {
        return { unit: days === 0 ? "today" : "yesterday", n: days }
    }
    if (days < 14) {
        return { unit: "days", n: days }
    }
    if (days < 60) {
        return { unit: "weeks", n: Math.floor(days / 7) }
    }
    if (days < 730) {
        return { unit: "months", n: Math.floor(days / 30.4) }
    }
    return { unit: "years", n: Math.floor(days / 365) }
}

// Seconds until silence: the rest of the song of `key` (of `length` s, `position` gone) and
// the songs after it; broken ones are passed over.
function left(entries, key, position, length) {
    var at = entries.findIndex(function (e) { return e.key === key })
    if (at < 0) {
        return 0
    }
    var now = Math.max(0, (length || entries[at].song.duration || 0) - position)
    return entries.slice(at + 1).reduce(function (sum, e) {
        return sum + (e.broken ? 0 : e.song.duration || 0)
    }, now)
}

// ---- walking -----------------------------------------------------------------------

// {row, col} of an album's window, else null.
function find(storeyList, id) {
    for (var row = 0; row < storeyList.length; row++) {
        var col = storeyList[row].places.findIndex(function (p) { return p !== null && p.id === id })
        if (col >= 0) {
            return { row: row, col: col }
        }
    }
    return null
}

function firstId(storey) {
    return storey.places.find(function (p) { return p !== null }).id
}

function lastId(storey) {
    return storey.places.slice().reverse().find(function (p) { return p !== null }).id
}

// The window nearest column `col`.
function nearestId(storey, col) {
    var best = null
    var gap = Infinity
    storey.places.forEach(function (p, i) {
        if (p !== null && Math.abs(i - col) < gap) {
            best = p.id
            gap = Math.abs(i - col)
        }
    })
    return best
}

// The window one step "left", "right", "up", "down", "home" or "end" of `id`'s; at the edge
// of the house it stays. Unknown `id`: the first window.
function walk(storeyList, id, dir) {
    var at = find(storeyList, id)
    if (at === null) {
        return storeyList.length > 0 ? firstId(storeyList[0]) : ""
    }
    var storey = storeyList[at.row]
    if (dir === "home" || dir === "end") {
        return dir === "home" ? firstId(storey) : lastId(storey)
    }
    if (dir === "up" || dir === "down") {
        var other = storeyList[at.row + (dir === "up" ? -1 : 1)]
        return other ? nearestId(other, at.col) : id
    }
    return beside(storeyList, at, dir === "left" ? -1 : 1) || id
}

// The next window from `at` by `step` (-1 or 1), over the storey's end too; null at the
// house's edge.
function beside(storeyList, at, step) {
    var places = storeyList[at.row].places
    for (var col = at.col + step; col >= 0 && col < places.length; col += step) {
        if (places[col] !== null) {
            return places[col].id
        }
    }
    var next = storeyList[at.row + step]
    if (!next) {
        return null
    }
    return step < 0 ? lastId(next) : firstId(next)
}

// ---- into the dark -----------------------------------------------------------------

// A long unheard album other than `skip`, `roll` 0..1 picking; if none is, one of the third
// heard longest ago. Null for an empty house.
function somewhereDark(albums, skip, roll) {
    var others = albums.filter(function (a) { return a.id !== skip })
    if (others.length === 0) {
        return null
    }
    var days = function (a) { return a.lastDays === null || a.lastDays === undefined ? Infinity : a.lastDays }
    var dark = others.filter(function (a) { return days(a) >= DARK_DAYS })
    if (dark.length === 0) {
        dark = others.slice().sort(function (a, b) { return days(b) - days(a) })
            .slice(0, Math.ceil(others.length / 3))
    }
    return dark[Math.min(dark.length - 1, Math.floor(roll * dark.length))]
}

// ---- the album rung, over a page's life ---------------------------------------------

// The page is made anew each time the mode is opened; what was rung stays here meanwhile.
var rung = null

function remember(value) {
    rung = value
}

function recall() {
    return rung
}
