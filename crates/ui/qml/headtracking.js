.pragma library
.import "lang.js" as Lang

// The listener's head, followed so the music stays in the room (`status.head`), in words.

/** Degrees above or below the middle up to which a camera counts as level. */
var LEVEL = 5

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

/** A calibration is under way. */
function calibrating(head) {
    var how = head.calibration
    return !!how && (how.step === "countdown" || how.step === "hold")
}

/** Calibrating in words; "" before and without one. */
function calibration(head) {
    var how = head.calibration
    if (!how) {
        return ""
    }
    var look = Lang.t("Schau geradeaus auf den Bildschirm, vor dem du Musik hörst. ",
                      "Look straight at the screen you listen to music in front of. ")
    switch (how.step) {
    case "countdown": return look + how.left + " …"
    case "hold": return look + Lang.t("Still halten …", "Hold still …")
    case "done": return Lang.t("Mitte eingestellt.", "The middle is set.")
    case "moved": return Lang.t("Der Kopf hat sich bewegt: nichts geändert. Versuch es noch einmal.",
                                "Your head moved: nothing changed. Try again.")
    case "unseen": return Lang.t("Die Kamera hat keinen Kopf gesehen: nichts geändert. Versuch es noch einmal.",
                                 "The camera saw no head: nothing changed. Try again.")
    }
    // Why, where the camera said it: `how` names it as the head's status does.
    return (how.trouble ? trouble(how) + " " : "")
        + Lang.t("Ohne Kamera keine Mitte: nichts geändert.", "No middle without a camera: nothing changed.")
}

/** What a screen reader is told of calibrating; `going`: it was told the sentence before. */
function spoken(head, going) {
    var how = head.calibration
    if (going && how && how.step === "countdown") {
        return String(how.left)
    }
    if (going && how && how.step === "hold") {
        return Lang.t("Still halten …", "Hold still …")
    }
    return calibration(head)
}

/** Where the camera stands from the middle set for it. */
function place(head) {
    var at = head.middle
    if (!at) {
        return Lang.t("Keine Mitte eingestellt: Vorn ist der erste ruhige Blick.",
                      "No middle set: the front is where you first look calmly.")
    }
    var aside = at.yaw === 0 ? Lang.t("vor deiner Mitte", "in front of your middle")
        : Math.abs(at.yaw) + (at.yaw < 0 ? Lang.t("° links von deiner Mitte", "° left of your middle")
                                         : Lang.t("° rechts von deiner Mitte", "° right of your middle"))
    // A camera a little above or below is no news.
    var height = Math.abs(at.pitch) <= LEVEL ? ""
        : Lang.t(" und ", " and ") + Math.abs(at.pitch) + (at.pitch > 0 ? Lang.t("° darüber", "° above it")
                                                                      : Lang.t("° darunter", "° below it"))
    return Lang.t("Die Kamera steht ", "The camera stands ") + aside + height + "."
}

/** Whether following is on, where it can be switched (on headphones); undefined elsewhere. */
function switchable(settings) {
    if (!settings.dsp || settings.dsp.hearing !== "headphones") {
        return undefined
    }
    return !!settings.head && settings.head.follow === true
}
