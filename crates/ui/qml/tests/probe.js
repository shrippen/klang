.pragma library

// What a test sees of a mode's page: the empty states and labels it shows right now.

function walk(item, found) {
    var kids = []
    for (var i = 0; i < item.data.length; i++) {
        if (item.data[i] && item.data[i].children !== undefined) {
            kids.push(item.data[i])
        }
    }
    if (item.contentItem && kids.indexOf(item.contentItem) < 0) {
        kids.push(item.contentItem)
    }
    kids.forEach(function (kid) {
        if (kid.visible && typeof kid.title === "string" && typeof kid.text === "string") {
            found.push({ title: kid.title, text: kid.text })
        }
        if (kid.visible && typeof kid.text === "string" && typeof kid.title !== "string") {
            found.push({ title: "", text: kid.text })
        }
        walk(kid, found)
    })
    return found
}

// The visible empty states (title and text) and labels (text only) of a page.
function states(page) {
    return walk(page, [])
}

// The visible item of that objectName, or null.
function named(item, name) {
    var kids = []
    for (var i = 0; i < item.data.length; i++) {
        if (item.data[i] && item.data[i].children !== undefined) {
            kids.push(item.data[i])
        }
    }
    if (item.contentItem && kids.indexOf(item.contentItem) < 0) {
        kids.push(item.contentItem)
    }
    for (var k = 0; k < kids.length; k++) {
        if (kids[k].visible && kids[k].objectName === name) {
            return kids[k]
        }
        var found = named(kids[k], name)
        if (found !== null) {
            return found
        }
    }
    return null
}
