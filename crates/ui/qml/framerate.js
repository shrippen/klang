.pragma library

// The setting `frame-rate`: how many pictures a second 3D scenes and Milkdrop draw at most.

// In the order the settings offer them; "screen": as many as the screen shows.
var CHOICES = ["30", "60", "120", "screen"]
var DEFAULT = "60"

/** The word chosen in `settings` (`app.settings`, JSON). */
function choice(settings) {
    var said = JSON.parse(settings || "{}")["frame-rate"]
    return CHOICES.indexOf(said) >= 0 ? said : DEFAULT
}

/** As the items take it (`rate`): pictures a second, 0 as the screen. */
function limit(settings) {
    var word = choice(settings)
    return word === "screen" ? 0 : Number(word)
}
