.pragma library

// The heart and the stars of a song, an album or an artist: what the app's `marks` say, else
// the item's own word from when it was loaded.

function starred(marks, item) {
    var mark = item ? marks[item.id] : undefined
    return !!(mark && mark.starred !== undefined ? mark.starred : item && item.starred)
}

function rating(marks, item) {
    var mark = item ? marks[item.id] : undefined
    return (mark && mark.rating !== undefined ? mark.rating : item && item.rating) || 0
}
