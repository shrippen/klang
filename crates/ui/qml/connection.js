.pragma library
.import "lang.js" as Lang

/** One server's answer (`app.connection`) as a sentence: what is wrong and what to do. */
function said(check) {
    var t = Lang.t
    if (!check || !check.state) {
        return ""
    }
    switch (check.state) {
    case "ok": return t("Verbunden.", "Connected.")
    case "off": return t("Aus: keine Adresse eingetragen.", "Off: no address set.")
    case "checking": return t("Wird geprüft …", "Checking …")
    case "asked": return t("Verbindung wird aufgebaut …", "Connecting …")
    }
    switch (check.problem) {
    case "missing": return t("Keine Adresse eingetragen.", "No address set.")
    case "bad-address": return t("Die Adresse muss mit http:// oder https:// beginnen.", "The address must start with http:// or https://.")
            + (check.detail ? " (" + check.detail + ")" : "")
    case "unreachable": return t("Keine Antwort unter dieser Adresse. Läuft der Server, stimmt der Port?", "No answer at this address. Is the server running, is the port right?")
    case "timed-out": return t("Der Server hat zu lange gebraucht.", "The server took too long.")
    case "unread": return t("Die Einstellungsdatei ist nicht gelesen.", "The settings file is not read.")
    case "rejected": return t("Zugang abgelehnt: Benutzer, Passwort oder Token stimmen nicht.", "Access refused: user, password or token are wrong.")
    }
    return t("Fehler: ", "Error: ") + (check.detail || "")
}

function failed(check) {
    return !!check && check.state === "failed"
}

/** Whether `connection` (`app.connection`, JSON) says that no Navidrome is set up. */
function noServer(connection) {
    var navidrome = JSON.parse(connection || "{}").navidrome
    return !!navidrome && navidrome.problem === "missing"
}
