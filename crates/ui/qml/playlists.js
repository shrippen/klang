.pragma library

// Who may write a playlist, for what offers to put songs in or to edit it.

// The settings' Navidrome user, "" if none is named.
function userOf(app) {
    var navidrome = app ? JSON.parse(app.settings).navidrome : null
    return navidrome && navidrome.user ? navidrome.user : ""
}

// Without the owner or the user in the data, the server's `readonly` is all there is.
function writable(list, user) {
    return !list.readonly && (user === "" || !list.owner || list.owner === user)
}
