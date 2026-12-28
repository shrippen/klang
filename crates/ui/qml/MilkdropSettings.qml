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
        id: favourites
        Layout.fillWidth: true
        title: Lang.t("Nur Favoriten", "Favourites only")
        hint: {
            var count = card.milk ? card.milk.favoritePaths.length : 0
            return count === 0 ? Lang.t("Noch keine: der Stern in der Leiste über dem Bild merkt ein Preset.",
                                        "None yet: the star in the bar over the picture keeps a preset.")
                : count === 1 ? Lang.t("1 gemerkt", "1 kept") : Lang.t("%1 gemerkt", "%1 kept").arg(count)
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
