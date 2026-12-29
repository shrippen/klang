import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."
import "../lang.js" as Lang
import "../begun.js" as Begun
import "../troubles.js" as Troubles
import "../time.js" as Time
import "../radio.js" as Radio
import "theke.js" as Theke

// Theke: the library is a person behind a bar counter. One talks instead of searching: she
// says a line made of real facts, one takes an answer (1 to 6) or types. She holds the queue:
// never a scene.
//
//   [ shelf, lamp            ][ what you said       ]   ThekeScene: ThekeRoom, ThekeRuna,
//   [ Runa                   ][ her line            ]   ThekeCounter
//   [ counter: deck, cup     ][ answers 1..6, field ]   ThekeTalk
//
// Narrow, the talk stands below the scene. The talk itself is in theke.js, her words in
// theke-lines.js.
//
// Screenshot hooks (demo build only, window.arg): --hour 23; --act picks|calmer|who|begun|more;
// --type word  types it into the field.
ModePage {
    id: page

    title: t("Theke", "Counter")
    thought: t(
        "Im Plattenladen suchst du nicht, du sagst, wie dir ist, und jemand greift hinter sich. Runa steht hinter dem Tresen, kennt jede deiner Platten und legt eine auf.",
        "In a record shop you don't search, you say how you feel, and someone reaches behind them. Runa stands behind the counter, knows every record you own and puts one on.")
    needs: t(
        "Alben, Lieder, Mitwirkende und Weiterhören aus Navidrome. Für „ruhiger“, „mehr Druck“ und freie Beschreibungen: AudioMuse-AI.",
        "Albums, songs, credits and what was left off, from Navidrome. For \"calmer\", \"more push\" and free descriptions: AudioMuse-AI.")

    readonly property int narrowBelow: KanteStyle.unit(700)
    readonly property real sceneShare: 0.55
    readonly property real narrowShare: 0.4
    // Songs compared with the one on: one request each at AudioMuse-AI.
    readonly property int catalogCount: 120
    // Their ids, drawn once a visit.
    property var sampleIds: []
    // How far from the present energy (0..1) the songs are looked for.
    readonly property real leap: 0.25
    // Songs put on at once for "calmer" or "more push"; alike ones follow.
    readonly property int runLength: 5
    readonly property int hitCount: 5
    readonly property int hourTickMs: 60000
    readonly property bool narrow: width < narrowBelow

    // ---- the talk -----------------------------------------------------------------------

    property string topic: Theke.Topic.Home
    property string line: ""
    // The last answer given, shown above her line.
    property string said: ""
    // Her line is a remark on what is going on: it may be replaced as that changes.
    property bool greeting: false
    // What the person asked for starts another song: her answer stays.
    property bool keeps: false
    property int visit: 0
    property var memory: ({})
    property int selected: 0

    // What the lists on offer hold.
    property var records: []
    property var laterAlbums: []
    property var albums: []
    property var hits: []
    // Calmer or harder: {way, energy, valence, ids, at, titles}.
    property var mood: null
    // Which part of a long list is shown.
    property int paging: 0
    // What is waited for: the person asked about, whether a record is picked blind, the queues
    // laid aside before her change.
    property var person: null
    property bool blind: false
    property var asideBefore: null
    // The album of the song on, once loaded: {id, name, lastDays}.
    property var about: null

    property real clock: Date.now()
    readonly property real forcedHour: window && window.arg ? Number(window.arg("--hour", "-1")) : -1
    readonly property int hour: forcedHour >= 0 ? forcedHour : new Date(clock).getHours()

    readonly property var queue: app ? JSON.parse(app.queue) : ({})
    readonly property var begun: app ? JSON.parse(app.begun) : []
    readonly property string songId: song ? song.id : ""
    readonly property bool sounding: song !== null && !paused
    // Someone types: she tilts her head.
    readonly property bool listening: talk.typing
    readonly property var facts: collect()
    readonly property var answers: Theke.answers(topic, facts)

    function collect() {
        var out = {
            lang: Lang.de ? "de" : "en", hour: hour, song: song !== null, paused: paused,
            ready: app ? app.ready : true, trouble: app ? Troubles.told(app.trouble, app.connection, Lang.de) : "",
            waits: !song && !onAir && queue.waits !== null && queue.waits !== undefined,
            begun: begun.map(function (b) {
                return { id: b.id, name: Begun.title(b), time: Time.clock(b.position) }
            }),
            undo: !!status.undo,
            sleeping: !!status.sleep && status.sleep.kind !== "off",
            records: records, later: laterAlbums, albums: albums, hits: hits, paging: paging,
            laterCount: app ? JSON.parse(app.laterIds).length : 0
        }
        if (!song) {
            return out
        }
        out.title = song.title
        out.artist = song.artist
        out.album = song.album
        out.year = song.year
        out.plays = song.plays
        out.starred = !!song.starred
        out.people = Theke.people(song)
        out.next = status.next ? status.next.song.title : ""
        out.noteable = !!song.albumId && JSON.parse(app.laterIds).indexOf(song.albumId) < 0
        if (about && about.id === song.albumId && about.lastDays !== null) {
            out.days = about.lastDays
        }
        return out
    }

    // Says one of the lines for `situation`; `more` adds facts to it.
    function phrase(situation, more) {
        visit++
        return Theke.speak(situation, Object.assign(collect(), more || {}), visit, memory)
    }
    function say(situation, more) {
        greeting = false
        line = phrase(situation, more)
    }

    // What she says unasked: the song on, or why there is none.
    function greet() {
        var now = collect()
        if (!now.ready) {
            line = phrase(now.trouble ? "offline" : "loading", { why: now.trouble })
        } else if (onAir) {
            var kind = Radio.kind(onAir)
            line = phrase(kind === "sounds" ? "radio" : "radio_" + kind, { station: onAir.name })
        } else if (!now.song) {
            line = phrase(now.waits ? "waits" : "quiet")
        } else {
            visit++
            line = Theke.remark(now, visit, memory)
        }
        greeting = true
    }

    function turn(to) {
        topic = to
        selected = 0
        paging = 0
    }

    function home() { turn(Theke.Topic.Home) }

    // ---- what an answer does -------------------------------------------------------------

    function take(index) {
        var one = answers[index]
        if (!one) {
            return
        }
        said = one.text
        forget()
        talk.clear()
        deeds[one.act](one.arg)
        stage.forceActiveFocus()
    }

    // What each act of theke.js does.
    readonly property var deeds: ({
        calmer: function () { page.feel(Theke.Way.Calmer) },
        harder: function () { page.feel(Theke.Way.Harder) },
        now: function () { page.playMood() },
        then: function () { page.queueMood() },
        other: function () { page.nextMood() },
        picks: function () { page.askPicks(false) },
        surprise: function () { page.askPicks(true) },
        pick: function (album) { page.askRecord(album) },
        begun: function () { page.showBegun() },
        takeUp: function (one) { page.takeUp(one.id) },
        who: function (person) { page.askPerson(person) },
        people: function () { page.askWhom() },
        further: function () { page.further() },
        after: function () { page.showAfter() },
        skip: function () { page.skip() },
        more: function () { page.turn(Theke.Topic.More); page.say("more") },
        later: function () { page.askLater() },
        note: function () { page.note() },
        sleep: function () { page.sleep("song", "sleeping") },
        wake: function () { page.sleep("off", "awake") },
        undo: function () { page.undo() },
        resume: function () { page.resume() },
        hit: function (hit) { page.takeHit(hit) },
        retry: function () { page.retry() },
        settings: function () { page.openSettings() },
        drop: function () { page.home(); page.say("dropped") },
        back: function () { page.home(); page.say("more") },
        fine: function () { page.home(); page.say("more") }
    })

    function further() {
        paging++
        selected = 0
    }

    function askWhom() {
        turn(Theke.Topic.People)
        say("whoAsk")
    }

    function sleep(kind, situation) {
        home()
        app.sleep(kind, 0)
        say(situation)
    }

    function undo() {
        home()
        keeps = true
        app.undo()
        say("undone")
    }

    function resume() {
        home()
        // A song that waited comes back as if new.
        keeps = !song
        app.resume()
        say("resumed")
    }

    function openSettings() {
        if (window && window.openSettings) {
            window.openSettings()
        }
    }

    // What was still loading for an earlier wish is not wanted any more.
    function forget() {
        var waiting = [feeling, sample, picks, record, artist, later]
        waiting.forEach(function (load) { load.request = 0 })
        typed.forget()
    }

    // Calmer or harder: a sample of songs, then the sample and the song on loaded as one set,
    // since energy and valence are ranks within what was loaded.
    function feel(way) {
        if (!song) {
            return
        }
        home()
        if (!app.muse) {
            say("noMuse")
            return
        }
        mood = { way: way, id: song.id }
        say("fetching")
        if (sampleIds.length > 0) {
            compareWithSample()
        } else {
            sample.request = app.loadCatalog(catalogCount)
        }
    }

    function sampled() {
        sampleIds = JSON.parse(app.catalog).map(function (s) { return s.id })
        compareWithSample()
    }

    function compareWithSample() {
        var ids = sampleIds.filter(function (id) { return id !== mood.id })
        feeling.request = app.loadSounds(JSON.stringify(ids.concat(mood.id)))
    }

    function felt() {
        var list = JSON.parse(app.catalog)
        var one = list.find(function (s) { return s.id === mood.id })
        // Not in the answer: AudioMuse-AI has not analysed it.
        if (!one) {
            say("deaf")
            return
        }
        var queued = (queue.entries || []).map(function (e) { return e.song.id }).concat(mood.id)
        var goal = Math.max(0, Math.min(1, one.energy + mood.way * leap))
        var near = JSON.parse(app.nearestMany(one.valence, goal, 0, list.length, JSON.stringify(queued)))
        var titles = {}
        list.forEach(function (s) { titles[s.id] = { title: s.title, artist: s.artist } })
        mood.ids = Theke.offers(near, list, one.energy, mood.way)
        mood.titles = titles
        mood.at = 0
        if (mood.ids.length === 0) {
            say(mood.way === Theke.Way.Calmer ? "offerNone" : "offerLoudNone")
            return
        }
        turn(Theke.Topic.Offer)
        offer()
    }

    function offer() {
        say(mood.way === Theke.Way.Calmer ? "offerCalm" : "offerHard", mood.titles[mood.ids[mood.at]])
    }

    function nextMood() {
        mood.at = (mood.at + 1) % mood.ids.length
        offer()
    }

    function playMood() {
        home()
        putOn(mood.ids.slice(mood.at, mood.at + runLength))
        say("now")
    }

    function queueMood() {
        home()
        app.queueAdd(JSON.stringify([mood.ids[mood.at]]), "next")
        say("then")
    }

    // The songs in place of the queue; what was on waits under "Carry on".
    function putOn(ids) {
        keeps = true
        asideBefore = begun.map(function (b) { return b.id })
        app.playFrom(JSON.stringify(ids), 0, "next", "never")
    }

    function askPicks(surprise) {
        blind = surprise
        home()
        say("fetching")
        picks.request = app.loadPicks()
    }

    function picked() {
        var found = JSON.parse(app.picks)
        if (found.length === 0) {
            nothingThere()
            return
        }
        if (blind) {
            askRecord(found[Math.floor(Math.random() * found.length)])
            return
        }
        records = found
        turn(Theke.Topic.Picks)
        var reasons = { often: "reasonOften", longAgo: "reasonLongAgo", barely: "reasonBarely" }
        var parts = [phrase(found.length > 1 ? "picks" : "picksOne")]
        found.forEach(function (a) { parts.push(phrase(reasons[a.reason], { album: a.name })) })
        greeting = false
        line = parts.join(" ")
    }

    function nothingThere() {
        turn(Theke.Topic.Empty)
        say("empty")
    }

    function askRecord(album) {
        home()
        say("fetching")
        record.album = album.id
        record.name = album.name
        record.request = app.loadAlbum(album.id)
    }

    function fetched(outcome) {
        var one = outcome === "ok" ? JSON.parse(app.shelf)[0] : null
        if (!one || one.id !== record.album || one.songs.length === 0) {
            say("gone", { album: record.name })
            return
        }
        putOn(one.songs.map(function (s) { return s.id }))
        say("putOn", { album: one.name })
        scene.reach()
    }

    function showBegun() {
        home()
        if (begun.length === 0) {
            say("begunNone")
            return
        }
        turn(Theke.Topic.Begun)
        say("begun")
    }

    function takeUp(id) {
        home()
        keeps = true
        app.takeUp(id)
        say("takenUp")
        scene.reach()
    }

    function askPerson(one) {
        home()
        person = one
        say("fetching")
        artist.request = app.loadArtist(one.id)
    }

    function met(outcome) {
        var found = outcome === "ok" ? JSON.parse(app.artist).albums : []
        var here = song ? song.albumId : ""
        albums = found.filter(function (a) { return a.id !== here })
        var situation = albums.length > 0 ? "who" : found.length > 0 ? "whoOne" : "whoNone"
        if (albums.length > 0) {
            turn(Theke.Topic.Albums)
        }
        say(situation, { person: person.name })
    }

    function showAfter() {
        turn(Theke.Topic.After)
        var next = status.next ? status.next.song : null
        say(next ? "after" : "afterNone", next ? { next: next.title, artist: next.artist } : {})
    }

    function skip() {
        home()
        keeps = true
        app.skip()
        say("skipped")
    }

    function askLater() {
        home()
        say("fetching")
        later.request = app.loadLater()
    }

    function note() {
        home()
        app.noteLater(song.albumId)
        say("noted", { album: song.album })
    }

    function retry() {
        home()
        // A reconnect stops what plays.
        song ? app.start() : app.reconnect()
        say("loading")
        greeting = true
    }

    // ---- what is typed --------------------------------------------------------------------

    function takeHit(hit) {
        if (hit.kind === "album") {
            askRecord(hit)
        } else if (hit.kind === "artist") {
            askPerson(hit)
        } else {
            home()
            putOn([hit.id])
            say("hitPut", { album: hit.name })
            scene.reach()
        }
    }

    function leaveField() {
        talk.clear()
        home()
        greet()
        stage.forceActiveFocus()
    }

    // ---- the keys -------------------------------------------------------------------------

    function choose(by) {
        var n = answers.length
        if (n > 0) {
            selected = (selected + by + n) % n
        }
    }

    // True when the key was hers.
    function pressed(event) {
        if (event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) {
            return false
        }
        var number = event.key - Qt.Key_1
        if (number >= 0 && number < answers.length) {
            take(number)
            return true
        }
        switch (event.key) {
        case Qt.Key_Up: choose(-1); return true
        case Qt.Key_Down: choose(1); return true
        case Qt.Key_Return:
        case Qt.Key_Enter: take(selected); return true
        case Qt.Key_Slash: talk.type(""); return true
        }
        var letter = event.text
        if (letter.length !== 1 || letter.toLowerCase() === letter.toUpperCase()) {
            return false
        }
        talk.type(letter)
        typed.type(letter)
        return true
    }

    // ---- what changes ---------------------------------------------------------------------

    onSongIdChanged: {
        about = null
        // What she said would follow is what is on now.
        if (topic === Theke.Topic.After) {
            home()
        }
        if (song && song.albumId) {
            sleeve.request = app.loadAlbum(song.albumId)
        }
        if (keeps) {
            keeps = false
        } else if (topic === Theke.Topic.Home) {
            greet()
        }
    }
    // Another station, none any more, or it goes silent: she says so.
    readonly property string station: onAir ? onAir.id + " " + Radio.kind(onAir) : ""
    onStationChanged: {
        if (greeting) {
            greet()
        }
    }
    onPausedChanged: {
        if (greeting) {
            greet()
        }
    }
    onAnswersChanged: {
        if (answers && selected >= answers.length) {
            selected = 0
        }
    }
    // A change of hers laid the old queue aside: she says where it is.
    onBegunChanged: {
        var before = asideBefore
        if (before && begun.some(function (b) { return before.indexOf(b.id) < 0 })) {
            asideBefore = null
            line = line + " " + phrase("aside")
        }
    }

    Connections {
        target: page.app
        function onReadyChanged() {
            if (page.greeting) {
                page.greet()
            }
        }
        function onTroubleChanged() {
            if (page.greeting && !page.app.ready) {
                page.greet()
            }
        }
    }

    Component.onCompleted: {
        greet()
        if (song && song.albumId) {
            sleeve.request = app.loadAlbum(song.albumId)
        }
        stage.forceActiveFocus()
        hooks.start()
    }

    // Screenshot hooks: after the first status has come.
    Timer {
        id: hooks
        interval: 1500
        onTriggered: {
            if (!page.window || !page.window.arg) {
                return
            }
            var act = page.window.arg("--act", "")
            var word = page.window.arg("--type", "")
            var at = page.answers.findIndex(function (a) { return a.act === act })
            if (at >= 0) {
                page.take(at)
            }
            if (word !== "") {
                talk.type(word)
                typed.type(word)
            }
        }
    }

    Timer {
        interval: page.hourTickMs
        running: page.visible
        repeat: true
        onTriggered: page.clock = Date.now()
    }

    // ---- what is loaded -------------------------------------------------------------------

    component Asked: LoadState {
        app: page.app
        display: false
    }
    // A failed load in her words, with the true reason.
    function failed(reason) {
        home()
        say("failed", { why: reason })
    }

    Asked {
        id: sleeve
        onFinished: function (kind, outcome) {
            var one = outcome === "ok" ? JSON.parse(page.app.shelf)[0] : null
            if (!one || !page.song || one.id !== page.song.albumId) {
                return
            }
            page.about = { id: one.id, lastDays: one.lastDays === undefined ? null : one.lastDays }
            var long = Theke.remarks(page.collect()).find(function (r) { return r.indexOf("long") === 0 })
            if (long && page.greeting && page.topic === Theke.Topic.Home) {
                page.say(long)
                page.greeting = true
            }
        }
    }
    Asked {
        id: feeling
        onFinished: function (kind, outcome, reason) {
            outcome === "failed" ? page.failed(reason) : page.felt()
        }
    }
    Asked {
        id: sample
        onFinished: function (kind, outcome, reason) {
            outcome === "failed" ? page.failed(reason) : page.sampled()
        }
    }
    Asked {
        id: picks
        onFinished: function (kind, outcome, reason) {
            outcome === "failed" ? page.failed(reason)
                : outcome === "empty" ? page.nothingThere() : page.picked()
        }
    }
    Asked {
        id: record
        property string album: ""
        property string name: ""
        onFinished: function (kind, outcome, reason) {
            outcome === "failed" ? page.failed(reason) : page.fetched(outcome)
        }
    }
    Asked {
        id: artist
        onFinished: function (kind, outcome, reason) {
            outcome === "failed" ? page.failed(reason) : page.met(outcome)
        }
    }
    Asked {
        id: later
        onFinished: function (kind, outcome, reason) {
            if (outcome === "failed") {
                page.failed(reason)
                return
            }
            page.laterAlbums = outcome === "ok" ? JSON.parse(page.app.later) : []
            if (page.laterAlbums.length > 0) {
                page.turn(Theke.Topic.Later)
            }
            page.say(page.laterAlbums.length > 0 ? "later" : "laterNone")
        }
    }
    ThekeSearch {
        id: typed
        host: page
    }

    // ---- the page -------------------------------------------------------------------------

    FocusScope {
        id: whole
        anchors.fill: parent

        Item {
            id: stage
            anchors.fill: parent
            focus: true
            activeFocusOnTab: true
            Accessible.name: page.t("Theke: Ziffern 1 bis 6 geben eine Antwort, ein Buchstabe oder Schrägstrich öffnet das Textfeld.",
                                    "Counter: digits 1 to 6 give an answer, a letter or slash opens the text field.")
            Keys.onPressed: function (event) {
                if (page.pressed(event)) {
                    event.accepted = true
                }
            }

            ThekeScene {
                id: scene
                objectName: "scene"
                host: page
                width: page.narrow ? parent.width : Math.round(parent.width * page.sceneShare)
                height: page.narrow ? Math.round(parent.height * page.narrowShare) : parent.height
            }
            ThekeTalk {
                id: talk
                objectName: "talk"
                host: page
                search: typed
                x: page.narrow ? 0 : scene.width
                y: page.narrow ? scene.height : 0
                width: parent.width - x
                height: parent.height - y
            }
        }
    }
}
