# Code-Audit klang, 22.12.2026, Stand 6dab039

Zwei Prüfer haben das Repo geteilt gelesen: einer `crates/ui`, einer alles Übrige.

## Urteil
klang ist wartbar: Die Bausteine kennen nur, was sie kennen dürfen, die Strukturprüfung meldet keinen Verstoß (vier lange Zeichenblöcke misst sie nicht, Fund 10), und alle vier Funde des letzten Audits sind behoben. Neu ist, dass eine weitere Fähigkeit der Bibliothek an vielen Stellen eingetragen werden muss, im Player wie in der Oberfläche. Beide Kerndateien stehen wieder kurz vor der Größengrenze, die der Oberfläche deswegen (Fund 4), die des Players wegen Warteschlange und Einschlafzeit (Fund 3). Die übrigen Funde sind kleine Doppelungen.

## Kennzahlen
| | letztes Audit | jetzt |
|---|---|---|
| Quelldateien | 178 | 311 |
| Einträge in der Bestandsliste | 0 | 0 |
| größte Datei (Zeilen) | 763 (`crates/ui/qml/modes/Echolot.qml`) | 800 (`crates/ui/src/core/tests.rs`); ohne Tests 791 (`crates/ui/src/core.rs`, `crates/player/src/core.rs`) |
| längste Funktion (Zeilen) | 55 (`biquad::design`) | 76 (`Core::take`, `crates/ui/src/core.rs:448`) |

Vier Zeichenblöcke in Modi sind länger, bis 147 Zeilen (Fund 10).

## Funde

### 1. Die Regel für sichere Dateinamen gilt nur in zwei von vier Ablagen
Behoben: #123

Eine Funktion macht aus der Kennung eines Lieds einen sicheren Dateinamen, weil man Kennungen vom Server nicht trauen soll. Cover und Wellenformen benutzen sie, Audiodateien und Beat-Analysen setzen die Kennung roh ein. Wer eine Ablage hinzufügt oder einen Server mit anderen Kennungen anbindet, findet zwei Vorbilder, und eines davon ist falsch.
Vorschlag: Alle vier Ablagen bilden den Dateinamen über diese eine Funktion, die Kennung wie die Endung.
Aufwand: klein. Risiko: gering. Die Namen von Audiodateien und Covern haben Tests, die der Beat-Analysen nicht. Vor der Änderung prüfen, dass vorhandene Dateien ihren Namen behalten.
Nachgeprüft vom Overseer: Auch die Dateiendung kommt roh vom Server. Ein bösartiger oder gekaperter Server könnte damit eine Datei außerhalb des Ordners anlegen (`crates/player/src/cache.rs:58`, `cache.rs:99`).
Beleg: Regel `crates/player/src/names.rs:3-16`; benutzt in `crates/player/src/library.rs:484` und `crates/player/src/waveform.rs:13`; umgangen in `library.rs:472-480` und `crates/player/src/mixer.rs:182-184`

### 2. Fünf Auswahlwörter werden zweimal gedeutet
Behoben: #132

Einschlafzeit, Wiederholen, Platz in der Warteschlange, Herz-Ziel und Radio-Ziel kommen als Wort aus der Oberfläche. Seit der neuen Leitung wird das Wort zuerst in eine feste Auswahl übersetzt, dann vom Dienst wieder in ein Wort und vom Kern ein zweites Mal gedeutet. Beide Deutungen haben ein stilles „alles andere heißt …“; nur beim Radio-Ziel meldet die zweite einen Fehler.

**Was es teurer macht:** Wer eine neue Wahl hinzufügt, zum Beispiel eine weitere Art der Einschlafzeit, muss sie an beiden Stellen eintragen. Vergisst er die zweite, tut der Knopf ohne Meldung etwas anderes (beim Radio: er meldet „no such radio“).

**Vorschlag:** Der Kern nimmt die feste Auswahl direkt an, wie er es bei „was kommt nach der Liste“ schon tut; die zweite Deutung und die Rückübersetzung für diese fünf entfallen.

**Aufwand** klein. **Risiko** gering: Der Compiler findet alle Aufrufer. Die Tests in `sleep.rs` und `repeat.rs` prüfen heute die zweite Deutung und werden angepasst.

**Beleg:**
- Erste Deutung: `crates/wire/src/word.rs:31-46`, `word.rs:56-73`, `word.rs:91-108`, `word.rs:117-134`
- Zurück ins Wort: `crates/ui/src/service.rs:200`, `service.rs:225`, `service.rs:247`, `service.rs:248`, `service.rs:317`
- Zweite Deutung: `crates/ui/src/core/sleep.rs:12-20`, `crates/ui/src/core/repeat.rs:10-16`, `crates/ui/src/core/queue.rs` (`queue_add`), `crates/ui/src/core/marks.rs:308-313`, `crates/ui/src/core/radio.rs` (`radio`)
- Vorbild: `service.rs:219-220`

### 3. Was nach dem laufenden Lied kommt, steht in drei Dateien, und die größte davon ist voll
Behoben: #126

Wer ändert, wie das nächste Lied gewählt, vorbereitet oder verworfen wird, muss drei Dateien zusammen lesen. Die Datei, die laut ihrer Überschrift dafür da ist, hat nur 35 Zeilen. Der Schritt „der Mixpunkt ist schon vorbei, also überblenden“ holt sich an zwei Stellen selbst die Position des laufenden Lieds. Eine Erklärung ist beim Verschieben an der falschen Funktion hängen geblieben. In der Hauptdatei sind noch 9 Zeilen frei, die nächste größere Änderung scheitert also an der Strukturprüfung.
Vorschlag: Diese Funktionen unverändert in die vorhandene kleine Datei verschieben und den doppelten Schritt zusammenlegen.
Aufwand: klein, fast nur Verschieben, aber mehr als 100 bewegte Zeilen. Risiko: gering, dieser Teil ist mit am dichtesten getestet.
Beleg: `crates/player/src/core.rs:566-691`, `crates/player/src/core/order.rs:305-317` und `324-391`, `crates/player/src/core/next.rs:1-35`; doppelter Schritt `core.rs:614-621` und `core.rs:650-651`; falsche Erklärung `order.rs:324-328`

### 4. Eine neue Art zu laden muss an rund 24 Stellen in 10 Dateien eingetragen werden
Behoben: #134

Beispiel „lange nicht gehörte Alben“. Der Kern der Oberfläche hat eigene Listen dafür, was geladen wurde und was er meldet. Die Leitung zum Fenster hat dieselbe Liste noch einmal, und eine Datei dazwischen übersetzt Eintrag für Eintrag. Die meisten vergessenen Stellen meldet der Compiler (das Bauprogramm), drei aber nicht:
- ob nur die letzte Anfrage zählt,
- ob die Antwort überhaupt als Seite angezeigt wird,
- ob Herzen und Sterne aus der Antwort übernommen werden.

Bei der dritten fehlen heute Playlisten, Radio und Hörgeschichte, obwohl der Kommentar dort „jedes Lied, das ein Laden vom Server brachte“ verspricht und nur den Katalog ausnimmt. Ob das Absicht ist, steht nirgends. Sichtbar ist die Lücke heute nur bei Playlisten: Die Modi der Hörgeschichte zeigen keine Herzen, und das laufende Lied eines Radios fragt der Kern neu ab.

**Was es teurer macht:** jede neue Seite und jede neue Liste. `core.rs` wurde im letzten Audit-Fix von 722 auf 603 Zeilen verkleinert und hat jetzt wieder 791 (Grenze 800). Der Wegweiser in `ARCHITECTURE.md` nennt für neue Daten nur drei der Dateien.

**Vorschlag:** Der Kern meldet direkt in der Sprache der Leitung (deren Namen für Ladearten und Ergebnisse benutzt er schon), und je Ladeart steht an einer Stelle, in welches Fach sie gehört, wann sie leer ist und welche Herzen sie mitbringt. Am besten vor Schritt 3 des Dienst-Umbaus, der diesen Code in ein eigenes Programm verschiebt.

**Aufwand** mittel. **Risiko** gering bis mittel: Laden, Herzen und Leitung haben Tests; viele davon lesen die alte Liste und müssen mit umgestellt werden.

**Beleg:**
- Listen und Übersetzung: `crates/ui/src/core.rs:63-79`, `core.rs:82-118`, `core.rs:129-155`, `crates/ui/src/service.rs:351-438`
- Beispiel im Kern: `core.rs:74`, `core.rs:146`, `core.rs:510`, `core.rs:740`, `crates/ui/src/core/albums.rs:18-22`, `crates/ui/src/core/loads.rs:28`, `loads.rs:109`, `loads.rs:125`, `loads.rs:144`, `crates/ui/src/core/marks.rs:291`
- Beispiel in Dienst und Fenster: `service.rs:333`, `service.rs:432`, `crates/ui/src/app.rs:72`, `app.rs:230`, `app.rs:244`, `app.rs:530`, `app.rs:571`, `crates/ui/src/app/loads.rs:138-141`, `crates/ui/src/app/updates.rs:82`
- Beispiel in der Leitung: `crates/wire/src/word.rs:163`, `word.rs:186`, `crates/wire/src/message.rs:200`, `message.rs:223`, `message.rs:353`
- Still vergessbar: `loads.rs:16-33`, `core.rs:743`, `marks.rs:273-303`
- Wegweiser: `ARCHITECTURE.md:83`

### 5. Zehn Modi bauen den Kopfhörer-Hinweis selbst, neun rechnen selbst aus, welches Lied wie laut klingt
Behoben: #129

Zehn Modi prüfen jeder für sich, ob Kopfhörer gewählt sind und ob das Gerät räumliches Hören kann, und zeigen dazu einen eigenen Hinweis. Für denselben Fall gibt es schon mehrere Fassungen: Nur die Klangkarte nennt die vermutliche Ursache (Abtastrate). Dirigent, Lauschen und Warp haben denselben langen Satz wortgleich kopiert. Dazu steht die kleine Rechnung „Lautheit je Lied“ achtmal gleich da, in Wetter mit einem anderen Wert.

**Was es teurer macht:** Ändert sich der Name der Einstellung, der Grund oder die Form der Statusmeldung, müssen neun oder zehn Dateien geändert werden. Ein neuer räumlicher Modus kopiert alles noch einmal.

**Vorschlag:** Die gemeinsame Grundseite aller Modi (`ModePage`) liefert „Kopfhörer gewählt“, „Lautheit je Lied“ und den fertigen Hinweis; der Modus gibt nur an, was man ohne Kopfhörer verpasst.

**Aufwand** klein bis mittel. **Risiko** gering: Alle zehn Modi werden in Tests geladen, aber kein Test prüft den Hinweis selbst; der käme zuerst.

**Beleg** (alle unter `crates/ui/qml/modes/`; Zielort `crates/ui/qml/ModePage.qml:22-33`):
- Hinweis: `Dirigent.qml:72`, `Dirigent.qml:97-105`, `Echolot.qml:117`, `Echolot.qml:721-726`, `Flur.qml:88`, `Flur.qml:468-473`, `Klangkarte.qml:52-57`, `Klangkarte.qml:91-93`, `Lauschen.qml:74`, `Lauschen.qml:136-143`, `Ouija.qml:89`, `Ouija.qml:564-569`, `Pendel.qml:66-73`, `Schaerfe.qml:72`, `Schaerfe.qml:428-433`, `Treppenhaus.qml:85-92`, `Warp.qml:88`, `Warp.qml:117-124`
- Lautheit: `Dirigent.qml:88-95`, `Echolot.qml:118-125`, `Flur.qml:90-97`, `Klangkarte.qml:81-88`, `Lauschen.qml:127-134`, `Ouija.qml:91-98`, `Treppenhaus.qml:68-75`, `Warp.qml:109-116`, `Wetter.qml:94-101`

### 6. „Kein Server eingerichtet“ ist als komplette zweite Bibliothek ausgeschrieben
Behoben: #128

Die Bibliothek kann 29 Dinge, etwa suchen, Playlists ändern oder laden. Für den Fall ohne Server ist jedes davon noch einmal geschrieben, und 27 davon geben nur denselben Fehler zurück. Auch ein Test, der nur das Laden anders haben will, reicht alle übrigen einzeln durch. Jede neue Fähigkeit muss deshalb an sechs Stellen eingetragen werden: Beschreibung, echter Server, kein Server, Demo, Bibliothek und Test. Die Beschreibung der Bibliothek wurde seit dem letzten Audit in 11 bis 12 Commits geändert.
Vorschlag: Die Bibliothek merkt sich entweder die Quelle oder den Grund, warum es keine gibt, und die zweite Ausführung entfällt; Hörverlauf und die Auskunft „AudioMuse vorhanden“ müssen dabei weiter ohne Server gehen.
Aufwand: klein bis mittel. Risiko: gering, Demo, Bibliothek und Laden haben Tests.
Beleg: `crates/player/src/source.rs:35-109` (Beschreibung), `source.rs:137-265` (Server), `source.rs:271-393` (kein Server), `crates/player/src/library.rs:156-311`, `crates/player/src/demo/source.rs:16-146`, `crates/player/src/library/stream_tests.rs:48-191`

### 7. Eine Audiodatei ganz durchzulesen ist zweimal fast wortgleich geschrieben
Behoben: #125

Die Beat-Analyse und die Wellenform öffnen eine Datei, suchen die Tonspur, überspringen kaputte Stücke und gehen dann Bild für Bild durch. Rund 30 Zeilen davon sind gleich, erst das Rechnen am Ende unterscheidet sich. Das Suchen der Tonspur steht beim Abspielen ein drittes Mal. Ein neues Dateiformat oder ein anderer Umgang mit kaputten Dateien muss deshalb an zwei bis drei Stellen geändert werden.
Vorschlag: Eine gemeinsame Funktion liest die Datei und gibt jedes Bild an Beat-Analyse oder Wellenform weiter.
Aufwand: klein. Risiko: gering bis mittel. Die Wellenform ist an echten Dateien getestet, bei der Beat-Analyse prüfen die Tests in derselben Datei nur das Zeitfenster.
Beleg: `crates/engine/src/excerpt.rs:32-76`, `crates/engine/src/envelope.rs:23-63`, `crates/engine/src/decode.rs:130-147`

### 8. Tasten, Einschlafzeiten und Reiternamen des Players stehen in Befehlssuche und Player getrennt
Behoben: #127

Die Befehlssuche (Strg+K) hat eigene Listen der Einschlafzeiten (15 bis 90 Minuten), der Reiter und der Tastenkürzel. Das Einschlafmenü, die Reiterleiste und die echten Tasten stehen woanders noch einmal. Einige Tastennamen stehen sogar dreimal da, weil auch die Knöpfe sie im Tooltip zeigen. Kein Test vergleicht die Listen.

**Was es teurer macht:** eine Taste umlegen, eine Zeit ergänzen, einen Reiter einfügen oder umbenennen. Wird eine Stelle vergessen, zeigt die Befehlssuche eine falsche Taste oder öffnet den falschen Reiter, denn sie zählt die Reiter nach ihrer Nummer.

**Vorschlag:** `commands.js` bleibt die eine Liste; Einschlafmenü, Reiternamen, Tasten und Tooltips lesen daraus.

**Aufwand** klein. **Risiko** gering: Befehlssuche, Einschlafmenü und Tasten haben Tests.

**Beleg:**
- Einschlafzeiten: `crates/ui/qml/commands.js:7`, `crates/ui/qml/NowTab.qml:251-285`
- Reiter: `commands.js:8-13`, `crates/ui/qml/PlayerPage.qml:26-31`, `PlayerPage.qml:39-44`
- Tasten: `commands.js:48-52`, `PlayerPage.qml:89-103`, `NowTab.qml:550`, `NowTab.qml:557`, `NowTab.qml:564`

### 9. Die Verbindung zu Navidrome und die zu AudioMuse behandeln dasselbe getrennt und laufen auseinander
Behoben: #131

Beide prüfen die Adresse gleich und übersetzen Verbindungsfehler mit demselben Code. Leitet ein Server auf eine andere Adresse um, schickt die Navidrome-Seite die Anfrage vollständig neu, weil die benutzte Bibliothek laut Kommentar sonst den Inhalt verliert. AudioMuse verschickt auch Anfragen mit Inhalt, hat diese Behandlung aber nicht. Jede Verbesserung an der Verbindung muss man also zweimal machen, und hier ist das einmal nicht geschehen.
Vorschlag: Ein kleiner gemeinsamer Baustein übernimmt Adressprüfung, Fehler und Umleitung für beide.
Aufwand: mittel. Es entsteht ein neuer Baustein, der auch in `ARCHITECTURE.md` gehört. Risiko: mittel. Beide Seiten haben Tests, aber mit nachgestellter Verbindung, die echte Übertragung prüfen sie so nicht.
Beleg: Fehler `crates/navidrome/src/http.rs:117-123` und `crates/audiomuse/src/http.rs:55-61`; Adresse `crates/navidrome/src/client.rs:66-69` und `crates/audiomuse/src/client.rs:60-63`; Umleitung nur in `crates/navidrome/src/http.rs:49-50`, `106-114`, `131-144`; AudioMuse mit Inhalt `crates/audiomuse/src/http.rs:43-51`, `81-95` und `crates/audiomuse/src/client.rs:98-104`

### 10. Songtitel ohne Überlappung zu setzen ist zweimal gebaut, mitten in sehr langen Zeichenblöcken
Behoben: #130

Klangkarte und Sternbild kürzen Titel, probieren Plätze um den Punkt herum und prüfen auf Überschneidung, mit fast gleichem Code. Bonsai hat eine einfachere dritte Fassung. Der Code steckt in Zeichenblöcken von 147 (Klangkarte), 111 (Sternbild) und 91 Zeilen (Bonsai); auch Fahrzeit hat einen mit 84. Die Grenze liegt bei 80 Zeilen je Funktion. Die Strukturprüfung meldet trotzdem null Verstöße, diese Blöcke misst sie also offenbar nicht.

**Was es teurer macht:** Eine Verbesserung an der Beschriftung muss zwei- bis dreimal gemacht werden. Wer an der Karte etwas zeichnen will, muss den ganzen Block lesen.

**Vorschlag:** Das Platzieren in eine gemeinsame Hilfsdatei ohne Zeichnen legen (Punkte und Titelbreiten hinein, Plätze heraus) und die Zeichenblöcke in benannte Schritte teilen (Achsen, Punkte, Titel). Die Lücke im Prüfwerkzeug gehört in das Repo `regeln`.

**Aufwand** klein bis mittel. **Risiko** mittel: Tests laden die Modi, prüfen aber das Bild nicht. Das Platzieren lässt sich danach allein testen; dazu Bildschirmfotos vorher und nachher.

**Beleg** (unter `crates/ui/qml/modes/`):
- Zeichenblöcke: `Klangkarte.qml:225`, `Sternbild.qml:434`, `Bonsai.qml:449`, `Fahrzeit.qml:276`
- Platzieren: `Klangkarte.qml:314-351`, `Sternbild.qml:521-543`, `Bonsai.qml:527-533`

### Kleineres
Zwei weitere Doppelungen, nach hinten gestellt:

**Die Zeitanzeige „4:08“ ist fünfmal gebaut.** Der Player hat eine Funktion dafür, die auch Stunden kann. Sie liegt in der Datei für die Warteschlange, wo sie niemand sucht. Vier Modi haben deshalb eigene Fassungen. Sie runden verschieden, und keine kennt Stunden: Ein Stück von 75 Minuten heißt in Deck „75:00“, im Player „1:15:00“.

**Was es teurer macht:** Jede Änderung an der Zeitanzeige muss an fünf Stellen gemacht werden, und der nächste Modus baut die sechste.

**Vorschlag:** Die Funktion in eine eigene kleine Datei `time.js` legen, die Player und Modi benutzen. Dabei drei Werte streichen, die niemand liest.

**Aufwand** klein. **Risiko** gering. Die Anzeige der Modi ändert sich in Randfällen (Rundung, Stunden); das muss der PR nennen.

**Beleg:**
- Zeitanzeige: `crates/ui/qml/comingqueue.js:71-79`, `crates/ui/qml/modes/Deck.qml:88-91`, `crates/ui/qml/modes/DieEine.qml:119-122`, `crates/ui/qml/modes/Fahrzeit.qml:175-177`, `crates/ui/qml/modes/Webstuhl.qml:220-223`
- Ungenutzt: `crates/ui/qml/modes/Feuer.qml:32`, `Feuer.qml:59`, `crates/ui/qml/modes/Fenster.qml:33`

**Jeder Test baut und löscht seinen Ordner selbst.** An 24 Stellen in 14 Dateien dieses Teils wird ein Ordner für Testdateien von Hand angelegt, dazu kommen 8 Stellen in der Oberfläche. Vier Tests der Bibliothek beginnen fast gleich. Aufgeräumt wird am Ende des Tests, nach einem Fehlschlag bleibt der Ordner also liegen. Wer den Ort oder den Aufbau der Demo-Bibliothek ändert, muss alle diese Stellen anfassen.
Vorschlag: Ein gemeinsamer Helfer legt den Ordner an und räumt ihn auch nach einem Fehlschlag weg, ein zweiter öffnet darin die Demo-Bibliothek.
Aufwand: mittel, wegen der vielen Stellen, aber in Schritten möglich. Risiko: sehr gering, nur Tests ändern sich.
Beleg: `crates/player/src/library.rs:548`, `575`, `618`, `648`; `chooser.rs:150`, `177`, `210`; `settings.rs:410`, `666`, `681`; `history.rs:268`, `291`; `later.rs:143`, `160`; `cache.rs:213`; `keep.rs:149`; `waveform.rs:38`; `lib.rs:537`; `library/stream_tests.rs:217`; `demo/tests.rs:26`; `demo/cover.rs:181` (alle unter `crates/player/src/`); `crates/player/tests/scenes.rs:42`, `385`; `crates/engine/src/testwav.rs:10`

### Fehler, beim Audit aufgefallen
Behoben: #124

Herzen in einer neu geladenen Playlist: Nimmt die Person ein in klang gegebenes Herz in einer anderen App zurück, zeigt klang es dort weiter an. Am Code gelesen, nicht nachgestellt. Gehört zu Fund 4.
Beleg: `crates/ui/src/core/marks.rs:273-303`, `crates/ui/qml/marks.js:6-9`, `crates/ui/qml/PlaylistView.qml:75`.

### Bestandsliste
Kein Eintrag, nur die zwei Ausnahmen für die Skizzen und die Kante-Kopie. Nah an der Grenze von 800 Zeilen:
- `crates/ui/src/core/tests.rs` (800): Die nächste Zeile bricht die Prüfung. Natürliche Naht: Einstellungen, Laden und Warteschlange in eigene Dateien, wie `tests/find.rs` und `tests/marks.rs`.
- `crates/ui/src/core.rs` (791): wird mit Fund 4 kürzer.
- `crates/ui/src/app.rs` (739): in Ordnung, fast nur die Liste der Befehle und Werte.
- `Sternbild.qml` (735): wird mit Fund 10 kürzer.
- `Echolot.qml` (734): in Ordnung, seit dem letzten Audit kürzer (763).
- `crates/player/src/core.rs` (791): wird mit Fund 3 kürzer.
- `crates/navidrome/src/tests.rs` (799), `crates/engine/src/behaviour.rs` (766), `crates/player/src/core/tests.rs` (762): Testdateien, beim nächsten Wachsen nach Thema teilen.

## Entscheidung
Der Eigentümer hat am 22.12.2026 alle zehn Funde und den Fehler zum Beheben gewählt. „Kleineres“ stand nicht zur Wahl.

## Seit dem letzten Audit
- **1. Ein Satz und Hautmusik laden auf die alte Art:** behoben (PR #70). Beide benutzen `LoadState` und dessen Meldung „fertig“ (`Satz.qml:299-313`, `Haut.qml:149-154`). Hautmusik zeigt jetzt „lädt“, „fehlgeschlagen“ und „kein Album“ (`Haut.qml:105-117`).
- **2. Modi der Hörgeschichte laden die Alben selbst:** behoben (PR #71). Die Hörgeschichte kommt mit Alben, Liedern („beste zuerst“) und Grund bei Fehlern (`crates/ui/src/views.rs:206-240`). Der Player fragt jedes Album einmal ab und sortiert an einer Stelle (`crates/player/src/history.rs:138-172`). Flur, Echolot und Bohrkern wählen nur noch aus (`Flur.qml:119-156`, `Echolot.qml:228-262`, `Bohrkern.qml:106-119`).
- **3. Ersatz der Oberfläche für Tests weicht ab:** behoben (PR #69). Ein Rust-Test vergleicht Namen, Zahl der Eingaben und Typen (`crates/ui/src/fakeapp_test.rs:164-186`); der alte Schalter ist weg. Der Ersatz darf weiterhin weniger können als das Original, das ist dort so festgelegt.
- **4. Rust-Datei der Oberfläche mit sechs Aufgaben:** wie vorgeschlagen behoben (PR #72, dazu #97). Einstellungen, Szenen und Klangsuche haben eigene Dateien (`crates/ui/src/core/settings.rs`, `scene.rs`, `sounds.rs`). Die Datei ist aber wieder auf 791 Zeilen gewachsen; die Ursache ist Fund 4.
- **Rest aus dem Audit davor (Nr. 7, Wetter rechnet Nähe selbst):** offen. Wetter wählt Lieder in Hörweite weiter mit eigener Formel, ohne Tempo (`Wetter.qml:109`, `Wetter.qml:172-193`). Klein, nicht als Fund gezählt.
- **Hinweis zu den Nummern in `ARCHITECTURE.md`:** offen. Der Satz verweist weiter auf das Audit vom 30.11.2026, die Abweichungen darunter tragen keine Nummer (`ARCHITECTURE.md:102`).
- **Frühere Behebungen, die hier weiter halten:** Die Serververbindungen werden an einer Stelle zusammengesetzt (`crates/player/src/connect.rs:49-68`), das Kalenderrechnen steht einmal in `crates/player/src/date.rs`, und die Einstellungen haben einen Besitzer (`crates/player/src/settings.rs:254-289`).
- **Abgelehnte Funde:** In `AUDIT.md` steht keiner. Die Kopien aus kopuz sind nicht gemeldet, weil der Eigentümer das in #63 entschieden hat.
