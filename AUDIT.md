# Code-Audit klang, 27.12.2026, Stand 6bcc204

Drei Prüfer haben das Repo geteilt gelesen: einer die Oberfläche (`crates/ui`, `crates/wire`), einer die 3D-Bühne (`crates/buehne` und ihre Anbindung ans Fenster), einer alles Übrige. Der Overseer hat die Berichte zusammengeführt, doppelte Funde vereint und neu nummeriert.

## Urteil
klang ist wartbar, etwa so gut wie beim letzten Audit, obwohl das Repo seitdem stark gewachsen ist. Die Bausteine kennen nur, was sie kennen dürfen, und die Strukturprüfung meldet keinen Verstoß. Teuer wird es dort, wo die nächsten Vorhaben ansetzen: Milkdrop und Weltkugel brauchen eine Verbindung zum Fenster, die nicht nur den Zug kennt (Fund 1), jede neue Fähigkeit stößt an zwei volle Dateien (Funde 2 und 3), das Internetradio ist kein „Lied mit Datei“ (Fund 5), und die Zugfahrt fasst nur vier Welten (Fund 6). Die übrigen Funde sind Doppelungen.

## Kennzahlen
| | letztes Audit | jetzt |
|---|---|---|
| Quelldateien | 311 | 687 (Zählung der Strukturprüfung) |
| Einträge in der Bestandsliste | 0 | 0 |
| größte Datei (Zeilen) | 800 (`crates/ui/src/core/tests.rs`) | 800 (`crates/ui/src/app.rs`) |
| längste Funktion (Zeilen) | 76, dazu vier Zeichenblöcke bis 147 | 89 (`main`, `crates/ui/qml/shaders/garten-plant.frag:65`), in der Bühne 81 (`house`, `crates/buehne/shaders/city.wgsl:33`); in Rust 80 (`crates/buehne/src/pass/cloud.rs:328`) |

Shader misst die Strukturprüfung nicht, deshalb meldet sie die beiden nicht.

## Funde

### 1. Die Verbindung zwischen Engine und Fenster ist fest mit dem Zug verbaut
Behoben: #232
Das Bild-Element `TrainRide` erledigt zwei Aufgaben. Die eine braucht jedes 3D-Bild: die Grafikkarte von Qt (dem Baukasten der Oberfläche) übernehmen, das Bild ins Fenster legen, ruhen, wenn niemand hinsieht, und nach einem Ausfall der Karte neu beginnen. Die andere gehört nur dem Zug: Haltestellen, Bahnhofsschilder, Cover und die Welt des Lieds. Beide stehen in denselben Dateien und Funktionen. Auch die Engine-Seite baut immer eine Zugfahrt, und je Fenster gibt es nur einen Platz für eine Engine.

**Was es teurer macht:** Die Weltkugel braucht den allgemeinen Teil vollständig. Das Milkdrop-Element braucht mindestens den Qt-Teil. Ohne Trennung wird er kopiert, und jede Korrektur, etwa am Ruhen bei verdecktem Fenster, muss zwei- bis dreimal gemacht werden.

**Vorschlag:** Ein allgemeines Bild-Element und eine allgemeine Engine-Hülle übernehmen den gemeinsamen Teil. Der Zug liefert nur Szene, Blick und Bilder. `ARCHITECTURE.md` beschreibt die Trennung im selben PR.

**Aufwand:** mittel. **Risiko:** mittel. Für Ausfall und Neubeginn der Karte gibt es Tests. Der Test, der Ruhen und Weiterzeichnen im echten Fenster prüft, läuft nur auf Verlangen und muss vorher und nachher von Hand gestartet werden.

**Beleg:**
- Allgemeiner Teil in C++: `crates/ui/src/stage.cpp:56`, `stage.cpp:95-143`, `stage.cpp:227-280`; Zug-Teil: `stage.cpp:151-213`
- Rust: `crates/ui/src/stage.rs:224` (ein Platz), `stage.rs:307-308` (baut immer den Zug), `stage.rs:369-480` (Zeichnen kennt nur die Zugfahrt), `stage.rs:606`
- Eigenschaften des Elements: `crates/ui/src/stage.h:17-46`
- Test auf Verlangen: `crates/ui/src/stage_test.rs:1-6`

### 2. Die zentrale Datei der Oberfläche ist voll
Behoben: #226
Jeder Befehl und jeder Wert, den eine Seite benutzt, wird in `app.rs` eingetragen. Die Datei hat genau 800 Zeilen, die Grenze. Ein neuer Wert braucht dort mindestens vier Zeilen an vier Stellen: Beschreibung, Eintrag, Speicherplatz, Anfangswert. Die nächste Fähigkeit scheitert also an der Strukturprüfung.

**Was es teurer macht:** jede neue Seite, Liste oder Taste, die etwas Neues vom Dienst braucht. Seit dem 22.12. haben 20 Commits die Datei geändert. Sie stand schon mehrmals an der Grenze und wurde jedes Mal nur knapp darunter gebracht.

**Vorschlag:** Speicherplätze und Anfangswerte (rund 110 Zeilen) in eine eigene Datei `app/state.rs` verschieben. In `app.rs` bleibt die Liste dessen, was die Seiten benutzen dürfen. Wächst diese Liste weiter, ist die nächste Naht eine Trennung in „Bibliothek laden“ und „Abspielen“. Das wäre ein großer Umbau und ist jetzt nicht nötig.

**Aufwand:** klein bis mittel, fast nur Verschieben, aber mehr als 100 bewegte Zeilen. **Risiko:** gering, der Compiler findet jede vergessene Stelle. Der Test, der den Ersatz für Tests vergleicht, liest nur den Teil, der bleibt.

**Beleg:** `crates/ui/src/app.rs:619-729` (zu verschieben), `app.rs:23-115` (Werte), `app.rs:117-596` (Befehle), `crates/ui/src/fakeapp_test.rs:7`

### 3. Die Einstellungsdatei ist voll, und das sichere Speichern gibt es doppelt
Behoben: #225
`settings.rs` hat 798 von 800 erlaubten Zeilen. Darin stehen die Werte, das Laden und Speichern samt Schlüsselbund und gut 330 Zeilen Tests. Das sichere Schreiben (erst eine Zwischendatei, nur für den Eigentümer lesbar, dann umbenennen) ist im Dienst fast gleich noch einmal gebaut.

**Was es teurer macht:** Schon die nächste Einstellung mit drei Zeilen bricht die Strukturprüfung. Eine Verbesserung am sicheren Schreiben muss an zwei Stellen gemacht werden.

**Vorschlag:** Die Tests in `settings/tests.rs` und das Laden und Speichern in eine eigene Datei legen; der Dienst benutzt das Schreiben des Players mit.

**Aufwand:** klein. **Risiko:** gering, das Speichern ist gut getestet. Passwörter hängen daran, deshalb nur verschieben und nichts umschreiben.

**Beleg:** `crates/player/src/settings.rs:340-458` (Laden und Speichern), `:461-798` (Tests), `:440-459` neben `crates/daemon/src/note.rs:49-62`.

### 4. Eine falsch einsortierte Ladeart lädt still etwas anderes
Behoben: #228
Die Oberfläche bittet den Dienst um Daten, zum Beispiel Genres oder den Verlauf. Eine Stelle verteilt diese Bitten zuerst vollständig auf Gruppen. Fünf Helfer deuten sie danach noch einmal, mit einem „alles andere“ am Ende. Ein sechster gibt dann nur eine 0 zurück.

**Was es teurer macht:** Jede neue Ladeart, etwa „Radiosender suchen“. Wird sie einer Gruppe zugeordnet, aber im Helfer vergessen, lädt klang die Stationsliste oder die Genres. Weder der Compiler noch eine Meldung weist darauf hin.

**Vorschlag:** Jede Ladeart in `load()` direkt ihrer Funktion zuordnen und die sechs Helfer streichen; wird `load()` dafür zu lang, die Gruppen als eigene Typen führen, wie es bei Alben und Schreibaufträgen schon ist.

**Aufwand:** klein. **Risiko:** gering. Der Compiler prüft die Vollständigkeit, aber nur wenige Ladearten haben einen Test auf diesem Weg.

**Beleg:** `crates/daemon/src/service.rs:607-626` (Verteilung), „alles andere“ in `:567`, `:577`, `:586`, `:594`, `:602`, `:648`. Gutes Vorbild: `:628-642` und `:652-662`.

Die Leitung zum Fenster sortiert dieselben Gruppen ebenso, mit demselben „alles andere ist …“ am Ende (gemeldet vom Prüfer der Oberfläche): `crates/wire/src/message.rs:251-303`, Vorbild `message.rs:305-317`. Am besten beides zusammen beheben; dann ist der Aufwand mittel.

### 5. Alles Spielbare muss ein Lied mit Datei sein
Behoben: #231 (erster Schritt; der Sender kommt mit #202)
Der Player kennt nur Lieder aus der Bibliothek, die als Datei geladen werden. Der Klang eines Modus (Ambience) ist kein Lied und verkleidet sich deshalb als eines, mit einer erfundenen Kennung `ambience:…`. An sieben Stellen außerhalb seiner eigenen Datei fragt der Player darum: „Ist das wirklich ein Lied?“

**Was es teurer macht:** Livestreams. Ein Sender hat kein Ende, keine fertige Datei und kein Springen. Er gehört nicht in den Hörverlauf und nicht in die Warteschlange auf dem Server. Käme er auf demselben Weg, bräuchten alle diese Stellen eine zweite Ausnahme. Wer eine vergisst, meldet einen Sender als gehörtes Lied. Die Rechnung dafür ist bei Länge 0 sofort erfüllt (`crates/player/src/core/engine.rs:323`).

**Vorschlag:** Vor den Livestreams einen eigenen Typ „was spielt“ einführen (Lied, Ambience, später Sender), der an einer Stelle sagt, ob es zählt, endet und springen kann; die Ambience zieht als Erste um.

**Aufwand:** groß, in Schritten möglich: erst die Ambience ohne sichtbare Änderung umziehen, dann den Sender ergänzen. **Risiko:** mittel, denn es betrifft den Kern des Players. Er ist gut getestet, die Ambience hat eigene Tests in Player und Dienst.

**Beleg:** Verkleidung `crates/player/src/core/ambience.rs:17-48`; Ausnahmen `crates/player/src/core.rs:544`, `:735`, `:756`, `core/engine.rs:329`, `core/parts.rs:200`, `runner.rs:372`, dazu die Regel für die Einstellung in `core.rs:672-673`.

### 6. Die Zugfahrt fasst höchstens vier Welten, geplant sind zwölf
Behoben: #238
Wie stark jede Welt an einem Ort zu sehen ist, steht in einem Wert mit genau vier Plätzen. Drei sind belegt. Mit der fünften Welt bricht das Programm beim ersten Bild der Fahrt ab. Der Shader würde sie zusätzlich mit der vierten verwechseln.

Außerdem stehen Himmel, Spiegelung und Funken aller Welten zusammen in gemeinsamen Funktionen. Regen, Glut und Staub sind dort ineinander verrechnet. Eine Welt ohne eigenen Fall wird im Shader still wie das Schwarze Loch bewegt. Die Namen der Welten für die Sprachausgabe stehen ein weiteres Mal in der Oberfläche, nur nach Reihenfolge. Fehlt dort einer, bleibt er ohne Meldung leer, und der Wegweiser in `ARCHITECTURE.md` nennt diese Stelle nicht.

**Was es teurer macht:** jede der neun Welten. Wer eine hinzufügt, muss die Funken und den Himmel aller anderen mitlesen.

**Vorschlag:** Die Anteile werden eine Liste, die so lang ist wie die Zahl der Welten. Jede Welt bringt Bewegung, Himmel, Spiegelung und Funken in ihrer eigenen Datei mit, und die gemeinsame Datei ruft sie nur noch auf.

**Aufwand:** mittel. **Risiko:** gering bis mittel. Viele Tests laufen über alle Welten und würden den Abbruch zeigen. Ob das Bild gleich bleibt, zeigen Bilder vorher und nachher.

**Beleg:**
- Vier Plätze: `crates/buehne/src/ride/world.rs:22-26`, `crates/buehne/src/ride/track.rs:90`, `track.rs:603`, `track.rs:624`, `crates/buehne/src/ride/mod.rs:235`, `mod.rs:251`
- Im Shader: `crates/buehne/shaders/ride.wgsl:25`, `ride.wgsl:62`, `ride.wgsl:93-97`
- Vermischte Welten: `ride.wgsl:307-310`, `ride.wgsl:316-320`, `ride.wgsl:334-356`
- Namen: `crates/ui/qml/modes/LinieRide.qml:45-49`; Wegweiser: `ARCHITECTURE.md:115`

### 7. Die Leiste über den Modi hat ihre Tasten wieder selbst aufgeschrieben
Behoben: #227
Seit dem letzten Audit gibt es eine Liste aller Tasten (Fund 8, behoben). Der Player liest seine Tasten daraus. Die einen Tag später gebaute Leiste über den Modi tut es nicht: Nächstes Lied, voriges Lied, lauter, leiser und Einstellungen stehen dort noch einmal fest, die Einstellungen zusätzlich im Text des Knopfs.

**Was es teurer macht:** Wer eine Taste umlegt, ändert die Liste und den Player. Im Modus gilt weiter die alte Taste, ohne Meldung.

**Vorschlag:** Die Leiste liest diese fünf Tasten und den Knopftext aus `commands.js`, wie der Player.

**Aufwand:** klein. **Risiko:** gering. Leiste und Befehlssuche haben Tests. Für diese fünf Tasten in der Leiste habe ich keinen gefunden; einer gehört dazu.

**Beleg:** `crates/ui/qml/ModeBar.qml:155-158`, `ModeBar.qml:161`, `ModeBar.qml:362`; Liste `crates/ui/qml/commands.js:17-25`; Vorbild `crates/ui/qml/PlayerPage.qml:111-115`

### 8. Das Laden ist im Dienst nur halb nach Themen geordnet
Behoben: #236
Alben, Wiedergabelisten, Stationen und „Später hören“ haben eigene Dateien. 14 weitere Ladefunktionen stehen noch in der Hauptdatei des Dienstes, darunter welche für einzelne Alben und Wiedergabelisten.

**Was es teurer macht:** Neue Listen. Wer etwas zu Alben oder Wiedergabelisten sucht, muss in zwei Dateien schauen. Die Hauptdatei hat 762 Zeilen, also noch Platz für etwa zwei Ladearten.

**Vorschlag:** Die 14 Funktionen in die vorhandenen Themendateien verschieben, für Suche und Verlauf je eine neue anlegen.

**Aufwand:** klein. **Risiko:** sehr gering, es wird nur verschoben. Passt gut zusammen mit Fund 4.

**Beleg:** `crates/daemon/src/core.rs:528-640`, zum Beispiel `load_album` (`:567`) neben `core/albums.rs:9-35` und `load_playlist` (`:617`) neben `core/playlists.rs:47`.

### 9. Stadt und Bergwerk haben gleiche Bausteine je selbst gebaut
Behoben: #240
Beide Welten lassen bei einem Basston jede zweite Laterne aufleuchten und beim nächsten Schlag die anderen. Beide rechnen aus, wo ein Ding auf der sich wiederholenden Strecke steht und wie weit es auf dem kürzeren Weg vom Zug entfernt ist. Jede tut das mit eigenem Code. Auch die weiche Blende zwischen zwei Werten gibt es dreimal, obwohl eine gemeinsame Funktion vorhanden ist.

**Was es teurer macht:** Neun neue Welten werden von einer dieser beiden abgeschaut. Der Wechsel der Laternen sorgt auch dafür, dass das Bild nicht blitzt. Eine Korrektur daran müsste dann in jeder Welt einzeln gemacht werden.

**Vorschlag:** „Wer ist bei diesem Schlag dran“, „Ort auf der Strecke“ und „kürzester Abstand“ kommen als Hilfen zu der vorhandenen Beschreibung, wo der Zug gerade ist. Alle Welten benutzen sie und die eine weiche Blende.

**Aufwand:** klein. **Risiko:** gering. Tests prüfen für beide Welten, dass Lampen nicht springen, und für alle Welten, dass das Bild nicht blitzt.

**Beleg:**
- Wechsel: `crates/buehne/src/ride/city.rs:61-63`, `crates/buehne/src/ride/mine.rs:69-75`, `mine.rs:119-121`
- Ort und Abstand: `city.rs:105-106`, `mine.rs:96`, `mine.rs:131-132`
- Weiche Blende: `crates/buehne/src/light.rs:64-67`, `crates/buehne/src/ride/track.rs:147-150`, `mine.rs:190-195`
- Zielort: `crates/buehne/src/ride/world.rs:61-84`

### 10. Maße und Nummern stehen im Programm und im Shader doppelt, von Hand gleich gehalten
Behoben: #241
Länge einer Welt, Breite der Übergänge, Lage von Wand und Tasse, Größe der Schilder, Fahrspuren und Tempo der Autos sowie die Nummern aller Oberflächen stehen je einmal in Rust und einmal im Shader. Oft verbindet sie nur ein Kommentar wie „As in“. Kein Übersetzer bemerkt, wenn eine Seite geändert wird und die andere nicht. Dann fahren zum Beispiel die Spiegelungen auf der Straße neben den Autos.

Für das Wasser ist das schon besser gelöst: Dort schreibt das Programm die Werte selbst in den Shader.

**Was es teurer macht:** jede neue Welt mit eigenen Oberflächen und jede Änderung an Wagen, Bahnsteig oder Strecke.

**Vorschlag:** Die Zugfahrt schreibt ihre Maße und Nummern nach dem Vorbild des Wassers als feste Werte in den Shader. Dort steht dann der Name statt der Zahl.

**Aufwand:** klein bis mittel. **Risiko:** gering, denn die Werte bleiben gleich, also auch das Bild.

**Beleg:**
- Länge und Übergang: `crates/buehne/src/ride/world.rs:41` und `crates/buehne/src/ride/track.rs:26`, dagegen `crates/buehne/shaders/ride.wgsl:12`, `ride.wgsl:17`
- Umlauf von Weg und Zeit: `crates/buehne/src/ride/mod.rs:36-37`, dagegen `crates/buehne/shaders/round.wgsl:5-6`
- Wand und Tasse: `crates/buehne/src/ride/carriage.rs:39`, `crates/buehne/src/ride/carriage/table.rs:20`, dagegen `ride.wgsl:14-16`
- Schild: `crates/buehne/src/ride/platform.rs:19`, dagegen `ride.wgsl:195`
- Autos: `crates/buehne/src/ride/city.rs:81-99`, dagegen `crates/buehne/shaders/city.wgsl:193-207`
- Oberflächen: `crates/buehne/src/ride/build.rs:57-78`, dagegen `ride.wgsl:198-229`
- Vorbild: `crates/buehne/src/pass/water.rs:51`

### 11. Kleine Rechenhilfen baut fast jeder Modus selbst, die Zeitanzeige inzwischen sechsmal
Behoben: #233
Das letzte Audit nannte fünf Fassungen der Zeitanzeige „4:08“ und warnte, der nächste Modus baue die sechste. Das ist mit Block geschehen. Nur die Fassung des Players kennt Stunden: Ein Stück von 75 Minuten heißt im Player „1:15:00“, in Deck „75:00“. Die Fassungen runden auch verschieden.

Ebenso mehrfach vorhanden sind:
- einen Wert in Grenzen halten: elfmal in Modi, dazu schon als gemeinsame Funktion in `visual.js:15` und `eq.js:54`; beim Beheben eine davon benutzen
- zwei Farben mischen: viermal in Modi, dazu einmal bei den Liedtexten
- ein Lied nach Kennung finden: viermal, dazu einmal in der gemeinsamen Grundseite
- das Lied unter dem Mauszeiger finden: viermal
- aus einer Kennung eine feste Farbe machen: zweimal

**Was es teurer macht:** Jede Änderung an der Zeitanzeige betrifft sechs Dateien. Wer einen Modus schreibt, findet das Vorbild nicht oder keines und kopiert.

**Vorschlag:** Eine Datei `time.js` für die Zeitanzeige und eine kleine Datei für Grenzen, Farbmischung und Suche, neben dem vorhandenen `labels.js`.

**Aufwand:** mittel, viele kleine Stellen; die Zeitanzeige allein ist klein. **Risiko:** gering. Die Anzeige einiger Modi ändert sich in Randfällen (Rundung, Stunden), das muss der PR nennen. Für die Zeitanzeige der Modi habe ich keinen Test gefunden; der käme zuerst.

**Beleg** (unter `crates/ui/qml/`):
- Zeitanzeige: `comingqueue.js:90`, `modes/BlockBoard.qml:34`, `modes/Deck.qml:89`, `modes/DieEine.qml:120`, `modes/Fahrzeit.qml:183`, `modes/Webstuhl.qml:227`
- Grenzen: `modes/Bonsai.qml:83`, `modes/Bildhoeren.qml:66`, `Dirigent.qml:91`, `Echolot.qml:128`, `Flur.qml:92`, `Haut.qml:74`, `Schaerfe.qml:79`, `Sternbild.qml:115`, `Tusche.qml:89`, `Warp.qml:111`, `Wetter.qml:106`
- Farben mischen: `modes/Echolot.qml:130`, `Garten.qml:90`, `Treppenhaus.qml:79`, `Wetter.qml:108`, `LyricsView.qml:62`
- Lied nach Kennung: `modes/Bruecke.qml:130`, `Echolot.qml:134`, `Tusche.qml:91`, `Warp.qml:140`, `ModePage.qml:66`
- Lied unter dem Zeiger: `modes/Bruecke.qml:117`, `Klangkarte.qml:373`, `Puls.qml:194`, `Wetter.qml:273`
- Farbe aus Kennung: `modes/Schaerfe.qml:94`, `Webstuhl.qml:76`

### 12. Taktanalysen werden zweimal fast gleich gebaut und abgelegt
Behoben: #230
klang analysiert den Takt eines ganzen Liedes und den Takt an Anfang und Ende für Übergänge. Beide Wege haben eigene Fassungen von drei Dingen: dem Ergebnis („Takt gefunden“ oder „nicht vertrauenswürdig, weil …“), der Vorbereitung und dem Ablegen auf der Platte. Die Wellenform legt ihre Werte auf eine dritte Art ab.

**Was es teurer macht:** Änderungen an der Ablage, etwa eine Versionsnummer, damit alte Ergebnisse nach einer besseren Analyse verfallen. Sie wären an drei Stellen nötig. Vergisst man eine, benutzt klang dort weiter alte Werte.

**Vorschlag:** Eine kleine gemeinsame Ablage „ein Ergebnis je Lied“ und ein gemeinsamer Ergebnistyp für beide Taktanalysen.

**Aufwand:** klein bis mittel. **Risiko:** gering. Raster und Wellenform haben Tests für Schreiben und Lesen. Für die Ablage der Übergänge fehlt ein solcher Test; er sollte zuerst kommen. Dateinamen und Format bleiben gleich.

**Beleg:** `crates/player/src/grid.rs:14-68`, `crates/player/src/mixer.rs:126-132`, `:181-207`, `:261-276`, `crates/player/src/waveform.rs:12-30`.

### 13. Der Kopfhörer-Hinweis wird in zehn Modi einzeln gezeichnet
Behoben: #229
Den Text liefert seit dem letzten Audit die gemeinsame Grundseite (Fund 5, behoben). Das Feld, das ihn zeigt, hat jeder der zehn Modi noch selbst: in fünf wortgleich, in zweien als dieselbe größere Fläche, in drei leicht abweichend.

**Was es teurer macht:** Soll der Hinweis anders aussehen, einen Knopf zu den Einstellungen bekommen oder sich wegklicken lassen, sind zehn Dateien zu ändern.

**Vorschlag:** Ein kleiner Baustein `EarsHint.qml` neben der Grundseite. Der Modus bestimmt nur noch den Platz.

**Aufwand:** klein. **Risiko:** gering. Alle zehn Modi werden in Tests geladen, das Feld selbst prüft keiner; dazu Bildschirmfotos.

**Beleg** (unter `crates/ui/qml/modes/`):
- wortgleich: `Echolot.qml:716`, `Flur.qml:461`, `Ouija.qml:571`, `Schaerfe.qml:441`, `Warp.qml:568`
- größere Fläche: `Dirigent.qml:242-257`, `Lauschen.qml:245-260`
- abweichend: `Klangkarte.qml:415`, `Pendel.qml:310`, `Treppenhaus.qml:369`

### 14. Dasselbe Rauschen steht in 16 Grafikprogrammen
Behoben: #235
Feuer, Wasser, Stein, Himmel und Regen werden von kleinen Programmen auf der Grafikkarte gezeichnet. Sie brauchen ein Zufallsmuster. Die Formel dafür steht wortgleich in 16 Dateien, ihr Zufallskern in 22.

**Was es teurer macht:** Zeigt das Muster auf einer Grafikkarte Streifen oder soll es schneller werden, sind 16 bis 22 Dateien zu ändern. Jedes neue Bild kopiert den Block noch einmal, zuletzt bei Block und Linie.

**Vorschlag:** Eine gemeinsame Datei `noise.glsl`, die die anderen einbinden. Qts Übersetzer enthält eine Unterstützung für solche Einbindungen; ob sie im Build ohne weitere Einstellung greift, ist vor dem Umbau an einer Datei zu prüfen.

**Aufwand:** klein bis mittel. **Risiko:** gering bei unveränderter Formel. Ein Fehler beim Übersetzen bricht den Build; dazu Bildschirmfotos vorher und nachher.

**Beleg** (unter `crates/ui/qml/shaders/`):
- Rauschen und Kern: `bohrkern-rock.frag:29`, `bruecke-stone.frag:25`, `bruecke-water.frag:25`, `dieeine-vinyl.frag:30`, `fenster-house.frag:33`, `fenster-night.frag:24`, `fenster-rain.frag:21`, `fenster-spill.frag:21`, `feuer-flame.frag:28`, `feuer-log.frag:23`, `garten-ground.frag:19`, `puff.frag:20`, `puls-field.frag:34`, `puls-heart.frag:25`, `satz-field.frag:28`, `sky.frag:23`
- nur der Kern: `block-sky.frag:21`, `block-wall.frag:18`, `dieeine-cover.frag:17`, `fenster-lamp.frag:17`, `feuer-glow.frag:28`, `linie-land.frag:29`
- Build: `crates/ui/build.rs:77-123`

### 15. Die größte Datei der Engine baut Zeichenprogramme und leitet zugleich alle Zeichenschritte
Behoben: #237
`solid.rs` legt fest, wie feste Dinge und Figuren gezeichnet werden. Dieselbe Datei ruft auch Wolken, Wasser, Land und Schwärme an der richtigen Stelle auf. Jede dieser vier Arten ist dort in mehreren Funktionen eingetragen: anlegen, Qualität wechseln, vorbereiten, zeichnen, freigeben. Der Wegweiser in `ARCHITECTURE.md` nennt die Datei für eine neue Art von Ding nicht.

**Was es teurer macht:** jede neue Art, die eine Welt oder die Weltkugel braucht. Bis zur Grenze von 800 Zeilen sind noch 61 frei.

**Vorschlag:** Die Zeichenprogramme für Dinge und Figuren ziehen unverändert in eine eigene Datei, die Leitung bleibt. Der Wegweiser nennt sie.

**Aufwand:** mittel, fast nur Verschieben, aber mehr als 100 bewegte Zeilen. **Risiko:** gering. Dinge, Figuren, Wasser, Wolken, Land und Schwärme haben Bildtests.

**Beleg:** Zeichenprogramme `crates/buehne/src/pass/solid.rs:24-42`, `solid.rs:99-309`; Leitung `solid.rs:343-739`; Wegweiser `ARCHITECTURE.md:118`

### 16. Jeder Test baut und löscht seinen Ordner selbst
Behoben: #242
Das stand in der letzten `AUDIT.md` unter „Kleineres“ und nicht zur Wahl. Es gilt weiter und ist gewachsen: Player, Dienst und Engine haben jetzt 55 solche Stellen in 40 Dateien, Oberfläche und Leitung weitere 8. Beim letzten Mal waren es zusammen 32.

**Was es teurer macht:** Änderungen am Ort der Testdateien. Wo erst am Ende aufgeräumt wird, bleibt der Ordner nach einem Fehlschlag liegen.

**Vorschlag:** Ein gemeinsamer Helfer legt den Ordner an und räumt ihn auch nach einem Fehlschlag weg.

**Aufwand:** mittel wegen der vielen Stellen, aber in Schritten möglich. **Risiko:** sehr gering, nur Tests ändern sich.

**Beleg:** zum Beispiel `crates/player/src/grid.rs:74-88`, `crates/player/src/waveform.rs:38-45`, `crates/player/src/settings.rs:466`; alle Stellen findet die Suche nach `env::temp_dir`.

### 17. Vier Beispielprogramme enthalten denselben Ablauf
Behoben: #234
Die Programme, die Wolken, Wasser, Schwärme und Land als Bilder ausgeben und ihre Kosten messen, haben denselben Ablauf: Lied abspielen, Bilder machen, Bögen speichern, Aufruf lesen. Bei Wolken und Wasser sind 202 von 217 Zeilen gleich. Eine gemeinsame Datei gibt es schon, sie enthält aber nur einen kleinen Teil davon.

**Was es teurer macht:** Jede Änderung an der Bedienung der Engine muss in allen vier Programmen nachgezogen werden. Das nächste Beispiel wird die fünfte Kopie.

**Vorschlag:** Der gemeinsame Ablauf zieht in die vorhandene Datei. Jedes Beispiel nennt nur noch seine Szenen und die Zeiten, die es ausgibt.

**Aufwand:** mittel. **Risiko:** sehr gering, der Player ist nicht betroffen.

**Beleg:** `crates/buehne/examples/clouds.rs:36-217`, `water.rs:36-217`, `swarm.rs:38-205`, `land.rs:39-309`; gemeinsame Datei `crates/buehne/examples/shared/small.rs`

### Kleineres
- **Drei Werte, die niemand liest:** `crates/ui/qml/modes/Feuer.qml:32`, `Feuer.qml:59`, `crates/ui/qml/modes/Fenster.qml:33`. Einfach streichen.
- **„Ist der Player da?“ steht zweimal gleich** in den Einstellungen: `crates/ui/qml/OutputRow.qml:38-39`, `crates/ui/qml/ExclusiveRow.qml:30-31`.
- **Ein Kommentar ist veraltet:** Herzen gibt es auch für Künstler, `crates/ui/src/app.rs:368` nennt nur Lied und Album.
- **Datum lesen, wieder doppelt:** Der Dienst zerlegt ein Datum selbst, obwohl der Player das schon kann (`crates/daemon/src/views.rs:534-539`, `crates/player/src/date.rs:33-43`).
- **Irreführende Meldung:** Ist die Liste „Später hören“ nicht lesbar, steht im Protokoll „queue … not readable“ (`crates/player/src/keep.rs:131`, `:138`).
- **Zufallsformel dreimal:** `crates/player/src/core/queue.rs:431-440`, `crates/player/src/chooser.rs:239-246`, `crates/player/src/demo/past.rs:58-65`.

### Vorrat in der Bühne
Rund ein Drittel der Engine (etwa 8.500 von 23.900 Zeilen) benutzt der Player heute nicht: Wolken, Wasser, Land, Schwärme, Figuren, Szenenwechsel, Greifen mit Maus und Hand. Sie sind Vorrat für Welten, Weltkugel und VR. Was davon am Ende keiner braucht, sollte wieder gehen.

### Vor den kommenden Änderungen beachten
- **Radio Browser:** Ein eigener Client passt in den Aufbau. Die Anbindung an `klang-http` und die Übersetzung der Fehler stehen heute in beiden Clients ähnlich (`crates/navidrome/src/http.rs:27-56`, `error.rs:71-79`; `crates/audiomuse/src/http.rs:34-60`, `error.rs:51-59`). Bei zweien ist das in Ordnung, weil sie verschieden senden. Beim dritten lohnt es sich, den gemeinsamen Teil herauszuziehen.
- **`ARCHITECTURE.md:91`** erlaubt `klang-http` nur den „zwei Server-Clients“. Der PR für Radio Browser muss den Satz ändern.
- **Namen:** „radio“ heißt im Code schon „ähnliche Lieder“, „station“ ein Ausschnitt der Bibliothek. Internetradio braucht von Anfang an ein anderes Wort.

### Dateien nahe der Grenze
Kein Eintrag in der Bestandsliste, nur die Ausnahmen für die Skizzen und die Kante-Kopie.

**Oberfläche**
- `crates/ui/src/app.rs` (800): Fund 2.
- `crates/ui/qml/modes/Sternbild.qml` (741): in Ordnung, die Zeichenschritte sind jetzt getrennt. Beim nächsten Wachsen das Zeichenfeld in eine eigene Datei legen, wie bei Echolot und Block.
- `crates/ui/qml/modes/Echolot.qml` (728): in Ordnung.
- `crates/ui/qml/modes/Theke.qml` (709): in Ordnung, Gespräch und Worte liegen schon in eigenen Dateien. Nächste Naht: „ruhiger / mehr Druck“ (`Theke.qml:247-320`).
- `crates/ui/src/stage.rs` (668), `crates/ui/qml/modes/Deck.qml` (666), `crates/ui/qml/tests/tst_player.qml` (662), `crates/ui/qml/modes/Bonsai.qml` (660): kein Handlungsbedarf.
- `crates/ui/qml/SettingsPage.qml` (621): in Ordnung, eine flache Liste von Zeilen. Wächst sie weiter, wird jede Karte eine eigene Datei.
- `crates/ui/build.rs` (291): Jede QML-Datei wird von Hand eingetragen, deshalb haben 30 Commits seit dem 22.12. die Datei geändert. Ein Test meldet vergessene Einträge, daher kein Fund.

**Bühne**
- `crates/buehne/src/pass/solid.rs` (739): wird mit Fund 15 kürzer.
- `crates/buehne/tests/xr.rs` (698), `tests/pictures.rs` (688), `tests/cloud.rs` (678), `tests/water.rs` (671): Tests, beim nächsten Wachsen nach Thema teilen.
- `crates/buehne/examples/land/scenes.rs` (668), `examples/water/scenes.rs` (653): in Ordnung, Beschreibungen einzelner Beispielbilder.
- `crates/ui/src/stage.rs` (668): wird mit Fund 1 geteilt.
- `crates/buehne/src/model/load.rs` (654) und `crates/buehne/src/ride/track.rs` (640): in Ordnung, je eine Aufgabe.

An der Grenze von 80 Zeilen je Funktion: `house` in `city.wgsl` (81), `Clouds::new` (80), `rails` in `mine.rs` (78), `pipeline` in `solid.rs` (77) und `Stage::lay` in `stage.rs` (76). `rails` baut Schienen und Loren in einem und lässt sich dort teilen.

**Player, Dienst, Engine**

| Datei | Zeilen | Einschätzung |
|---|---|---|
| `crates/player/src/settings.rs` | 798 | Fund 3 |
| `crates/daemon/src/core/tests.rs` | 798 | Beim nächsten Test teilen; der Ordner `core/tests/` ist schon da. |
| `crates/player/src/core/tests.rs` | 796 | Ebenso, neue Tests in `core/tests/`. |
| `crates/player/src/core.rs` | 774 | Vor den Livestreams entlasten (Fund 5). |
| `crates/navidrome/src/tests.rs` | 774 | Beim nächsten Wachsen nach Thema teilen. |
| `crates/engine/src/behaviour.rs` | 768 | Testdatei, ebenso. |
| `crates/daemon/src/core.rs` | 762 | Wird mit Fund 8 kürzer. |
| `crates/engine/src/deck.rs` | 733 | Rund 200 Zeilen sind Tests (ab `:532`); bei Bedarf auslagern. |

## Entscheidung
Der Eigentümer hat am 27.12.2026 alle 17 Funde zum Beheben gewählt, und zwar bevor neue Funktionen begonnen werden. „Kleineres“ stand nicht zur Wahl.

## Sicherheit
Entfällt: klang nimmt keine Verbindungen von anderen Geräten an. Es verbindet sich selbst mit den Servern, und Fenster und Dienst sprechen über einen Unix-Socket auf demselben Rechner.

## Seit dem letzten Audit
Das letzte Audit (22.12.2026) hatte zehn Funde und einen Fehler. Alle elf sind behoben:

| Fund damals | PR | Stand am Code |
|---|---|---|
| 1 Sichere Dateinamen | #123 | gemergt, nicht neu geprüft |
| 2 Auswahlwörter | #132 | hält: Fenster `crates/wire/src/word.rs`, Dienst nimmt die feste Auswahl an (`crates/daemon/src/core/sleep.rs:13`, `repeat.rs:11`) |
| 3 Was als Nächstes kommt | #126 | gemergt, nicht neu geprüft |
| 4 Neue Art zu laden | #134 | hält; ein Rest ist Fund 4 oben |
| 5 Kopfhörer-Hinweis, Lautheit | #129 | hält für Text und Rechnung (`crates/ui/qml/ModePage.qml:78-98`); das Zeichnen ist Fund 13 oben |
| 6 „Kein Server eingerichtet“ | #128 | gemergt, nicht neu geprüft |
| 7 Audiodatei durchlesen | #125 | gemergt, nicht neu geprüft |
| 8 Tasten in einer Liste | #127 | hält im Player, nicht in der neuen Leiste (Fund 7 oben) |
| 9 Zwei Serververbindungen | #131 | gemergt, nicht neu geprüft |
| 10 Songtitel, lange Zeichenblöcke | #130 | hält: kein Block über 79 Zeilen |
| Fehler: Herz in der Playlist | #124 | gemergt, nicht neu geprüft |

Vom damaligen „Kleineres“:
- **Zeitanzeige:** jetzt sechs statt fünf Fassungen (Fund 11 oben). Die drei ungenutzten Werte stehen noch da.
- **Testordner:** 63 statt 32 Stellen (Fund 16 oben).
- **Kalenderrechnen nur an einer Stelle:** gilt nicht mehr ganz, siehe „Kleineres“.
- **Wetter rechnet Nähe selbst:** offen, unverändert klein (`crates/ui/qml/modes/Wetter.qml:112`, `:176-197`).
- **Nummern in `ARCHITECTURE.md`:** offen. Zeile 126 verweist auf das Audit vom 30.11.2026, die Abweichungen darunter tragen keine Nummer.

**Abgelehnte Funde:** keine. Die Kopien aus kopuz sind nicht gemeldet, weil der Eigentümer das in #63 entschieden hat.
