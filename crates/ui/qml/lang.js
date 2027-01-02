.pragma library
// German or English by the system language; every text is given in both.
var de = Qt.locale().name.substring(0, 2) === "de"
function t(german, english) { return de ? german : english }

// "1 Tag", "3 Tage": `n` with the word that fits it, both words in the language shown.
function count(n, one, more) { return n + " " + (n === 1 ? one : more) }

function songs(n) { return count(n, t("Song", "song"), t("Songs", "songs")) }
