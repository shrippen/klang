.pragma library

// What the globe mode works out without drawing: the names on the globe and the first view.

// Radii above the ground of the first view: a continent, names still to come.
var FIRST_HEIGHT = 1.2
// Latitude of the first view: the time zone says nothing about it, most listeners live north.
var FIRST_LAT = 45
// Minutes of time zone to a degree of longitude.
var MINUTES_PER_DEGREE = 4

// Where to look first: where one was last (`last.height` >= 0), else over the middle of the
// computer's time zone. `january`, `july`: its offsets as `Date.getTimezoneOffset` says them
// (minutes behind UTC); the larger one is standard time.
function start(last, january, july) {
    if (last.height > 0) {
        return last
    }
    return { lat: FIRST_LAT, lon: -Math.max(january, july) / MINUTES_PER_DEGREE, height: FIRST_HEIGHT }
}

// The places as the globe writes them: of an area only the country is known. `unknown` says so
// without an article before the name ("%1, exact place unknown").
function written(places, unknown) {
    return places.map(function (p) {
        return p.kind === "area" ? Object.assign({}, p, { name: unknown.replace("%1", p.name) }) : p
    })
}

// The southern town the time zone is named after ("Sao_Paulo"), or null: in the south the
// middle of the zone at a northern latitude is the wrong place.
function southern(places, zone) {
    var plain = function (s) { return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase() }
    var city = plain(zone.replace(/_/g, " "))
    return places.reduce(function (best, p) {
        var fits = p.kind === "town" && p.lat < 0 && plain(p.name) === city
        return fits && (!best || p.stations > best.stations) ? p : best
    }, null)
}

// A place to hear at random, not `not`: a town where there is one, else an area. "" none.
function random(places, not, dice) {
    var fit = places.filter(function (p) { return p.stations > 0 && p.id !== not })
    var towns = fit.filter(function (p) { return p.kind === "town" })
    var from = towns.length > 0 ? towns : fit
    return from.length > 0 ? from[Math.floor(dice() * from.length)].id : ""
}
