import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang

// Searching OPRA's headphone profiles: the yes first, then a field, the headphones found
// and their profiles, one of them with its preview. Sets no sound itself: `apply` asks.
ColumnLayout {
    id: search

    /** The KlangApp object. */
    property var app
    /** The setting `opra`: the yes to loading the list. */
    property bool agreed: false
    /** The profile previewed, as "hit/profile" indices; "" for none. */
    property string chosen: ""

    /** A profile was chosen: what is applied of it is for the device there now. */
    signal chose()
    signal apply(var hit, var profile)

    // How long after the last key the list is asked.
    readonly property int typedMs: 250
    /** The headphones shown, and the text of the request on its way. */
    property var hits: []
    property string asked: ""

    function t(de, en) { return Lang.t(de, en) }

    function run() {
        if (agreed && app) {
            asked = field.text
            load.request = app.findHeadphones(field.text)
        }
    }

    spacing: KanteStyle.unit(12)
    onHitsChanged: chosen = ""
    onAgreedChanged: run()
    Component.onCompleted: {
        run()
        field.forceActiveFocus()
    }

    Timer {
        id: typing
        interval: search.typedMs
        // After a failure only a new action asks again, not every pause in the typing.
        onTriggered: {
            if (load.phase !== "failed" || load.replaced) {
                search.run()
            }
        }
    }

    QQC2.Label {
        textFormat: Text.PlainText
        objectName: "eqOpraText"
        Layout.fillWidth: true
        visible: !search.agreed
        wrapMode: Text.WordWrap
        text: search.t("klang lädt die Profilliste von OPRA, einer offenen Sammlung, von opra.roonlabs.net (Roon Labs, über Cloudflare): rund 1,2 MB, höchstens monatlich erneuert und nur, wenn du hier suchst. Der Server sieht deine IP-Adresse. Wonach du suchst, bleibt auf diesem Rechner.",
                       "klang loads the list of profiles of OPRA, an open collection, from opra.roonlabs.net (Roon Labs, through Cloudflare): about 1.2 MB, renewed at most monthly and only when you search here. The server sees your IP address. What you search for stays on this computer.")
    }
    KanteButton {
        objectName: "eqOpraAgree"
        visible: !search.agreed
        text: search.t("Einverstanden", "I agree")
        onClicked: search.app.setSetting("opra", JSON.stringify(true))
    }

    KanteTextField {
        id: field
        objectName: "headphoneQuery"
        Layout.fillWidth: true
        visible: search.agreed
        placeholderText: search.t("Hersteller oder Modell", "Make or model")
        Accessible.name: search.t("Kopfhörer suchen", "Search headphones")
        onTextEdited: typing.restart()
        onAccepted: search.run()
    }

    // LoadState centres itself in its parent.
    Item {
        Layout.fillWidth: true
        implicitHeight: load.implicitHeight
        // Gone with it: a layout keeps the old height of an item that says 0.
        visible: search.agreed && load.shown !== "ok" && load.shown !== "idle"
        LoadState {
            id: load
            objectName: "opraLoad"
            app: search.app
            needsServer: false
            // An answer may come late, to a search that waited for the player: its hits are
            // not those of what stands here now.
            onFinished: function (kind, outcome) {
                if (outcome !== "ok" && outcome !== "empty") {
                    return
                }
                if (field.text === search.asked) {
                    search.hits = JSON.parse(search.app.headphones || "{}").hits || []
                } else if (!typing.running) {
                    search.hits = []
                    search.run()
                }
            }
            loadingTitle: search.t("Profile werden geladen …", "Loading the profiles …")
            emptyTitle: field.text.trim() === "" ? search.t("Welche Kopfhörer?", "Which headphones?")
                : search.t("Nichts gefunden", "Nothing found")
            emptyText: field.text.trim() === "" ? search.t("Gib Hersteller oder Modell ein.", "Type a make or a model.")
                : search.t("Zu diesen Kopfhörern hat OPRA kein Profil, oder sie heißen dort anders.",
                           "OPRA has no profile for these headphones, or names them otherwise.")
        }
    }

    KanteButton {
        objectName: "opraRetry"
        Layout.alignment: Qt.AlignHCenter
        visible: search.agreed && load.phase === "failed"
        text: search.t("Erneut", "Try again")
        onClicked: search.run()
    }

    Repeater {
        model: search.agreed ? search.hits : []
        delegate: HeadphoneHit {
            required property var modelData
            required property int index
            Layout.fillWidth: true
            app: search.app
            hit: modelData
            at: index
            chosen: search.chosen
            onChose: function (key) {
                search.chosen = key
                search.chose()
            }
            onApply: function (profile) { search.apply(modelData, profile) }
        }
    }

    OpraCredit {
        Layout.fillWidth: true
    }
    KanteSettingRow {
        Layout.fillWidth: true
        visible: search.agreed
        title: search.t("Profilliste von OPRA", "OPRA's list of profiles")
        hint: search.t("Ausschalten löscht die geladene Liste.", "Switching it off removes the loaded list.")
        KanteSwitch {
            objectName: "opraSwitch"
            Accessible.name: search.t("Profilliste von OPRA", "OPRA's list of profiles")
            checked: search.agreed
            onToggled: search.app.setSetting("opra", JSON.stringify(checked))
        }
    }
}
