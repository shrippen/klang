import QtQuick
import QtQuick.Layouts
import QtQuick.Dialogs
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang

// Milkdrop's card in the settings: the preset folder and what it holds, only the
// favourites, softened flashes.
KanteSettingGroup {
    id: card

    /** The KlangApp object. */
    property var app
    /** MilkdropState. */
    property var milk
    title: "Milkdrop"

    // As PresetFolder.status (preset_folder.h).
    enum Found { Looking, NoFolder, Empty, Presets }

    readonly property var counter: loader.item
    Component.onCompleted: {
        if (milk) {
            loader.setSource(milk.countFile)
        }
    }
    Loader { id: loader; visible: false }
    Binding {
        target: card.counter
        property: "folder"
        value: card.milk ? card.milk.folder : ""
        when: card.counter !== null
    }
    Connections {
        target: card.milk || null
        // the same path may hold other presets now
        function onStockedChanged() {
            if (!card.counter) {
                return
            }
            card.counter.folder = ""
            card.counter.folder = card.milk.folder
        }
    }

    // `KlangApp.presets`: {state, got, of, folder, why, run}.
    readonly property var fetch: JSON.parse(app && app.presets || "{}")
    readonly property bool fetching: fetch.state === "loading"
    /** The person is being told what would be fetched. */
    property bool asking: false

    readonly property var reasons: ({
        unreachable: Lang.t("GitHub ist nicht zu erreichen.", "GitHub cannot be reached."),
        refused: Lang.t("GitHub gibt die Presets nicht heraus.", "GitHub does not hand out the presets."),
        full: Lang.t("Zu wenig Platz auf dem Datenträger.", "Not enough space on the disk."),
        archive: Lang.t("Das Archiv ist beschädigt oder unerwartet.", "The archive is broken or not as expected."),
        write: Lang.t("Die Presets ließen sich nicht speichern.", "The presets could not be saved.")
    })

    function confirmFetch() {
        asking = false
        milk.awaits = true
        app.fetchPresets()
    }

    function found() {
        if (!counter) {
            return ""
        }
        switch (counter.status) {
        case MilkdropSettings.Found.NoFolder:
            return Lang.t("Diesen Ordner gibt es nicht.", "This folder does not exist.")
        case MilkdropSettings.Found.Empty:
            return Lang.t("Keine Presets (.milk) darin.", "No presets (.milk) in it.")
        case MilkdropSettings.Found.Presets:
            var count = counter.presets === 1 ? Lang.t("1 Preset", "1 preset") : Lang.t("%1 Presets", "%1 presets").arg(counter.presets)
            return counter.cut ? count + Lang.t(" (der Ordner ist zu groß, nicht alles durchsucht)",
                                                " (the folder is too large, not all of it was searched)") : count
        }
        return Lang.t("Wird durchsucht …", "Looking …")
    }

    KanteSettingRow {
        objectName: "milkFolderRow"
        Layout.fillWidth: true
        title: Lang.t("Preset-Ordner", "Preset folder")
        hint: card.milk ? card.milk.folder + "\n" + card.found() : ""

        RowLayout {
            KanteButton {
                objectName: "milkFolderChoose"
                text: Lang.t("Wählen …", "Choose …")
                onClicked: dialog.open()
            }
            KanteButton {
                objectName: "milkFolderUsual"
                visible: !!card.milk && card.milk.chosenFolder !== ""
                text: Lang.t("Vorgabe", "Default")
                onClicked: card.milk.chosenFolder = ""
            }
        }
    }
    KanteSettingRow {
        Layout.fillWidth: true
        title: Lang.t("Presets herunterladen", "Download presets")
        hint: card.fetching
            ? Lang.t("%1 von etwa %2 MB", "%1 of about %2 MB")
                .arg(Math.round((card.fetch.got || 0) / 1e6)).arg(Math.round((card.fetch.of || 0) / 1e6))
            : Lang.t("„Cream of the Crop“, rund 10 000 Presets von projectM.",
                     "“Cream of the Crop”, about 10,000 presets from projectM.")

        KanteButton {
            objectName: "milkFetch"
            visible: !card.fetching
            enabled: !card.asking
            text: Lang.t("Herunterladen …", "Download …")
            onClicked: card.asking = true
        }
        KanteButton {
            objectName: "milkFetchStop"
            visible: card.fetching
            text: Lang.t("Abbrechen", "Cancel")
            onClicked: card.app.stopPresets()
        }
    }
    KanteProgressBar {
        objectName: "milkFetchProgress"
        Layout.fillWidth: true
        visible: card.fetching
        value: card.fetch.of ? Math.min(1, card.fetch.got / card.fetch.of) : 0
        Accessible.name: Lang.t("Fortschritt des Downloads", "Download progress")
    }
    QQC2.Label {
        objectName: "milkFetchTrouble"
        Layout.fillWidth: true
        visible: card.fetch.state === "failed"
        wrapMode: Text.WordWrap
        textFormat: Text.PlainText
        color: KanteStyle.textColor
        text: card.reasons[card.fetch.why] || ""
    }
    QQC2.Label {
        objectName: "milkFetchThere"
        Layout.fillWidth: true
        visible: card.fetch.state === "done" && card.fetch.why === "there"
        wrapMode: Text.WordWrap
        textFormat: Text.PlainText
        color: KanteStyle.textColor
        // the folder told is the presets' in the collection
        readonly property string collection: String(card.fetch.folder || "").replace(/\/presets$/, "")
        text: Lang.t("Die Sammlung war schon da, es wurde nichts geladen. Zum Neuladen diesen Ordner löschen: %1",
                     "The collection was there already; nothing was downloaded. To load it anew, delete this folder: %1")
            .arg(collection)
    }
    // nothing goes out before the yes under this sentence
    ColumnLayout {
        Layout.fillWidth: true
        visible: card.asking
        spacing: KanteStyle.unit(8)

        QQC2.Label {
            objectName: "milkFetchWords"
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            color: KanteStyle.textColor
            text: Lang.t("Lädt von GitHub (projectM) etwa 36 MB, entpackt etwa 180 MB. Die Lizenz der Presets ist unklar: ihre Urheber haben keine angegeben, projectM hält sie für gemeinfrei. Ist die Sammlung schon da, wird sie nur ausgewählt. Endet klang währenddessen, bleibt neben den Presets ein Ordner „.download-…“, den du löschen kannst.",
                         "Downloads about 36 MB from GitHub (projectM), about 180 MB unpacked. The presets' licence is unclear: their authors named none, projectM takes them to be in the public domain. A collection that is already there is only chosen. If klang ends meanwhile, a folder “.download-…” stays beside the presets; you can delete it.")
        }
        RowLayout {
            spacing: KanteStyle.unit(8)
            KanteButton {
                objectName: "milkFetchYes"
                emphasis: KanteButton.Emphasis.Primary
                text: Lang.t("Herunterladen", "Download")
                onClicked: card.confirmFetch()
            }
            KanteButton {
                objectName: "milkFetchNo"
                text: Lang.t("Abbrechen", "Cancel")
                onClicked: card.asking = false
            }
        }
    }
    KanteSettingRow {
        id: favourites
        Layout.fillWidth: true
        objectName: "milkFavoritesRow"
        title: Lang.t("Nur Favoriten", "Favourites only")
        hint: {
            if (card.milk && card.milk.readable === null) {
                return Lang.t("klang kann die Favoritenliste nicht lesen; sie bleibt in window.conf unverändert.",
                              "klang cannot read the list of favourites; it stays in window.conf as it is.")
            }
            var count = card.milk ? card.milk.keptPrints.length : 0
            var kept = count === 0 ? Lang.t("Noch keine: der Stern in der Leiste über dem Bild merkt ein Preset.",
                                            "None yet: the star in the bar over the picture keeps a preset.")
                : count === 1 ? Lang.t("1 gemerkt", "1 kept") : Lang.t("%1 gemerkt", "%1 kept").arg(count)
            if (!card.milk || !card.milk.onlyFavorites) {
                return kept
            }
            return kept + "\n" + Lang.t("Liegt keiner im Ordner, laufen alle.",
                                       "With none in the folder, all of them play.")
        }
        KanteSwitch {
            objectName: "milkOnlyFavorites"
            Accessible.name: favourites.title
            checked: !!card.milk && card.milk.onlyFavorites
            onToggled: card.milk.onlyFavorites = checked
        }
    }
    KanteSettingRow {
        id: flashes
        Layout.fillWidth: true
        title: Lang.t("Blitze dämpfen", "Soften flashes")
        hint: Lang.t("Manche Presets blitzen. Gedämpft ändert sich die Helligkeit nur langsam.",
                     "Some presets flash. Softened, brightness changes only slowly.")
        KanteSwitch {
            objectName: "milkDamped"
            Accessible.name: flashes.title
            checked: !!card.milk && card.milk.damped
            onToggled: card.milk.damped = checked
        }
    }

    // A file URL as its path.
    function path(url) {
        return decodeURIComponent(String(url).replace(/^file:\/\//, ""))
    }
    FolderDialog {
        id: dialog
        title: Lang.t("Preset-Ordner", "Preset folder")
        onAccepted: card.milk.chosenFolder = card.path(selectedFolder)
    }
}
