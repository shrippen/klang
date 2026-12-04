# Code-Audit klang, 04.12.2026, Stand 5f03eb4

## Urteil
klang ist wartbar und in besserem Zustand als beim letzten Audit. Seit damals sind 32 PRs gemergt worden. Vier der acht Funde sind behoben: Die Bibliothek hat eine gemeinsame Schnittstelle für Server und Demo, die Mischplanung gibt es nur noch einmal, der Aufbau steht in `ARCHITECTURE.md`, und der Teil des Players, der entscheidet, was gespielt wird, hat jetzt viele Tests. Die Unterseite (Klangverarbeitung, Wiedergabe, Player) ist sauber geschichtet. Neue Schwächen gibt es jetzt in den Modi. Zehn der sechzehn Modi sind seit dem letzten Audit dazugekommen, und jeder baut selbst nach, wie er auf ein Laden wartet und was er bei leerem oder fehlgeschlagenem Laden zeigt. Das geschieht in vier verschiedenen Fassungen, und die Modi verhalten sich bei einem Fehler deshalb verschieden. Vier alte Funde sind offen. `ARCHITECTURE.md` führt sie als bekannte Abweichungen.

## Kennzahlen
| | letztes Audit | jetzt |
|---|---|---|
| Quelldateien | 95 | 138 |
| Einträge in der Bestandsliste | 0 | 0 |
| größte Datei (Zeilen) | 671 (`crates/player/src/worker.rs`) | 714 (`crates/player/src/core.rs`) |
| längste Funktion (Zeilen) | 57 (`Player::with_library`) | 55 (`Player::with_library`, `biquad::design`) |

Wie beim letzten Mal misst das Werkzeug die Liste der Befehle der Oberfläche fälschlich als Funktion (jetzt 74 Zeilen, `crates/ui/src/app.rs:105`). Sie ist keine Funktion, sondern eine Aufzählung.

## Funde

### 1. Jeder Modus baut selbst, wie er aufs Laden wartet und was er bei leerer oder fehlgeschlagener Sammlung zeigt
Die Oberfläche hat für alle Modi nur je ein Fach für das, was gerade lädt („busy“), was zuletzt fehlschlug („failed“), und je ein Fach für Katalog, Albenregal und Hörgeschichte. Kein Modus erfährt also direkt, ob sein eigenes Laden fertig ist. Deshalb haben fünf Modi denselben kleinen Ablauf von Hand nachgebaut: Er wartet, bis „busy“ den eigenen Namen zeigt und danach wieder leer ist. Die Anzeige „lädt / leer / fehlgeschlagen“ steht in vierzehn Modi, jedes Mal kopiert, in vier Fassungen:
- Vier Modi (Funkpeilung, Treppenhaus, Flur, Bohrkern) sagen nach einem Fehler, dass das Laden fehlgeschlagen ist.
- Sieben Modi (Wetter, Klangkarte, Lauschen, Tusche, Puls, Brücke, Schärfe) behaupten nach einem Fehler „Die Sammlung ist noch leer oder nicht analysiert“. Das ist der falsche Grund.
- Garten und Die Eine prüfen gar nicht auf einen Fehler. Schlägt ihr Laden fehl, zeigen sie die Alben, die zuletzt ein anderer Modus geladen hat. Ein fehlgeschlagenes Laden lässt das Fach nämlich unverändert.
- Ein Satz, Offene Fenster und Feuer haben gar keine Anzeige für Laden oder leere Sammlung.

Eine Verbesserung erreicht nur den Modus, in dem sie gemacht wird. Das zeigt sich schon: Die Fehleranzeige aus den PRs #27 und #31 kam in vier Modi an, in zwölf nicht. Jeder neue Modus kopiert wieder einen der vier Wege.
Vorschlag: Die Oberfläche meldet jedes Laden mit seinem Ergebnis (fertig, leer oder fehlgeschlagen mit Grund) an den Modus, der es angefordert hat. Ein gemeinsamer Baustein neben `ModePage` zeigt „lädt / leer / fehlgeschlagen“, und der Modus liefert nur Überschrift und Text für den leeren Fall.
Aufwand mittel (ein PR für die Oberfläche und den Baustein, danach die Modi in ein oder zwei PRs). Risiko mittel: Für das Laden in der Oberfläche gibt es Tests auf der Rust-Seite (`crates/ui/src/core/tests.rs`). Die Modi selbst prüft nur `tools/modes-check.sh` darauf, ob sie überhaupt laden.
Beleg: `crates/ui/src/app.rs:32-45`, `crates/ui/src/core.rs:287-293`, `crates/ui/src/core.rs:305-313`; Warteablauf: `crates/ui/qml/modes/Bohrkern.qml:160-173`, `Treppenhaus.qml:235-258`, `Flur.qml:241-254`, `Garten.qml:187-199`, `DieEine.qml:170-182`; Anzeigen: `Wetter.qml:517`, `Klangkarte.qml:471`, `Lauschen.qml:535`, `Tusche.qml:445`, `Puls.qml:503`, `Bruecke.qml:536`, `Schaerfe.qml:451` (ohne Fehlerfall), `Funkpeilung.qml:401`, `Treppenhaus.qml:543`, `Flur.qml:550` (mit Fehlerfall), `Garten.qml:438`, `DieEine.qml:623`; ohne Anzeige: `Satz.qml:291-296`, `Fenster.qml:198-205`, `Feuer.qml:104-106`.

### 2. Die Einstellungen liegen weiter zweimal im Speicher, und nur ein Teil wird abgeglichen
Unverändert seit dem letzten Audit. Die Oberfläche hält ihre Fassung der Einstellungen, der Player eine zweite. Nach einer Änderung auf der Einstellungsseite gibt die Oberfläche nur Lautstärke, Klang und Mischung weiter. Die Lautheitsangleichung, die der Player beim Abspielen benutzt, bleibt deshalb bis zum Neustart auf dem alten Wert, obwohl die Seite den neuen zeigt und speichert. Die Adresse der Haptik schreibt der Player in seine Fassung, aber niemand liest sie dort. Eine neue Einstellung braucht drei Stellen: die Oberfläche, einen eigenen Befehl an den Player und dessen Ablaufschleife.
Vorschlag: Der Player besitzt die Einstellungen allein und nimmt Änderungen mit einem einzigen Befehl entgegen. Die Oberfläche liest sie von dort und speichert nur.
Aufwand klein bis mittel. Risiko gering bis mittel: Die Entscheidungen des Players haben jetzt Tests, auch mit Lautheit. Für die Weitergabe von der Oberfläche an den Player gibt es keine.
Beleg: `crates/ui/src/core.rs:78`, `crates/ui/src/core.rs:477-485`, `crates/player/src/lib.rs:178`, `crates/player/src/lib.rs:381`, `crates/player/src/runner.rs:162-166`, `crates/player/src/runner.rs:331-334`, `crates/ui/qml/SettingsPage.qml:207-212`.

### 3. Ob die Server antworten, wird weiter auf zwei Wegen geprüft
Unverändert. Die Oberfläche prüft die Server mit eigenem Code und unterscheidet die Fehlerarten. Die Kommandozeile (`klang check`) prüft über die Bibliothek, und dort sind die Fehler schon zu bloßem Text geworden. Die Verbindungsdaten für Navidrome werden an zwei Stellen zusammengestellt. Die Oberfläche entfernt dabei Leerzeichen am Rand der Adresse, die Bibliothek nicht. Eine Adresse mit einem Leerzeichen am Ende besteht also die Prüfung und scheitert danach beim Öffnen. Wer eine Fehlermeldung verbessert oder einen Server dazunimmt, muss beide Wege ändern.
Vorschlag: Die Bibliothek baut die Verbindungen an einer Stelle, behält die Fehlerart und bietet die eine Prüfung an, die Oberfläche und Kommandozeile beide aufrufen.
Aufwand klein. Risiko gering: Die Prüfung hat drei Tests, die Server-Bausteine viele.
Beleg: `crates/player/src/connect.rs:42-79`, `crates/player/src/source.rs:72-89`, `crates/player/src/source.rs:103-109`, `crates/player/src/library.rs:87-89`, `crates/klang/src/main.rs:87-89`.

### 4. Die Kalenderrechnung steht weiter dreimal im Repo
Unverändert. Die Umrechnung zwischen Datum und „Tage seit 1970“ und die Bestimmung von „heute“ (im Demo über `DEMO_TODAY` festgelegt) stehen in der Hörgeschichte, in der Anzeige der Oberfläche und in der Demo-Welt. Zwei Fassungen von „heute“ sind Zeile für Zeile gleich. Wer etwa die Zeitzone berücksichtigen will, muss alle drei Stellen finden.
Vorschlag: eine kleine Datumsdatei im Player, die alle drei benutzen.
Aufwand klein. Risiko gering: Die Rechnungen in Hörgeschichte und Oberfläche haben Tests, die in der Demo-Welt nicht.
Beleg: `crates/player/src/history.rs:110-129`, `crates/ui/src/views.rs:135-182`, `crates/player/src/demo/world.rs:86-100`, `crates/player/src/demo/world.rs:195-233`.

### 5. Für „mehrere Lieder zugleich“ gibt es zwei Wege durch alle Schichten
Die Modi können mehrere Lieder gleichzeitig spielen lassen. Dafür gibt es den neueren, allgemeinen Weg („Szene“: Lautstärke, Ort, Klangfilter, einmal oder als Schleife) und den älteren („Stimmen“). Die Stimmen sind nur ein Sonderfall der Szene: als Schleife, ohne Ort, ohne Filter. Trotzdem hat der ältere Weg auf jeder Ebene einen eigenen Befehl, im Modus, in der Oberfläche, in deren Rust-Teil und im Player, und er wird am Ende in eine Szene umgewandelt. Nur Wetter und Offene Fenster benutzen ihn. Ändert sich, wie ein Modus Lieder übergibt, muss das zweimal geschehen, und dabei fällt leicht ein Unterschied durch: Fehlt die Lautstärke, ist sie bei Stimmen 0, in der Szene voll.
Vorschlag: Wetter und Offene Fenster schicken eine Szene. Der Weg über Stimmen fällt in allen Schichten weg, die Tests in `crates/player/tests/scenes.rs` gehen auf die Szene über.
Aufwand klein. Risiko gering: Der Weg über Szenen hat Tests im Player-Kern und im Durchlauf über die Demo-Bibliothek.
Beleg: `crates/ui/qml/modes/Wetter.qml:235`, `crates/ui/qml/modes/Fenster.qml:171`, `crates/ui/src/app.rs:124-136`, `crates/ui/src/app.rs:344-351`, `crates/ui/src/core.rs:414-441`, `crates/player/src/lib.rs:153-165`, `crates/player/src/lib.rs:282-293`.

### 6. Die Liste der Modi wird an drei Stellen von Hand gepflegt
Ein neuer Modus muss in die Liste des Fensters, in die Liste für den Bau und in die Liste des Messwerkzeugs eingetragen werden, mit derselben Reihenfolge und anders geschriebenen Namen. Die Prüfung `tools/modes-check.sh` liest die Liste für den Bau schon selbst aus. Das Messwerkzeug tut das nicht, und dort fällt ein vergessener Modus nicht auf. Bei sechzehn Modi und häufigen neuen ist das die Stelle, die am leichtesten vergessen wird.
Vorschlag: `tools/perf.sh` liest die Modi aus der Liste für den Bau wie `tools/modes-check.sh`. Das Fenster bekommt sie vom Bau, oder eine Prüfung stellt sicher, dass beide Listen gleich sind.
Aufwand klein. Risiko gering.
Beleg: `crates/ui/qml/Main.qml:35-52`, `crates/ui/build.rs:4-21`, `tools/perf.sh:16`, `tools/modes-check.sh:22-23`.

### 7. Nähe im Klangraum rechnen Modi selbst aus, neben der Rechnung im Player
Welches Lied nach Stimmung und Energie nah an einem anderen liegt, rechnet der Player (`app.nearest`). Er liefert aber immer nur ein einziges Lied. Schärfe braucht die nächsten zwölf und sortiert dafür den ganzen Katalog selbst nach derselben Formel. Wetter und Ein Satz haben die Formel ebenfalls eigens. Soll „nah“ einmal anders gemessen werden, etwa mit dem Tempo, ändert es sich nur im Player, und die Modi weichen ab, ohne dass es auffällt.
Vorschlag: Der Player bietet „die n nächsten Lieder zu einem Punkt“ an. Schärfe benutzt das. Wetter und Ein Satz holen die Nähe von dort, wo sie nicht nur für die eigene Zeichnung gebraucht wird.
Aufwand klein. Risiko gering: Die Nähe im Player hat Tests (`crates/player/src/catalog.rs`).
Beleg: `crates/player/src/catalog.rs:86-96`, `crates/ui/qml/modes/Schaerfe.qml:100-121`, `crates/ui/qml/modes/Wetter.qml:109`, `crates/ui/qml/modes/Satz.qml:266-268`.

### 8. Mischplaner und Haptik sind weiter Kopien aus den kopuz-Repos
Unverändert. Die Takterkennung wird geteilt, Mischplaner und Haptik-Anbindung sind kopiert. Die Abweichungen sind dieselben wie beim letzten Audit: Planung 12 von 576 Zeilen, Phrasen und Taktraster gleich, WebSocket 15, Protokoll 15, Testhilfen 25 Zeilen. Ein Fehler, der in einem Repo behoben wird, bleibt im anderen bestehen.
Vorschlag: Die Teile, die nicht vom Gastprogramm abhängen, als eigene Bausteine teilen, wie schon `kopuz-beat`.
Aufwand groß, über mehrere Repos. Risiko gering: Beide Seiten haben viele Tests.
Beleg: `crates/smartmix/src/plan.rs`, `crates/smartmix/src/phrase.rs`, `crates/smartmix/src/grid.rs`, `crates/haptik/src/ws.rs`, `crates/haptik/src/protocol.rs`, `crates/haptik/src/testkit.rs` gegen `../kopuz-smartmix/src/` und `../kopuz-buttplug/src/`; `Cargo.toml:23-24`.

### Bestandsliste
Die Bestandsliste (`structure.baseline`) enthält keinen Eintrag, nur die zwei Ausnahmen für die Skizzen und die Kante-Kopie. Hier gibt es nichts aufzuteilen. Die größten Dateien sind der Player-Kern (714 Zeilen) und die Modi Bohrkern, Die Eine und Ein Satz (628 bis 657 Zeilen). Alle liegen unter der Grenze von 800 Zeilen. Bei den Modi schrumpft Fund 1 jede Datei um ihren kopierten Teil.

## Seit dem letzten Audit
- **1. Einstellungen zweimal im Speicher:** offen, jetzt Fund 2. Steht in `ARCHITECTURE.md` als bekannte Abweichung.
- **2. Serverprüfung auf zwei Wegen:** offen, jetzt Fund 3. Steht als bekannte Abweichung.
- **3. Kalenderrechnung dreimal:** offen, jetzt Fund 4. Steht als bekannte Abweichung.
- **4. Mischplanung doppelt, Ausgabe zweimal eingerichtet:** behoben (PR #14). Der Planungsschritt steht einmal (`crates/player/src/mixer.rs:169`) und wird von Wiedergabe und `klang mix` benutzt. „Anfang/Ende“ gibt es nur noch einmal (`crates/dsp/src/mix.rs:24`), und die Ausgabe wird an einer Stelle eingerichtet (`crates/player/src/settings.rs:185`).
- **5. Demo und Server bei jeder Abfrage von Hand verzweigt:** behoben (PR #5). Eine gemeinsame Schnittstelle hat zwei Umsetzungen (`crates/player/src/source.rs:30`, `crates/player/src/demo/source.rs`), und der Compiler meldet eine vergessene Abfrage.
- **6. Schichten im README stimmen nicht:** behoben (PRs #3, #12). `ARCHITECTURE.md` beschreibt die Schichten mit der Klangverarbeitung als gemeinsamem Vokabular. Die Oberfläche bekommt die Geräteliste vom Player und kennt weder Haptik noch Wiedergabe noch Server (geprüft an allen `Cargo.toml`).
- **7. Steuerung der Wiedergabe ohne Tests:** behoben (PRs #4, #7 und folgende). Der Player-Kern hat 46 Tests (`crates/player/src/core/tests*.rs`), der Durchlauf über die Demo-Bibliothek 8 (`crates/player/tests/scenes.rs`), die Wiedergabe ohne Gerät eigene. Die Auswahlregeln haben nur einen Test (`crates/player/src/chooser.rs`).
- **8. Kopien aus den kopuz-Repos:** offen, jetzt Fund 8. Steht als bekannte Abweichung.
- Abgelehnte Funde: keine.
