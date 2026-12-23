.pragma library

// The volume (setting `output.volume`, 0..1) for every place that shows or steps it.

var DEFAULT = 0.8
// What a key press or a notch of the wheel changes.
var STEP = 0.05
// What unmute brings when hardly anything was heard before: better too soft than too loud.
var SOFT = 0.3

// Of the parsed settings, e.g. {output: {volume: 0.5}}.
function of(settings) {
    return settings.output ? settings.output.volume : DEFAULT
}

// What unmute goes back to: the last volume heard, unless it was next to nothing (the slider
// drawn down to silence).
function back(settings) {
    var heard = settings.output ? settings.output.heard : DEFAULT
    return heard >= STEP ? heard : SOFT
}

// In whole percents: the service's f32 would leave a rest above silence.
function stepped(volume, change) {
    return Math.max(0, Math.min(1, Math.round((volume + change) * 100) / 100))
}

// Louder or quieter by `change`, as the keys do.
function nudge(app, change) {
    app.setSetting("output.volume", JSON.stringify(stepped(of(JSON.parse(app.settings)), change)))
}
