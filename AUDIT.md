# Code-Audit klang, 05.12.2026, Stand c0b50e2

## Urteil
klang ist wartbar und deutlich besser als beim letzten Audit. Seit damals sind 31 PRs gemergt worden. Von den acht Funden sind sechs behoben, einer ist bis auf einen Rest behoben, und beim achten hat der Eigentümer anders entschieden. Die Einstellungen gibt es nur noch einmal, die Server werden an einer Stelle geprüft, die Kalenderrechnung steht einmal, und jeder Modus erfährt jetzt, wie sein eigenes Laden ausging. Die neuen Schwächen sind kleiner als die alten. Die drei Modi, die mit der Hörgeschichte arbeiten, laden die Alben dazu jeder selbst. Der Ersatz der Oberfläche, gegen den die Modi getestet werden, wird von Hand nachgeführt und weicht schon ab. Und die Rust-Datei der Oberfläche sammelt immer mehr Aufgaben.

## Kennzahlen
| | letztes Audit | jetzt |
|---|---|---|
| Quelldateien | 138 | 178 |
| Einträge in der Bestandsliste | 0 | 0 |
| größte Datei (Zeilen) | 714 (`crates/player/src/core.rs`) | 763 (`crates/ui/qml/modes/Echolot.qml`) |
| längste Funktion (Zeilen) | 55 (`Player::with_library`, `biquad::design`) | 55 (`biquad::design`) |

Die Liste der Befehle der Oberfläche, die das Werkzeug früher fälschlich als lange Funktion gemessen hat, zählt nicht mehr dazu.

## Funde

### 1. Ein Satz und Hautmusik warten noch auf die alte Art auf ihr Laden
Alle anderen 29 Modi benutzen den gemeinsamen Baustein `LoadState`. Er zeigt „lädt“, „leer“ und „fehlgeschlagen“ und hört nur auf die Antwort zum eigenen Laden. Ein Satz und Hautmusik benutzen ihn nicht. Sie reagieren darauf, dass sich das gemeinsame Fach für Katalog oder Albenregal ändert, gleich wer es gefüllt hat. Ein Satz zeigt beim Laden und bei leerer Sammlung keinen Zustand. Seine Textsuche wartet mit einem eigenen Merker, und nach einer fehlgeschlagenen Suche bleibt der Merker gesetzt. Bei Hautmusik tut der Knopf „ein Lied starten“ nichts Sichtbares, wenn das Regal leer zurückkommt. Bei einem Fehler erscheint nur der allgemeine Hinweis oben. `ARCHITECTURE.md` verlangt für jeden Modus `LoadState`. Eine Verbesserung am Baustein erreicht diese beiden Modi nicht. Wer in einem der beiden etwas am Laden ändert, muss die alte Art erst verstehen.
Vorschlag: Beide Modi auf `LoadState` und dessen Meldung „fertig“ umstellen, wie die anderen 29 in den PRs #59 und #61.
Aufwand klein. Risiko gering bis mittel: `LoadState` hat eigene Tests, die beiden Modi haben keinen.
Beleg: `crates/ui/qml/modes/Satz.qml:206-216`, `Satz.qml:291-297`, `Satz.qml:299-306`, `crates/ui/qml/modes/Haut.qml:104-115`, `Haut.qml:126-129`, `ARCHITECTURE.md:74`.

### 2. Die Modi der Hörgeschichte laden deren Alben jeder selbst, nachdem die Oberfläche sie schon einmal gefragt hat
Die Hörgeschichte nennt je Jahr die Alben und die gehörten Stunden. Wenn die Oberfläche sie lädt, fragt sie bei Navidrome jedes Album einzeln nach Name und Künstler. Geht das schief, bleibt der Name leer, ohne Meldung. Danach laden Flur der Jahre und Echolot jedes Album noch einmal einzeln, eins nach dem anderen, und zwar jeder mit seiner eigenen Kette. Bohrkern lädt ein Album noch einmal, wenn man darauf tippt. Die Regel, welche Lieder eines Albums die besten sind (die meistgespielten zuerst, dann die Stücke ab dem zweiten), steht in Flur und in Echolot je einmal. Die Suche eines Albums im Regal steht in allen drei Modi. Jedes Album wird also zweimal beim Server erfragt. Soll die Regel für „beste Lieder“ sich ändern, oder soll ein Fehler beim Albumnamen gemeldet werden, muss man vier Stellen finden.
Vorschlag: Die Bibliothek im Player liefert die Hörgeschichte gleich mit den Alben und deren Liedern in der Reihenfolge „beste zuerst“, mit einem Grund für Alben, die fehlen oder nicht zu laden waren. Die drei Modi wählen dann nur noch aus.
Aufwand mittel. Risiko gering bis mittel: Die Hörgeschichte im Player hat Tests, Flur, Echolot und Bohrkern haben QML-Tests. Für das Zusammensetzen der Albumnamen in der Oberfläche gibt es keinen Test.
Beleg: `crates/ui/src/core.rs:653-667`, `crates/ui/qml/modes/Flur.qml:135-143`, `Flur.qml:147-154`, `Flur.qml:177-203`, `crates/ui/qml/modes/Echolot.qml:217-225`, `Echolot.qml:228-234`, `Echolot.qml:254-290`, `crates/ui/qml/modes/Bohrkern.qml:114`, `Bohrkern.qml:117-125`, `Bohrkern.qml:227`.

### 3. Der Ersatz der Oberfläche für die Modus-Tests wird von Hand nachgeführt und weicht schon ab
Die QML-Tests prüfen die Modi gegen einen nachgebauten Ersatz der Oberfläche (`FakeApp.qml`), nicht gegen die echte. Jeder Befehl der Oberfläche steht dort ein zweites Mal, von Hand geschrieben, und nichts prüft, ob beide übereinstimmen. Drei Befehle haben dort schon andere Eingaben als in der echten Oberfläche: Überblenden zu einem Lied, Springen im Lied und der Weg zwischen zwei Liedern. Es gibt dort einen Wert, den die echte Oberfläche nicht hat („beat“). Die Verbindung zur Haptik und der Zustand der Server fehlen dort. Dazu hält der Ersatz einen Schalter, der nur das Verhalten des alten Kerns nachspielt. Ruft ein Modus einen Befehl falsch auf, bestehen die Tests trotzdem. Jeder neue oder geänderte Befehl muss an zwei Stellen gleich gemacht werden.
Vorschlag: Eine kleine Prüfung in `tools/qml-test.sh` oder ein Rust-Test vergleicht die Befehle und Werte des Ersatzes mit denen in `app.rs`, Namen und Zahl der Eingaben. Danach werden die drei Abweichungen angeglichen und der alte Schalter entfernt.
Aufwand klein. Risiko gering.
Beleg: `crates/ui/qml/tests/FakeApp.qml:17`, `FakeApp.qml:32`, `FakeApp.qml:106-107`, `FakeApp.qml:112`, `crates/ui/src/app.rs:49`, `app.rs:61`, `app.rs:141`, `app.rs:158`, `app.rs:188-193`.

### 4. Die Rust-Datei der Oberfläche hat sechs Aufgaben und nähert sich der Grenze
`crates/ui/src/core.rs` hat 722 Zeilen, die Grenze liegt bei 800. Die Datei liest und speichert die Einstellungen, prüft die Server, öffnet den Player, verwaltet das Laden, nimmt die Befehle zum Abspielen an, beantwortet Fragen nach nahen Liedern, setzt die Hörgeschichte zusammen und liest die Szenen der Modi aus deren Text. Seit dem letzten Audit wurde sie in 12 von 95 Commits geändert, öfter als jede andere Rust-Datei. Das, was die Oberfläche an die Modi ausgibt, steht schon in einer eigenen Datei (`views.rs`). Das, was sie von den Modi annimmt, steht nicht in einer eigenen Datei. Wer eine Einstellung oder eine Eigenschaft der Szene hinzufügt, landet in dieser einen Datei und muss sie ganz überblicken.
Vorschlag: Einstellungen in eine eigene Datei neben `core/loads.rs`, das Lesen der Szenen in eine eigene Datei neben `views.rs`. Die Hörgeschichte geht mit Fund 2 in den Player.
Aufwand klein. Risiko gering: Die Oberfläche hat Tests für Einstellungen, Laden und Szenen (`crates/ui/src/core/tests.rs`).
Beleg: `crates/ui/src/core.rs:164-233`, `core.rs:355-420`, `core.rs:434-481`, `core.rs:483-537`, `core.rs:539-600`, `core.rs:653-667`, `core.rs:680-720`.

### Bestandsliste
Die Bestandsliste (`structure.baseline`) enthält keinen Eintrag, nur die zwei Ausnahmen für die Skizzen und die Kante-Kopie. Die Strukturprüfung meldet keinen Verstoß. Vier Dateien liegen aber nah an der Grenze von 800 Zeilen: Echolot (763), der Player-Kern (737), Sternbild (732) und die Rust-Datei der Oberfläche (722). Der Player-Kern ist schon in Teile mit eigenen Dateien aufgeteilt und hat seine Tests getrennt; er ist in Ordnung, wie er ist. Echolot wird mit Fund 2 kürzer, die Rust-Datei der Oberfläche mit Fund 4. Sternbild wird beim nächsten Wachsen so geteilt wie Echolot, das seine Teile für den leeren Zustand und die Zeitleiste schon in eigene Dateien gelegt hat.

## Seit dem letzten Audit
- **1. Jeder Modus baut Laden, leer und fehlgeschlagen selbst:** bis auf einen Rest behoben (PRs #59, #61). Jedes Laden bekommt eine Nummer und meldet einmal sein Ergebnis an den Modus, der es angefordert hat (`crates/ui/src/core/loads.rs`). Der gemeinsame Baustein `crates/ui/qml/LoadState.qml` zeigt die Zustände, und 29 von 31 Modi benutzen ihn. Offen sind Ein Satz und Hautmusik, jetzt Fund 1.
- **2. Einstellungen zweimal im Speicher:** behoben (PRs #58, #65). Oberfläche und Player teilen sich einen einzigen Wert, und jede Änderung geht ganz an den Player (`crates/ui/src/core.rs:108-109`, `core.rs:550-555`, `crates/player/src/lib.rs:310`).
- **3. Serverprüfung auf zwei Wegen:** behoben (PR #52). Die Verbindungen werden an einer Stelle gebaut, mit entfernten Leerzeichen am Rand (`crates/player/src/connect.rs:49-67`). Bibliothek, Oberfläche und Kommandozeile benutzen sie (`crates/player/src/source.rs:72-73`, `crates/klang/src/main.rs:89`).
- **4. Kalenderrechnung dreimal:** behoben (PR #53). Sie steht einmal in `crates/player/src/date.rs`, und Hörgeschichte, Oberfläche und Demo-Welt benutzen sie.
- **5. Zwei Wege für mehrere Lieder zugleich:** behoben (PR #55). Den Weg über „Stimmen“ gibt es nicht mehr, Wetter und Offene Fenster schicken eine Szene.
- **6. Liste der Modi an drei Stellen:** behoben (PR #56). Sie steht einmal in `crates/ui/qml/modes/modes.yaml`. Der Bau, das Fenster, `tools/perf.sh` und `tools/modes-check.sh` lesen sie (`crates/ui/build.rs:5`, `tools/perf.sh:17`, `tools/modes-check.sh:22`).
- **7. Nähe im Klangraum in Modi nachgerechnet:** bis auf einen Rest behoben (PRs #57, #66). Der Player liefert „die n nächsten Lieder“, auf Wunsch mit dem Tempo, und Schärfe benutzt das (`crates/ui/qml/modes/Schaerfe.qml:114`). Wetter wählt die Lieder in Hörweite weiter mit eigener Formel nur nach Stimmung und Energie (`crates/ui/qml/modes/Wetter.qml:109`, `Wetter.qml:179-183`). Das Tempo aus PR #66 erreicht es deshalb nicht. Der Rest ist klein und wird nicht als eigener Fund gezählt.
- **8. Kopien aus den kopuz-Repos:** vom Eigentümer anders entschieden (PR #63). klang führt Mischplaner, Takterkennung und Haptik als eigenen Code, ohne Verbindung zu kopuz. Der Fund wird nicht neu gemeldet.
- `ARCHITECTURE.md` hat die vier erledigten Abweichungen gestrichen. Übrig ist der Satz, die Nummern bezögen sich auf das Audit vom 30.11.2026 (`ARCHITECTURE.md:88`). Die zwei verbliebenen Abweichungen tragen aber keine Nummer mehr.
- Abgelehnte Funde: keine.
