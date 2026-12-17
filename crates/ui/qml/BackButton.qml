import QtQuick
import Kante
import "lang.js" as Lang

// Back to the page before, within a tab.
KanteToolButton {
    objectName: "goBack"
    icon.name: "go-previous"
    text: Lang.t("Zurück", "Back")
}
