import QtQuick
import ".."
import "theke.js" as Theke

// What is typed: names are looked up at every letter; Enter takes the hit chosen, else it asks
// for the sound of the words.
Item {
    id: search

    /** The Theke page: the talk the hits go into. */
    required property var host
    // Enter came before the hits did.
    property bool entered: false
    readonly property bool failed: find.phase === "failed" || describing.phase === "failed"

    // Drops what is still loading.
    function forget() {
        entered = false
        find.request = 0
        describing.request = 0
    }

    function type(text) {
        host.forget()
        if (text.trim() === "") {
            host.home()
            host.greet()
            return
        }
        if (host.topic !== Theke.Topic.Hits) {
            host.hits = []
            host.turn(Theke.Topic.Hits)
        }
        find.text = text
        find.request = host.app.find(text, host.hitCount)
    }

    // An answer chosen (yellow) goes first; none is while Enter searches on.
    function submit() {
        if (host.topic === Theke.Topic.Hits && find.running) {
            entered = true
        } else if (host.selected >= 0) {
            host.take(host.selected)
        } else if (failed) {
            type(find.text)
        } else if (!describing.running) {
            host.say("listening", { word: find.text })
            describing.request = host.app.describe(find.text, host.hitCount)
        }
    }

    function found() {
        var all = JSON.parse(host.app.found)
        var kinds = [["song", all.songs], ["album", all.albums], ["artist", all.artists]]
        var out = []
        // Turn by turn, so that each kind is among the few shown.
        for (var i = 0; i < host.hitCount && out.length < host.hitCount; i++) {
            kinds.forEach(function (kind) {
                var one = (kind[1] || [])[i]
                if (one && out.length < host.hitCount) {
                    out.push({ kind: kind[0], id: one.id, name: one.title || one.name, artist: one.artist || "" })
                }
            })
        }
        show(out, "hits", host.app.muse ? "noHitMuse" : "noHit")
        if (out.length === 0 && host.app.muse) {
            host.selected = -1
        }
        if (entered && out.length > 0) {
            host.take(0)
        }
    }

    function described() {
        var songs = JSON.parse(host.app.described).slice(0, host.hitCount)
        show(songs.map(function (s) { return { kind: "song", id: s.id, name: s.title, artist: s.artist } }),
             "heard", "heardNone")
    }

    function show(list, some, none) {
        host.hits = list
        host.selected = 0
        host.say(list.length > 0 ? some : none, { word: find.text })
    }

    // The words stay in the field and the topic with them: Enter asks again.
    function wrong(reason) {
        host.hits = []
        host.selected = -1
        host.say("failed", { why: reason })
    }

    LoadState {
        id: find
        property string text: ""
        app: search.host.app
        display: false
        onFinished: function (kind, outcome, reason) {
            if (search.host.topic === Theke.Topic.Hits) {
                outcome === "failed" ? search.wrong(reason) : search.found()
            }
        }
    }
    LoadState {
        id: describing
        app: search.host.app
        display: false
        onFinished: function (kind, outcome, reason) {
            if (search.host.topic === Theke.Topic.Hits) {
                outcome === "failed" ? search.wrong(reason) : search.described()
            }
        }
    }
}
