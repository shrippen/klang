.pragma library
// German or English by the system language; every text is given in both.
var de = Qt.locale().name.substring(0, 2) === "de"
function t(german, english) { return de ? german : english }
