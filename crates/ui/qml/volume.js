.pragma library

// The volume (setting `output.volume`, 0..1) for every place that shows or steps it.

var DEFAULT = 0.8
// What a key press or a notch of the wheel changes.
var STEP = 0.05

// Of the parsed settings, e.g. {output: {volume: 0.5}}.
function of(settings) {
    return settings.output ? settings.output.volume : DEFAULT
}

function stepped(volume, change) {
    return Math.max(0, Math.min(1, volume + change))
}
