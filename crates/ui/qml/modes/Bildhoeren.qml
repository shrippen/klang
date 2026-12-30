import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import QtQuick.Dialogs
import org.kde.kirigami as Kirigami
import Kante
import ".."
import "../range.js" as Range
import "../songs.js" as Songs

// Bildhoeren: a picture becomes a route through the catalog. Its five main colours (the
// most frequent, clearly different ones) each find a song:
//
//   colour --hue, saturation, lightness--> valence (warm and light = glad)
//                                          energy  (saturated or dark = heavy)
//   (valence, energy) --app.nearest--> the nearest song not taken by an earlier colour
//
// Tap a swatch: its song fades in. "Palette in order" plays all five as a list. The picture
// is read in this page (a Canvas); it is never sent anywhere and nothing is stored. Without
// a photo a sample sunset is drawn. Needs the catalog's energy and valence (AudioMuse-AI).
//
// Screenshot hook (demo build only, window.arg): --act play  plays the sample's palette in order.
ModePage {
    id: page

    title: t("Bildhören", "Picture listening")
    thought: t(
        "Ein Foto hat eine Stimmung, noch bevor jemand etwas darüber sagt. Seine Hauptfarben sind eine Route: das warme Gold des Abends, das schwere Blau der Nacht. Jede Farbe sucht sich das Stück, das ihr am nächsten klingt, und das Bild wird zur Wanderung durch deine Sammlung.",
        "A photo has a mood before anyone says a word about it. Its main colours are a route: the warm gold of the evening, the heavy blue of the night. Each colour finds the song that sounds nearest to it, and the picture becomes a walk through your collection.")
    needs: t(
        "Energie und Stimmung der Stücke aus AudioMuse-AI; den Farb-zu-Stimmung-Schlüssel legt dieser Modus fest. Das Foto wird nur hier gelesen.",
        "The songs' energy and valence from AudioMuse-AI; this mode sets the colour-to-mood key. The photo is read here only.")

    // The picture is analysed at this size (16:9), by every `sampleStep`-th pixel.
    readonly property int picW: 640
    readonly property int picH: 360
    readonly property int sampleStep: 37
    readonly property int swatchCount: 5
    // Colours fall into buckets of 8 per channel; two main colours are at least this far apart (of 441).
    readonly property int bucketShift: 5
    readonly property real minApart: 70
    // The key: valence = warmWeight * warmth + (1 - warmWeight) * lightness;
    // energy = satWeight * saturation + darkWeight * darkness + energyBase.
    readonly property real warmWeight: 0.6
    readonly property real satWeight: 0.7
    readonly property real darkWeight: 0.35
    readonly property real energyBase: 0.1
    readonly property real warmHue: 30
    // A pixel less opaque than this is no colour of the picture.
    readonly property int minAlpha: 128
    readonly property real fadeSeconds: 2
    readonly property real listFadeSeconds: 3
    readonly property int catalogSize: 400
    readonly property var imageFilter: ["Images (*.png *.jpg *.jpeg *.webp *.bmp *.gif)"]

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: app && load.phase === "ok" ? JSON.parse(app.catalog) : []

    // The main colours of the picture shown ([{r, g, b}]) and what each found ({song, v, e}).
    property var colours: []
    property var swatches: []
    property url photo: ""
    // The photo's own size, known once the unseen Image has read it.
    property size photoSize: Qt.size(0, 0)
    property string note: ""
    property bool acted: false


    // Hue, saturation and lightness of a colour (r, g, b of 0..255).
    function hsl(r, g, b) {
        r /= 255
        g /= 255
        b /= 255
        var hi = Math.max(r, g, b)
        var lo = Math.min(r, g, b)
        var l = (hi + lo) / 2
        if (hi === lo) {
            return [0, 0, l]
        }
        var d = hi - lo
        var s = l > 0.5 ? d / (2 - hi - lo) : d / (hi + lo)
        var h = hi === r ? (g - b) / d + (g < b ? 6 : 0) : hi === g ? (b - r) / d + 2 : (r - g) / d + 4
        return [h * 60, s, l]
    }

    // The key from colour to mood point.
    function mood(c) {
        var p = hsl(c.r, c.g, c.b)
        // Grey has no hue: the warmth fades to neutral with the saturation.
        var warm = 0.5 + ((Math.cos((p[0] - warmHue) * Math.PI / 180) + 1) / 2 - 0.5) * p[1]
        return {
            v: Range.clamp(warmWeight * warm + (1 - warmWeight) * p[2]),
            e: Range.clamp(satWeight * p[1] + darkWeight * (1 - p[2]) + energyBase)
        }
    }

    // The most frequent colours, clearly apart: pixels are sorted into buckets, the fullest
    // buckets (by their mean colour) win unless too close to one already chosen.
    function mainColours(data) {
        var buckets = {}
        var step = 4 * sampleStep
        for (var i = 0; i + 3 < data.length; i += step) {
            if (data[i + 3] < minAlpha) {
                continue
            }
            var k = (data[i] >> bucketShift) + "," + (data[i + 1] >> bucketShift) + "," + (data[i + 2] >> bucketShift)
            var b = buckets[k] || (buckets[k] = { n: 0, r: 0, g: 0, b: 0 })
            b.n++
            b.r += data[i]
            b.g += data[i + 1]
            b.b += data[i + 2]
        }
        var list = Object.keys(buckets).map(function (k) {
            var b = buckets[k]
            return { n: b.n, r: b.r / b.n, g: b.g / b.n, b: b.b / b.n }
        }).sort(function (a, b) { return b.n - a.n })

        var out = []
        for (var j = 0; j < list.length && out.length < swatchCount; j++) {
            var q = list[j]
            var apart = out.every(function (o) { return Math.hypot(o.r - q.r, o.g - q.g, o.b - q.b) > minApart })
            if (apart) {
                out.push(q)
            }
        }
        return out
    }

    // Each colour takes the song nearest its mood that no earlier colour has taken.
    function match() {
        if (songs.length === 0) {
            swatches = []
            return
        }
        var taken = []
        var found = []
        colours.forEach(function (c) {
            var m = mood(c)
            var id = app.nearest(m.v, m.e, JSON.stringify(taken))
            var song = Songs.byId(songs, id)
            if (!song) {
                return
            }
            taken.push(id)
            found.push({ colour: Qt.rgba(c.r / 255, c.g / 255, c.b / 255, 1), song: song, v: m.v, e: m.e })
        })
        swatches = found
        if (act === "play" && !acted && found.length > 0) {
            acted = true
            playAll()
        }
    }

    function playSwatch(i) {
        if (i < swatches.length) {
            app.fadeTo(swatches[i].song.id, fadeSeconds)
        }
    }

    function playAll() {
        if (swatches.length === 0) {
            return
        }
        app.playList(JSON.stringify(swatches.map(function (s) { return s.song.id })), listFadeSeconds, "next")
    }

    function openPhoto(url) {
        if (photo.toString() !== "") {
            pic.unloadImage(photo)
        }
        photoSize = Qt.size(0, 0)
        photo = url
        note = ""
        pic.loadImage(url)
    }

    function sample() {
        if (photo.toString() !== "") {
            pic.unloadImage(photo)
        }
        photo = ""
        pic.requestPaint()
    }

    // The sample: a sunset over dark water, in the canvas' own coordinates.
    function drawSample(c) {
        c.clearRect(0, 0, picW, picH)
        var g = c.createLinearGradient(0, 0, 0, picH)
        g.addColorStop(0, "#2b2a6e")
        g.addColorStop(0.45, "#d9577a")
        g.addColorStop(0.62, "#f3a45a")
        g.addColorStop(0.63, "#143a4d")
        g.addColorStop(1, "#07161f")
        c.fillStyle = g
        c.fillRect(0, 0, picW, picH)

        c.fillStyle = "#ffe3a0"
        c.beginPath()
        c.arc(420, 200, 46, 0, 2 * Math.PI)
        c.fill()

        c.fillStyle = "#061018"
        c.beginPath()
        c.moveTo(0, 250)
        for (var x = 0; x <= picW; x += 40) {
            c.lineTo(x, 235 + ((x * 7) % 30))
        }
        c.lineTo(picW, picH)
        c.lineTo(0, picH)
        c.fill()
    }

    // The photo, scaled to cover the whole canvas (the edges that do not fit are cropped).
    function drawPhoto(c, url) {
        var k = Math.max(picW / photoSize.width, picH / photoSize.height)
        var w = photoSize.width * k
        var h = photoSize.height * k
        c.clearRect(0, 0, picW, picH)
        c.drawImage(url, (picW - w) / 2, (picH - h) / 2, w, h)
    }

    onColoursChanged: match()
    onSongsChanged: match()
    Component.onCompleted: {
        load.request = app.loadCatalog(catalogSize)
        stage.forceActiveFocus()
    }

    FileDialog {
        id: chooser
        title: page.t("Foto wählen", "Choose a photo")
        nameFilters: page.imageFilter
        onAccepted: page.openPhoto(selectedFile)
    }

    Item {
        id: stage
        anchors.fill: parent
        visible: page.songs.length > 0
        activeFocusOnTab: true
        Accessible.role: Accessible.Pane
        Accessible.name: page.t("Bild und Palette; Ziffern 1 bis 5 spielen eine Farbe, Eingabe die ganze Palette, O öffnet ein Foto",
                                "Picture and palette; digits 1 to 5 play a colour, Enter the whole palette, O opens a photo")

        Keys.onPressed: function (event) {
            var n = event.key - Qt.Key_1
            if (n >= 0 && n < page.swatchCount) {
                page.playSwatch(n)
            } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                page.playAll()
            } else if (event.key === Qt.Key_O) {
                chooser.open()
            } else {
                return
            }
            event.accepted = true
        }

        ColumnLayout {
            anchors { fill: parent; margins: page.margin; topMargin: page.headRoom }
            spacing: Kirigami.Units.largeSpacing

            // The picture, 16:9, the sample or the person's photo (cropped to fill).
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumHeight: Kirigami.Units.gridUnit * 6

                Canvas {
                    id: pic
                    anchors.centerIn: parent
                    width: page.picW
                    height: page.picH
                    // The canvas keeps its pixels; the item is scaled to fit the room.
                    scale: Math.min(parent.width / width, parent.height / height)
                    smooth: true
                    canvasSize: Qt.size(page.picW, page.picH)
                    Accessible.role: Accessible.Graphic
                    Accessible.name: page.photo.toString() !== "" ? page.t("Dein Foto", "Your photo")
                        : page.t("Beispielbild: Sonnenuntergang", "Sample picture: sunset")

                    onImageLoaded: requestPaint()
                    onPaint: {
                        var c = getContext("2d")
                        if (page.photo.toString() === "") {
                            page.drawSample(c)
                        } else if (isImageLoaded(page.photo) && page.photoSize.width > 0) {
                            page.drawPhoto(c, page.photo)
                        } else {
                            return
                        }
                        page.colours = page.mainColours(c.getImageData(0, 0, page.picW, page.picH).data)
                    }
                    Component.onCompleted: requestPaint()
                }
            }

            // Canvas has neither the size of an image nor a failure signal: this unseen Image
            // reports both.
            Image {
                visible: false
                source: page.photo
                cache: false
                onStatusChanged: {
                    if (status === Image.Ready) {
                        page.photoSize = sourceSize
                        pic.requestPaint()
                    } else if (status === Image.Error) {
                        page.note = page.t("Das Foto konnte nicht gelesen werden.", "The photo could not be read.")
                        page.sample()
                    }
                }
            }

            // The five colours with the song each found and the mood point behind it.
            RowLayout {
                Layout.fillWidth: true
                spacing: Kirigami.Units.smallSpacing

                Repeater {
                    model: page.swatches
                    delegate: Swatch {}
                }
            }

            Flow {
                Layout.fillWidth: true
                spacing: Kirigami.Units.smallSpacing

                KanteButton {
                    text: page.t("Eigenes Foto laden", "Load your photo")
                    onClicked: { chooser.open(); stage.forceActiveFocus() }
                }
                KanteButton {
                    text: page.t("Beispielbild", "Sample picture")
                    visible: page.photo.toString() !== ""
                    onClicked: { page.sample(); stage.forceActiveFocus() }
                }
                KanteButton {
                    text: page.t("Palette der Reihe nach", "Palette in order")
                    enabled: page.swatches.length > 0
                    onClicked: { page.playAll(); stage.forceActiveFocus() }
                }
            }

            // Colours were found but none got a song: say why.
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                visible: page.colours.length > 0 && page.swatches.length === 0
                text: !page.app.muse
                    ? page.t("AudioMuse-AI fehlt: ohne Analyse finden die Farben kein Lied.", "AudioMuse-AI is missing: without analysis the colours find no song.")
                    : page.t("Die Lieder sind nicht analysiert: keine Energie und Stimmung für die Farben.", "The songs are not analysed: no energy and valence to match the colours.")
                color: KanteStyle.negativeTextColor
                wrapMode: Text.WordWrap
            }

            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                visible: page.note !== ""
                text: page.note
                color: KanteStyle.negativeTextColor
                wrapMode: Text.WordWrap
            }

            // The key from colour to mood: what v and e on a swatch mean.
            KanteLegend {
                Layout.fillWidth: true
                model: [
                    { color: KanteStyle.stageLabelColor("yellow"), text: page.t("v Stimmung: warm und hell = froh, kalt und dunkel = schwer", "v valence: warm and light = glad, cold and dark = heavy") },
                    { color: KanteStyle.stageLabelColor("red"), text: page.t("e Energie: satt oder dunkel = stark, blass und hell = leise", "e energy: saturated or dark = strong, pale and light = quiet") },
                    { color: KanteStyle.mutedTextColor, text: page.t("Je Farbe das nächste Stück nach (v, e), jedes nur einmal", "Per colour the nearest song by (v, e), each only once") }
                ]
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: page.t("Das Foto wird nur hier gelesen: nichts wird gesendet oder gespeichert.", "The photo is read here only: nothing is sent or stored.")
                color: KanteStyle.mutedTextColor
                font: Kirigami.Theme.smallFont
                wrapMode: Text.WordWrap
            }
        }
    }

    LoadState {
        id: load
        app: page.app
        z: 1
        needsMuse: true
        blank: page.songs.length === 0
        loadingTitle: page.t("Lade die Sammlung", "Loading the library")
        emptyTitle: page.t("Keine Lieder für die Farben", "No songs for the colours")
        emptyText: page.t("Die Sammlung ist noch leer oder nicht analysiert.", "The library is empty or not analysed yet.")
        museText: page.t("AudioMuse-AI fehlt: ohne Energie und Stimmung der Stücke finden die Farben kein Lied.",
                         "AudioMuse-AI is missing: without the songs' energy and valence the colours find no song.")
    }

    // One colour: its patch, the song it found and the mood point; lit while that song plays.
    component Swatch: Item {
        id: swatch
        required property var modelData
        required property int index
        readonly property bool playing: page.song !== null && page.song.id === modelData.song.id

        Layout.fillWidth: true
        Layout.preferredWidth: 1
        implicitHeight: patch.height + label.implicitHeight + Kirigami.Units.smallSpacing * 2

        Rectangle {
            anchors.fill: parent
            color: KanteStyle.cardColor
            border.width: swatch.playing ? KanteStyle.borderWidth * 2 : KanteStyle.borderWidth
            border.color: swatch.playing ? KanteStyle.focusColor : KanteStyle.frameColor
        }
        Rectangle {
            id: patch
            x: KanteStyle.borderWidth
            y: KanteStyle.borderWidth
            width: parent.width - KanteStyle.borderWidth * 2
            height: Kirigami.Units.gridUnit * 3
            color: swatch.modelData.colour
        }
        Column {
            id: label
            x: Kirigami.Units.smallSpacing
            y: patch.height + Kirigami.Units.smallSpacing
            width: parent.width - Kirigami.Units.smallSpacing * 2
            QQC2.Label {
                textFormat: Text.PlainText
                width: parent.width
                text: swatch.index + 1 + " · " + swatch.modelData.song.title
                color: KanteStyle.textColor
                font: KanteStyle.headingFont(Kirigami.Theme.smallFont.pointSize)
                elide: Text.ElideRight
            }
            QQC2.Label {
                textFormat: Text.PlainText
                width: parent.width
                text: "v " + swatch.modelData.v.toFixed(2) + " · e " + swatch.modelData.e.toFixed(2)
                color: KanteStyle.mutedTextColor
                font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize)
                elide: Text.ElideRight
            }
        }

        MouseArea {
            id: touch
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: { page.playSwatch(swatch.index); stage.forceActiveFocus() }
            Accessible.role: Accessible.Button
            Accessible.name: swatch.modelData.song.title + ", " + swatch.modelData.song.artist
        }
        KanteHoverTip {
            target: touch
            text: swatch.modelData.song.title + " · " + swatch.modelData.song.artist
        }
    }
}
