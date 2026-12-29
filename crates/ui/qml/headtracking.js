.pragma library
.import "lang.js" as Lang

// The listener's head, followed so the music stays in the room (`status.head`), in words.

/** How it goes in a parsed status: {state, trouble, detail, yaw, cameras}. */
function of(status) {
    return (status && status.head) || { state: "off", trouble: null, detail: null, yaw: null, cameras: [] }
}

/** The camera is on. */
function films(head) {
    return ["opens", "seen", "lost"].indexOf(head.state) >= 0
}

function trouble(head) {
    switch (head.trouble) {
    case "no-camera": return Lang.t("Keine Kamera gefunden.", "No camera found.")
    case "gone": return Lang.t("Die gewählte Kamera ist nicht angeschlossen.", "The chosen camera is not connected.")
    case "busy": return Lang.t("Ein anderes Programm benutzt die Kamera.", "Another program is using the camera.")
    case "denied": return Lang.t("klang darf nicht auf die Kamera zugreifen.", "klang has no access to the camera.")
    case "unfit": return Lang.t("Diese Kamera liefert kein Bild, das klang lesen kann.",
                                "This camera sends no picture klang can read.")
    }
    return Lang.t("Die Kamera macht Probleme: ", "The camera has a problem: ") + (head.detail || "")
}

function side(yaw) {
    if (yaw === 0) {
        return Lang.t("geradeaus", "straight ahead")
    }
    return Math.abs(yaw) + (yaw > 0 ? Lang.t("° nach rechts", "° to the right") : Lang.t("° nach links", "° to the left"))
}

/** What becomes of the head, as a sentence; "" where there is nothing to say. */
function said(head) {
    switch (head.state) {
    case "unheard": return Lang.t("Geht nur in Stereo mit 44,1 oder 48 kHz: Die Musik klingt wie immer.",
                                  "Works only in stereo at 44.1 or 48 kHz: the music sounds as ever.")
    case "rests": return Lang.t("Die Kamera ist aus, bis Musik läuft.", "The camera is off until music plays.")
    case "opens": return Lang.t("Die Kamera geht an …", "The camera starts …")
    case "seen": return Lang.t("Die Kamera ist an. Dein Kopf: ", "The camera is on. Your head: ") + side(head.yaw) + "."
    case "lost": return Lang.t("Die Kamera ist an, sieht aber keinen Kopf: Die Musik kommt von vorn.",
                               "The camera is on but sees no head: the music comes from the front.")
    case "failed": return trouble(head)
    }
    return ""
}
