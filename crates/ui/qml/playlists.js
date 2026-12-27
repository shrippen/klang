.pragma library

// Who may write a playlist, for what offers to put songs in or to edit it.

// The settings' Navidrome user, "" if none is named.
function userOf(app) {
    var navidrome = app ? JSON.parse(app.settings).navidrome : null
    return navidrome && navidrome.user ? navidrome.user : ""
}

// A smart list of one's own: read-only to songs, but its rules, name and end are the
// person's. Without a named owner a read-only list stays untouched.
function ownSmart(list, user) {
    return !!list.readonly && !!list.owner && (user === "" || list.owner === user)
}

// Without the owner or the user in the data, the server's `readonly` is all there is.
function writable(list, user) {
    return !list.readonly && (user === "" || !list.owner || list.owner === user)
}
