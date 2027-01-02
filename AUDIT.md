# Code-Audit klang, 02.01.2027, Stand e3bba047

Vor dem Release 0.2 geprüft: nur, was seit dem letzten Bericht (01.01.2027, b9e4ae31) dazukam. Der letzte Bericht steht darunter; seine offenen Funde gelten weiter.

Sicherheit: geprüft am 02.01.2027.

## Teil C: Änderungen bis 0.2

### Urteil
Der Zuwachs ist wartbar, und der Stand ist etwas besser als am 01.01.2027. Die drei Funde, die vor 0.2 behoben werden sollten, sind behoben, und mehrere volle Dateien sind geschrumpft. Teurer geworden sind zwei Bereiche: „Weiter“ hat viele Sonderfälle bekommen, und die Regeln der Kopfhörerkurve stehen an mehreren Stellen.

### Kennzahlen
| | letztes Audit | jetzt |
|---|---|---|
| Quelldateien | 1134 | 1168 |
| Verstöße gegen die Strukturprüfung | 0 | 0 |
| Einträge in der Bestandsliste | 0 | 0 |
| größte Datei (Zeilen) | 800 (`app.rs`) | 800 (dieselbe) |
| längste Funktion (Zeilen) | 79 (ohne 3D-Engine) | 80 (`new`, `crates/buehne/src/pass/cloud.rs:328`) |
| `core.rs` / `settings.rs` im Player | 799 / 791 | 779 / 739 |
| Seite „Jetzt“ (`NowTab.qml`) | 776 | 747 |

### Was sich mit 0.2 festlegt
- **`settings.yaml`:** Dateien aus 0.1 werden gelesen. Beim Crossfeed ändert sich der Klang (Fund 1).
- **`eq-device.yaml`, `window.conf`, `history.yaml`:** in Ordnung.
- **Nachrichten (Fassung 2):** Der Wortlaut aller Nachrichten ist festgehalten.
- **Update:** Ein Dienst 0.1 macht einem Fenster 0.2 Platz. Ein Fenster 0.1 sagt, dass der Dienst neuer ist.

### Funde

#### 1. Crossfeed wirkt nach dem Update nur noch bei „Kopfhörer“
In 0.1 wirkte er immer. Jetzt gehört er zu den Kopfhörern, voreingestellt sind Lautsprecher.

**Entschieden (02.01.2027):** kommt in die Versionshinweise von 0.2. Nicht still umstellen, das schaltete auch das räumliche Hören ein.
**Beleg:** `crates/dsp/src/settings.rs:138`; `crates/dsp/src/chain.rs:68`; `crates/ui/qml/HeadphoneCard.qml:60`

#### 2. „Klang je Gerät“ heißt in den Dateien „eq“
`eq-per-device`, `device-eqs` und `eq-device.yaml` merken sich Equalizer, Vorverstärkung und Kopfhörerkurve.

**Entschieden (02.01.2027):** Die Namen bleiben. Alles drei ist Entzerrung; erst ein Wert anderer Art machte sie falsch.
**Beleg:** `crates/player/src/settings.rs:85-99`, `:144`; `crates/player/src/keep.rs:52`

#### 3. „Weiter“ besteht aus vielen Sonderfällen in einer Datei
`beat.rs` (495 Zeilen) mischt im Takt, blendet kurz über und beschleunigt einen laufenden Übergang. Wie der nächste Song kommt, verteilt sich auf mehrere Merker.

**Was es teurer macht:** jede weitere Regel für „Weiter“. **Vorschlag:** Überblenden und Beschleunigen in eine eigene Datei, die Art des Wechsels als ein Wert. **Aufwand:** mittel. **Risiko:** gering bis mittel, es gibt viele Tests.
**Beleg:** `crates/player/src/core/beat.rs:64-78`, `:292`, `:405`; `crates/player/src/core.rs:353`, `:393`; `crates/player/src/core/order.rs:395`

#### 4. Wann die Kopfhörerkurve gilt und wie laut sie wird, steht mehrfach
Ob sie zu hören ist, entscheiden Klangkette, Einstellungsseite und Klangweg je selbst. Ihren höchsten Punkt berechnen drei Stellen.

**Was es teurer macht:** jede Änderung an der Kurve; Anzeige und Klang können auseinanderlaufen. **Vorschlag:** Der Dienst nennt dem Fenster „zu hören“ und „übersteuert“ fertig. **Aufwand:** klein bis mittel. **Risiko:** gering.
**Beleg:** `crates/dsp/src/settings.rs:146`; `crates/dsp/src/makeup.rs:170`; `crates/ui/qml/EqEditor.qml:48`, `eq.js:145`, `soundpath.js:137`, `SettingsPage.qml` (`under`)

#### 5. Die Reihenfolge der Einstellungskarten wird doppelt gepflegt
Sie steht in einer Liste je Spaltenzahl und noch einmal in der Lage jeder Karte.

**Was es teurer macht:** jede neue oder verschobene Karte. **Vorschlag:** Die Lage aus der Liste berechnen. **Aufwand:** klein. **Risiko:** gering.
**Beleg:** `crates/ui/qml/SettingsPage.qml:184-187`, `:373`, `:444`, `:551`, `:561`, `:608`, `:664`, `:684`, `:694`, `:704`

#### 6. Eine Übersetzung für Zwischenstände, die nie veröffentlicht wurden
klang liest noch Dateien, in denen ein Kopfhörerprofil im Equalizer stand.

**Vorschlag:** entfernen, sobald die Datei des Eigentümers einmal neu gespeichert wurde. Das Lesen von `eq-device` aus `settings.yaml` bleibt. **Aufwand:** klein. **Risiko:** gering.
**Beleg:** `crates/player/src/settings/old.rs`; `crates/player/src/settings/file.rs:29-40`

### Seit dem letzten Audit
- **Behoben:** Teil A Fund 2 (#397), Teil B Funde 1 und 2 (#401), Teil B Fund 7 (#393).
- **Besser:** Teil A Fund 7, Teil B Fund 4.
- **Gewachsen:** Teil A Fund 6 (`HeadphoneCurve.qml`), Teil A Fund 10 und Teil B Fund 3 (vier weitere Sätze, `crates/daemon/src/core/way.rs:23`, `:85`).

**Grenzen:** keine Tests ausgeführt, keinen echten Wechsel von 0.1 auf 0.2 durchgespielt; Takterkennung und neue Testdateien nur überflogen.

## Bericht vom 01.01.2027, Stand b9e4ae31

Zwei Prüfer haben das Repo geteilt gelesen: einer Oberfläche, Dienst und Werkzeuge, einer Player, Engine und Server-Bausteine. Der geprüfte Stand ist `main` samt den Zweigen für 0.2 (Headtracking, „Kopfhörer“, Halbton). Fundnummern gelten je Teil.

**Vor 0.2 behoben werden** (Auswahl des Eigentümers, 01.01.2027): Teil A Fund 2, Teil B Funde 1 und 2, dazu die veralteten Stellen der Doku (samt Teil B Fund 7). Das Übrige ist innerer Aufbau und kann warten.

Sicherheit: geprüft am 01.01.2027.

## Teil A: Oberfläche, Dienst, Werkzeuge

### Urteil
Der Teil ist wartbar, aber etwas schlechter als am 30.12.2026. Die neuen Fähigkeiten sitzen an den richtigen Stellen, und was sich mit 0.2 festlegt, ist weitgehend abgesichert. Die zwei vollsten Dateien der Oberfläche sind aber weiter gewachsen, und von den alten Funden dieses Teils ist nur einer größtenteils erledigt.

### Kennzahlen
| | letztes Audit | jetzt |
|---|---|---|
| Quelldateien (ganzes Repo) | 909 | 1134 |
| Verstöße gegen die Strukturprüfung | nicht genannt | 0 (vorgegeben, nicht selbst gemessen) |
| Einträge in der Bestandsliste | 0 | 0 |
| größte Programmdatei dieses Teils | 782 Zeilen (`app.rs`) | 800 Zeilen (`app.rs`) |
| Seite „Jetzt“ (`NowTab.qml`) | 745 Zeilen | 776 Zeilen |
| längste Rust-Funktion dieses Teils | nicht einzeln genannt | 76 Zeilen (`lead`, `stage/milk.rs:370`) |
| längstes Grafikprogramm (ganzes Repo) | 89 Zeilen (`garten-plant.frag`) | 89 Zeilen (dasselbe) |

Erlaubt sind 800 Zeilen je Datei und 80 je Funktion. Grafikprogramme misst die Strukturprüfung nicht. Seit 0.1.0 kamen in diesem Teil 17.246 Zeilen dazu, 1.897 fielen weg.

### Was sich mit 0.2 festlegt
- **Gedächtnis des Fensters (`window.conf`): in Ordnung.** Es gibt keine neuen Namen, und ein Test hält die alten fest. Neu ist nur der Wert `running` für die laufende Wellenform. Wer zu 0.1 zurückgeht, sieht dort wieder die normale Wellenform.
- **Update bei laufender Musik: in Ordnung.** 0.2 spricht eine neuere Fassung der Nachrichten (2 statt 1). Ein älterer Dienst macht dem neuen Fenster Platz. Der Notizzettel, mit dem die Musik danach weiterläuft, ist seit 0.1.0 unverändert.
- **Wortlaut der Nachrichten: lückenhaft**, siehe Fund 2.
- **Namen in `settings.yaml`: einer ist missverständlich.** `eq-left` klingt nach „linke Seite“, meint aber das zuletzt benutzte Gerät, solange das aktuelle unbekannt ist. Der Name ist neu seit 0.1.0. Jetzt kostet die Umbenennung wenig, nach 0.2 bräuchte sie eine dauerhafte Übersetzung. Vorschlag: `eq-last-device`.

**Beleg:** `crates/ui/src/memory/tests.rs:152`; `crates/ui/qml/displays.js:8`; `crates/wire/src/lib.rs:29`; `crates/ui/src/app/wired.rs:149`; `crates/daemon/src/note.rs`; `crates/player/src/settings.rs:95-97`

### Funde

#### 1. Der Stand baute nicht
Beim Zusammenführen zweier Zweige blieb eine Listenlänge falsch. Der Stand war nie in `main`; behoben beim Zusammenführen.

#### 2. Der Wortlaut der meisten Nachrichten ist nicht festgehalten
Fenster und Dienst sind zwei Programme und müssen dieselbe Sprache sprechen. Wörtlich festgehalten sind nur die Begrüßung und die Ladeanfragen. Alles andere wird im Test geschrieben und mit demselben Programm zurückgelesen; eine Umbenennung fällt dabei nicht auf. Die neue Meldung zur Kopfdrehung fehlt auch in diesem Test.

**Was es teurer macht:** Ändert jemand nach 0.2 eine Nachricht und vergisst die höhere Nummer, halten sich altes und neues Programm für passend und verstehen sich nicht.

**Vorschlag:** Den Wortlaut aller Nachrichten als Beispieldatei „Stand 0.2“ ablegen. Der Test wird bei jeder Abweichung rot und verlangt eine neue Nummer.

**Aufwand:** klein. **Risiko:** keins, es kommen nur Tests dazu.

**Beleg:** `crates/wire/src/tests.rs:315`, `:326`, `:410-464`, `:594`; `crates/wire/src/message.rs:720`

#### 3. Vergessene Zuordnungen bleiben stumm (alter Fund 12, gewachsen)
Was der Dienst schickt, verteilt das Fenster über vier Helfer. Drei sagen am Ende „alles andere: nichts tun“, der vierte legt alles Unbekannte beim Hörverlauf ab.

**Was es teurer macht:** jede neue Liste. Wird sie im Helfer vergessen, bleibt die Seite leer oder zeigt Falsches, ohne Meldung.

**Vorschlag:** Die Helfer auflösen oder jeder Gruppe einen eigenen Typ geben. Dann prüft der Übersetzer, ob alles zugeordnet ist.

**Aufwand:** klein. **Risiko:** gering.

**Beleg:** `crates/ui/src/app/updates.rs:122`, `:131`, `:141`, `:154`

#### 4. Die zentrale Datei der Oberfläche ist voll (alter Fund 9, schlechter)
`app.rs` hat genau die erlaubten 800 Zeilen. 243 davon sind Erklärungen.

**Was es teurer macht:** Schon die nächste Fähigkeit, die hier eine Zeile braucht, bricht die Strukturprüfung.

**Vorschlag:** Je Eintrag eine kurze Zeile behalten; die Einzelheiten stehen nur in `docs/player/`.

**Aufwand:** klein bis mittel. **Risiko:** sehr gering, nur Kommentare ändern sich.

**Beleg:** `crates/ui/src/app.rs`

#### 5. Ob die Demo läuft, wird zweimal entschieden (alter Fund 20, offen)
Das Startprogramm und der Kern des Dienstes lesen den Schalter `--demo` jeder für sich.

**Was es teurer macht:** Wer den Schalter ändert und den Kern vergisst, öffnet in der Demo die echte Bibliothek.

**Vorschlag:** Das Startprogramm gibt seine Entscheidung an den Kern weiter.

**Aufwand:** klein. **Risiko:** gering, ein Test startet den echten Dienst mit der Demo.

**Beleg:** `crates/daemon/src/main.rs:9`; `crates/daemon/src/core.rs:753-759`

#### 6. Gleiche Bausteine stehen mehrfach in den Seiten (alter Fund 13, gewachsen)
- Die Knöpfe je Lied (Herz, Hinzufügen, Playlist) stehen weiter auf drei Seiten.
- Neu: Das Kopfhörer-Feld und die Kopfhörer-Karte der Einstellungen haben beide die Wahl „Hören über“, den Crossfeed (etwas Ton der einen Seite auch auf der anderen) und denselben Hinweissatz.
- Neu: Die Regel, für welches Gerät der Equalizer gilt, steht an zwei Stellen.
- Neu: Im Equalizer stehen die Absage bei gewechseltem Gerät und das Merken für „Rückgängig“ je zweimal.

**Was es teurer macht:** Jede Änderung an Kopfhörern oder Liedknöpfen muss an zwei bis drei Stellen gleich geschehen.

**Vorschlag:** Ein Baustein `SongActions.qml`, eine gemeinsame Funktion für das Gerät und je eine Funktion im Equalizer. Feld und Karte dürfen verschieden aussehen, sollen aber Regel und Satz teilen.

**Aufwand:** klein. **Risiko:** gering, der Equalizer und sein Gerät haben Tests.

**Beleg:** unter `crates/ui/qml/`: `AlbumView.qml:118-126`, `PlaylistView.qml:136-144`, `ArtistView.qml:153-161`; `HeadphonePanel.qml:52`, `:95`, `:104`; `HeadphoneCard.qml:44`; `SettingsPage.qml:22`; `EqEditor.qml:156`, `:166`, `:180`, `:185`

#### 7. Die Seite „Jetzt“ verwaltet weiter die Warteschlange (alter Fund 10, schlechter)
Die Datei zeigt Cover, Texte und Bedienung. Dazu enthält sie den Kopf der Warteschlange mit Umschalter, Sichern und Leeren. Bis zur Grenze sind 24 Zeilen frei.

**Was es teurer macht:** jede Änderung an Player, Radio, DJ oder Warteschlange.

**Vorschlag:** Den Kopf der Warteschlange in eine eigene Datei ziehen.

**Aufwand:** mittel. **Risiko:** mittel wegen Tastatur und Bildlauf; Tests dafür sind da.

**Beleg:** `crates/ui/qml/NowTab.qml:586-673`

#### 8. Was Fenster und Engine austauschen, ist zweimal von Hand beschrieben (alter Fund 11, offen)
Die Liste der übergebenen Werte steht einmal in C++ und einmal in Rust. Nur Kommentare verbinden beide. Der Baustein für Texte steht weiter viermal in C++, und der Kommentar in Rust nennt dafür die falsche Datei.

**Was es teurer macht:** jeden neuen Wert für Zug, Weltkugel oder Milkdrop. Zwei vertauschte Ja/Nein-Werte lassen sich übersetzen und wirken dann falsch.

**Vorschlag:** Den Textbaustein einmal in `vulkan_item.h` legen und Größe und Lage der Werte beim Bauen vergleichen. Gegen zwei vertauschte Ja/Nein-Werte hilft erst, die C++-Seite aus Rust zu erzeugen.

**Aufwand:** klein für Textbaustein und Vergleich, mittel für das Erzeugen. **Risiko:** gering.

**Beleg:** unter `crates/ui/src/`: `milkdrop_item.cpp:7-10`, `train_ride.cpp:12`, `globe_item.cpp:14`, `preset_folder.cpp:9`, `stage.rs:107-112`

#### 9. „Sender“ meint zwei Dinge (alter Fund 7, offen)
Ausschnitte der eigenen Bibliothek und Internetsender heißen im Code beide „Station“. Für „neu gewählt“ und „nach einem Neustart zurück“ gibt es je Herkunft eigene Fälle.

**Was es teurer macht:** Jede weitere Herkunft eines Senders bringt zwei neue Fälle. Wer den Namen falsch versteht, ändert das falsche Radio.

**Vorschlag:** Ein Typ „Sender mit Herkunft“ und die Angabe „neu“ oder „zurück“. Die Umbenennung ändert Nachrichten und braucht nach 0.2 eine neue Nummer; das ist vorgesehen und kein Grund zur Eile.

**Aufwand:** mittel. **Risiko:** gering, das Radio ist gut getestet.

**Beleg:** `crates/wire/src/message.rs:442-476`; `crates/daemon/src/core/brought.rs:43-48`, `:449-495`

#### 10. Fehlermeldungen werden am englischen Wortlaut erkannt (alter Fund 6, offen)
Der Dienst schickt englische Sätze. Das Fenster vergleicht sie Wort für Wort und ersetzt sie durch deutsche. Die Liste dafür ist auf drei Dateien verteilt.

**Was es teurer macht:** jede neue oder umformulierte Meldung. Passt ein Wort nicht mehr, erscheint auf Deutsch der englische Satz oder nur ein allgemeiner. Seit 0.1.0 wurden die drei Dateien zusammen nur zweimal geändert, es eilt also nicht.

**Vorschlag:** Der Dienst schickt eine Kennung und die Einzelheiten, das Fenster hat eine Liste in beiden Sprachen. Neue Meldungen gleich so bauen, alte nach und nach umstellen.

**Aufwand:** groß, in Schritten möglich. **Risiko:** gering bis mittel; für bekannte Sätze gibt es Tests.

**Beleg:** `crates/ui/qml/troubles.js:6-36`; `crates/ui/qml/radio.js:21-33`; `crates/ui/qml/TroubleMessage.qml:22-35`; `crates/player/src/runner.rs:69`

#### Kleineres
- **Wartende Ladevorgänge** startet der Dienst an zwei Stellen mit gleichem Code (`crates/daemon/src/core.rs:661`, `core/headphones.rs:40`).
- **Ein unbekannter Klangschritt** erscheint still als „unknown“ statt als Fehler beim Bauen (`crates/daemon/src/views/path.rs`, Funktion `change`).

#### Veraltete Stellen in der Doku
Alle genannten berichtigt im PR, der diesen Bericht bringt.

### Seit dem letzten Audit
| Alter Fund | Stand | Beleg oder Verweis |
|---|---|---|
| 1 Namen in der Einstellungsdatei | behoben (#329); neue Namen folgen der Regel | `crates/player/fixtures/0.2/settings.yaml` |
| 2 Speicherorte des Fensters | behoben (#332) | `crates/ui/fixtures/0.1/window.conf` |
| 3 Milkdrop-Favoriten | behoben (#333), gespeichert wird ein Fingerabdruck | dieselbe Datei, `milkFavorites` |
| 4 Programmname | laut `AUDIT.md` behoben (#330) | nicht erneut geprüft |
| 5 Tests für Dateiformate | behoben (#335), für 0.2 ergänzt | `crates/player/fixtures/0.2` |
| 6 Fehlermeldungen | offen | Fund 10 |
| 7 „Sender“ | offen | Fund 9 |
| 9 `app.rs` | offen, schlechter | Fund 4 |
| 10 Seite „Jetzt“ | offen, schlechter | Fund 7 |
| 11 C++ und Rust | offen | Fund 8 |
| 12 Stumme Zuordnung | offen, gewachsen | Fund 3 |
| 13 Doppelte Liedknöpfe | offen, gewachsen; den doppelten Seitenkopf habe ich nicht neu verglichen | Fund 6 |
| 17 Milkdrops Datei fürs Fenster | offen: führendes Bild und C++-Schnittstelle weiter in einer Datei, jetzt 763 Zeilen; der Zustand heißt auf beiden Seiten nun `Resting` | `crates/ui/src/stage/milk.rs:370`, `:610-725` |
| 18 Buchhaltung von Zug und Weltkugel | großteils behoben: Den Takt hält ein gemeinsamer Baustein; kurze gleiche Funktionen bleiben, das kann warten | `stage/pace.rs`, `stage/train.rs:58-77`, `stage/globe.rs:67-86` |
| 20 Demo-Schalter | offen | Fund 5 |
| 21 Test-Server | offen, Player und Dienst bauen weiter eigene | `crates/daemon/src/core/tests/consent.rs:32`, `crates/player/src/library/find_tests.rs:43` |

Die Funde 8, 14 bis 16, 19 und 22 gehören zum zweiten Teil des Audits.

**Aus „Kleineres“ weiter offen:**
- Datum lesen steht doppelt (`crates/daemon/src/views.rs:770`).
- „Ist der Player da?“ steht zweimal gleich (`OutputRow.qml:39`, `ExclusiveRow.qml:31`).
- Die Überblendung von 1,5 s steht viermal im Fenster und einmal im Dienst (`Windows.qml:43`, `ShellWindow.qml:24`, `ModeBar.qml:60`, `PlayerPage.qml:331`; `core/window.rs:13`).
- Der Taktschlag ist in drei Modi gleich gebaut (`Garten.qml`, `Bohrkern.qml`, `DieEine.qml`).
- Der Kommentar zu den deutschen Sätzen nennt die falsche Datei (`crates/ui/src/app/wired.rs:34`).
- Der Kommentar zu den Herzen lässt Künstler aus (`crates/ui/src/app.rs:454`).

Nicht nachgeprüft habe ich die Zeitanzeige der Uhr und die drei ungenutzten Werte in `Feuer.qml` und `Fenster.qml`.

## Teil B: Player, Engine, Server-Bausteine

### Urteil

Dieser Teil ist weiter gut wartbar. Die Bausteine halten ihre Grenzen ein, und die neuen (Kopfverfolgung, Kopfhörerprofile) sind sauber getrennt. Teurer wird die Arbeit im Kern des Players: Fünf seiner Hauptdateien sind fast voll, `core.rs` hat noch eine Zeile Luft.

**Was 0.2 dauerhaft festlegt:**
- **Neue Dateien:** `unsent.yaml` (noch nicht gemeldete Wiedergaben) und `radio-order.yaml` (eigene Reihenfolge der Radios). In `history.yaml` kommt die Angabe `radio` dazu.
- **Neue Namen in `settings.yaml`:**
  - Klang: `dsp.magic`, `eq-profile`, `eq-per-device`, `device-eqs`, `eq-device`, `eq-left`, `opra`
  - Kopf: `head` mit `middles` je Kameraname
  - Server: `plain-login-plays`, `password-of`, `token-of`
  - Fenster: `time-left`, `tap-plays-one`, `frame-rate`, `theme.scheme`
- **Nicht festgelegt:** Die neuen Dateien im Cache tragen eine Versionsnummer und dürfen sich ändern.

Für die dauerhaften Formate gibt es Beispieldateien und Tests. **Vor 0.2 zählen die Funde 1 und 2.**

Ein Name bleibt schief: `plain-login` erlaubt nur die Regeln für Playlists, `plain-login-plays` erlaubt beides. Der erste steht schon in 0.1; ich rate, ihn so zu lassen.

### Kennzahlen

| | letztes Audit | jetzt |
|---|---|---|
| Quelldateien, ganzes Repo | 909 | 1134 |
| Einträge in der Bestandsliste | 0 | 0 |
| größte Programmdatei in diesem Teil (Zeilen) | 778 (`core.rs`) | 799 (dieselbe) |
| größte Testdatei in diesem Teil (Zeilen) | 799 (`core/tests.rs`) | 800 (dieselbe) |
| längste Funktion in diesem Teil (Zeilen) | 80 (`tick`) | 79 (`run`, `crates/player/src/runner/next.rs:34`) |

Dateizahl und Bestandsliste stammen aus der genannten Strukturprüfung. Die Funktionslängen habe ich mit einer eigenen Zählung ermittelt, weil das Messprogramm `lizard` hier fehlt.

### Funde

#### 1. Ein einziger unbekannter oder unvollständiger Eintrag macht eine ganze Datei unlesbar
- **Wartende Wiedergaben:** Schreibt ein späteres klang bei einem Eintrag einen neuen Zustand, kann 0.2 die ganze Datei nicht lesen. Es legt sie beiseite und meldet keine der Wiedergaben.
- **Kopfmitte:** Fehlt bei einer Kamera eine der drei Angaben, ist die ganze Einstellungsdatei ungültig. klang startet dann mit den Vorgaben und meldet die Datei als unlesbar.

**Was es teurer macht:** jeden weiteren Zustand und jede Änderung an der Kopfmitte. Nachholen geht nicht, nur 0.2 selbst kann nachsichtig lesen.

**Vorschlag:** Einen unbekannten Zustand als „vielleicht angekommen“ lesen, damit nichts doppelt zählt, und eine unvollständige Kopfmitte einzeln weglassen.

**Aufwand:** klein. **Risiko:** gering, beide Formate haben Tests; je ein Test für den neuen Fall fehlt.

**Beleg:** `crates/player/src/core/outbox.rs:35-54`; `crates/player/src/keep.rs:211-221`; `crates/player/src/settings.rs:434-441`; `crates/daemon/src/core/settings.rs:87-110`. Beides mit nachgebauten Typen und derselben YAML-Bibliothek ausprobiert: „unknown variant“ und „missing field `pitch`“.

#### 2. Der Klang des offenen Geräts steht zweimal in der Einstellungsdatei
Equalizer und Vorverstärkung stehen unter `dsp` und noch einmal unter `device-eqs` beim Gerät. `eq-device` und `eq-left` merken sich dazu, wem der Klang gerade gehört. Das ist ein Laufzustand, keine Einstellung. Wer den Eintrag des zuletzt offenen Geräts von Hand ändert, verliert die Änderung, weil `dsp` gewinnt.

**Was es teurer macht:** jeden weiteren Wert je Gerät, etwa Klangzauber oder Breite. Die Regel „`eq-device`, sonst `eq-left`“ steht schon im Dienst und zweimal im Fenster.

**Vorschlag:** `eq-device` und `eq-left` vor 0.2 in eine eigene Zustandsdatei legen und dem Fenster das geltende Gerät fertig nennen.

**Aufwand:** mittel. **Risiko:** mittel; der Gerätewechsel ist gut getestet, Dienst und Fenster ändern sich mit.

**Beleg:** `crates/player/src/settings.rs:82-97`, `:757-777`; `crates/player/src/core/device.rs` (`follow`, Test `a_change_without_a_player_stays_with_its_device`); `crates/daemon/src/core/settings.rs:241`; `crates/ui/qml/SettingsPage.qml:22`; `crates/ui/qml/HeadphonePanel.qml:104`

#### 3. Der Rückblick erkennt Serverfehler an ihrem englischen Satz
Der Player macht aus jedem Fehler von Navidrome früh einen Text. Der Rückblick vergleicht diesen Text später mit sechs Sätzen, um „nicht erreichbar“, „abgelehnt“ und „gesperrt“ zu unterscheiden. Das ist ein neuer Verwandter des alten Fundes 6.

**Was es teurer macht:** jede neue Stelle, die auf die Art des Fehlers reagieren soll. Zwei andere Stellen haben sich dafür schon eigene Fehlertypen gebaut.

**Vorschlag:** Die Art des Fehlers im Fehlertyp der Bibliothek mitführen und den Text erst beim Anzeigen bilden.

**Aufwand:** klein. **Risiko:** gering, die Zuordnung ist getestet.

**Beleg:** `crates/player/src/library/plays.rs:350-366`; `crates/player/src/source.rs:27-32`, `:39-71`, `:84-99`; `crates/player/src/library/diary.rs:24-25`, `:92-93`

#### 4. Die Hauptdateien des Players sind voll
| Datei | 0.1 | jetzt | Änderungen seit 0.1 |
|---|---|---|---|
| `core.rs` | 778 | 799 | 15 |
| `lib.rs` | 768 | 793 | 20 |
| `settings.rs` | 559 | 791 | 16 |
| `runner.rs` | 770 | 788 | 18 |
| `library.rs` | 678 | 752 | 19 |

In der Engine hat `decode.rs` 797 Zeilen.

**Was es teurer macht:** fast jede nächste Fähigkeit des Players. Sie muss erst aufräumen, sonst schlägt die Strukturprüfung an.

**Vorschlag:** Vor der nächsten Fähigkeit verschieben: die Listen der Ein- und Ausgaben aus `core.rs`, die Kopf- und Aussehen-Typen aus `settings.rs` und den Statusaufbau aus `runner.rs` nach `runner/status.rs`.

**Aufwand:** klein je Datei. **Risiko:** gering, es wird nur verschoben, und der Compiler prüft mit.

**Beleg:** `crates/player/src/core.rs:95-350`; `crates/player/src/settings.rs:417-480`, `:568-642`; `crates/player/src/runner.rs:674-725`

#### 5. „Nach drei Fehlern aufgeben“ ist dreimal gebaut
Albumliste des Tages, Liederliste des Hörprotokolls und das Ordnen nach Klang fragen viele Dinge einzeln ab und hören nach drei Fehlern in Folge auf. Jede Stelle hat eigenen Code und eine eigene Zahl.

**Was es teurer macht:** jede Änderung am Umgang mit langsamen Servern und jede weitere Auswertung.

**Vorschlag:** Den vorhandenen Helfer `at_once` in eine eigene Datei ziehen und die beiden anderen darauf umstellen.

**Aufwand:** klein. **Risiko:** gering, alle drei haben Tests; beim Ordnen und beim Tag ändert sich die Zahl gleichzeitiger Anfragen, wenn man sie nicht auf eins stellt.

**Beleg:** `crates/player/src/library/diary.rs:164-211`; `crates/player/src/lookback.rs:295-319`; `crates/player/src/catalog/flow.rs:38-70`

#### 6. Der Test-Server ist noch öfter gebaut als vorher
Seit dem letzten Audit kam im Player ein weiterer dazu. Vier Testdateien lesen Anfragen mit fast gleichem eigenem Code. Der gemeinsame Server kann nur eine feste Folge von Antworten geben, keine je nach Adresse.

**Was es teurer macht:** jeden Test, der einen Server braucht.

**Vorschlag:** Den gemeinsamen Server um „antwortet je nach Adresse“ erweitern und die vier umstellen.

**Aufwand:** klein bis mittel. **Risiko:** sehr gering, nur Tests.

**Beleg:** `crates/http/src/testing.rs:31`; `crates/player/src/source/tests.rs:81`; `crates/player/src/library/report_tests.rs:25`; `crates/player/src/library/find_tests.rs:64` (neu); `crates/player/tests/logging.rs:30`

#### 7. Der Wegweiser kennt die großen Neuerungen von 0.2 nicht
In `ARCHITECTURE.md` fehlen im Abschnitt „Where new things go“ drei Themen:
- Hörprotokoll und Rückblick
- noch nicht gemeldete Wiedergaben
- Klang je Ausgabegerät

Die Zeile zum Player nennt sie ebenfalls nicht.

**Was es teurer macht:** jede Sitzung, die daran arbeitet, sucht die Dateien neu.

**Vorschlag:** Drei Zeilen ergänzen und die veralteten Stellen unten berichtigen.

**Aufwand:** klein. **Risiko:** keins.

**Beleg:** `crates/player/src/lookback.rs`, `diary.rs`, `library/plays.rs`, `library/diary.rs`; `core/outbox.rs`, `runner/outbox.rs`, `library/unsent.rs`; `core/device.rs`, `runner/device.rs`

#### 8. Die Kopfhörerprofile benutzen einen Typ namens „RadioAge“
Die gemeinsame Ablage für Listen aus dem Netz dient Radios und Kopfhörerprofilen. Wie alt eine Liste sein darf, heißt dort aber weiter „Alter des Radios“.

**Was es teurer macht:** die dritte Liste dieser Art. Wer am Radio arbeitet, ändert unbemerkt die Kopfhörer mit.

**Vorschlag:** Den Typ in die gemeinsame Ablage verschieben und `ListAge` nennen.

**Aufwand:** klein. **Risiko:** keins, der Compiler findet jede Stelle.

**Beleg:** `crates/player/src/library/radios.rs:23`; `crates/player/src/library/renewed.rs:22`, `:115-145`; `crates/player/src/library/headphones.rs:16`, `:129`

### Seit dem letzten Audit

| Alter Fund | Stand | Nachweis |
|---|---|---|
| 1 Namen in den Einstellungen | behoben | Bindestriche und `haptics` in `fixtures/0.1/settings.yaml` und `0.2` |
| 4 Programm „klang“ | behoben | Das Werkzeug heißt `klang-cli` und führt ein eigenes Protokoll (`crates/cli/src/main.rs`, `history_file`) |
| 5 Tests der Dateiformate | behoben | `crates/player/src/keep/formats.rs`, auch für 0.2 fortgeführt |
| 6 Fehler am Wortlaut | offen | Der Player schickt weiter fertige Sätze (`source.rs:30`, `core/engine.rs:87`, `runner.rs:69`); neu dazu Fund 3 |
| 7 Vier Befehle fürs Radio | im Player offen | `crates/player/src/lib.rs:525-545`; die Herkunft ist inzwischen ein eigener Typ, es fehlt das Zusammenlegen |
| 8 Ablauf des Players | teilweise | `tick` hat 69 statt 80 Zeilen, der Status entsteht aber noch dort, und die Dateien sind gewachsen (Fund 4) |
| 21 Test-Server | offen, gewachsen | Fund 6 |
| 22 Unbekannte Einstellungen | behoben | `crates/player/src/settings/merge.rs` |

**Aus „Kleineres“, alles noch offen:**
- Das Lesen eines Datums steht doppelt (`crates/daemon/src/views.rs:772`, `crates/player/src/date.rs`).
- Die Zufallsformel steht dreimal (`core/queue.rs:679`, `chooser.rs:264`, `demo/past.rs:143`).
- Die Meldung „queue … not readable“ erscheint für jede Datei (`keep.rs:219`), jetzt auch für `unsent.yaml` und `radio-order.yaml`.
- Der Download behält DDS-Bilder (`presets.rs:47`).

**Veraltete Stellen in der Doku:**
- `ARCHITECTURE.md`, „Known deviations“: verweist auf Fundnummern und Schritte des Audits vom 30.11.2026, die in `AUDIT.md` nicht mehr stehen.
- `ARCHITECTURE.md`, „Where new things go“ und Zeile `crates/player`: siehe Fund 7.
- `crates/dsp/src/lib.rs`, Schaubild am Anfang: Klangzauber fehlt in der Kette; richtig steht es in `chain.rs`.
- `agent.md`: nichts Veraltetes gefunden. Alle Dateinamen, die beide Dokumente nennen, gibt es noch.

**Grenzen dieser Prüfung:** Ich habe keine Tests von klang ausgeführt. Nur überflogen oder nicht gelesen sind die Gesichtserkennung in `crates/head/src/webcam`, die Unterdateien `listens.rs` und `songs.rs` des Navidrome-Bausteins, `core/order.rs`, `cache.rs` und ein Teil der Testdateien.
