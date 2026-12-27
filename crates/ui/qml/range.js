.pragma library

// Keeping a value within its bounds.

// `value` within `low`..`high`; without bounds within 0..1.
function clamp(value, low, high) {
    if (low === undefined) {
        low = 0
        high = 1
    }
    return Math.max(low, Math.min(high, value))
}
