# Code-Audit klang, 30.12.2026, Stand 1045f2d1

Drei Prüfer haben das Repo geteilt gelesen: einer die Oberfläche (`crates/ui`, `crates/wire`), einer die 3D-Bühne mit Milkdrop und Presets, einer alles Übrige. Die leitende Sitzung hat die Berichte zusammengeführt, doppelte Funde vereint und neu nummeriert. Der geprüfte Stand ist `main` samt Globus-Modus (#320), vor der ersten Veröffentlichung.

## Urteil
klang ist wartbar und etwas besser als beim letzten Audit: Alle Funde von damals sind bearbeitet, die Bausteine halten ihre Grenzen ein, und Weltkugel und Milkdrop benutzen die gemeinsame Verbindung zum Fenster, statt sie zu kopieren. Teurer geworden sind Fehlermeldungen, Internetradio und die Sonderregeln einzelner Welten der Zugfahrt; zwei Dateien der Oberfläche laufen wieder voll.

Vor 0.1 zählt, was danach auf fremden Rechnern liegt (Funde 1 bis 5 und 22): Namen in der Einstellungsdatei, Speicherorte, Milkdrop-Favoriten, der Programmname, Tests für die Dateiformate und der Umgang mit unbekannten Einstellungen. Alles andere ist innerer Aufbau und kann warten.

## Kennzahlen
| | letztes Audit | jetzt |
|---|---|---|
| Quelldateien | 687 | 909 (Zählung der Strukturprüfung) |
| Einträge in der Bestandsliste | 0 | 0 |
| größte Datei (Zeilen) | 800 (`crates/ui/src/app.rs`) | 799 (`crates/player/src/core/tests.rs`, Test); im Programm 782 (`crates/ui/src/app.rs`) |
| längste Funktion (Zeilen) | 89 (`main`, `crates/ui/qml/shaders/garten-plant.frag`) | 89 (dieselbe); in Rust 80 (`tick`, `crates/player/src/runner.rs:631`) |

Erlaubt sind 800 Zeilen je Datei und 80 je Funktion. Grafikprogramme (Shader) misst die Strukturprüfung nicht: Dort liegen `main` (89) und `house` in `crates/buehne/shaders/city.wgsl` (83, damals 81) darüber.

## Funde: vor 0.1, weil sie sich mit der Veröffentlichung festlegen

### 1. Die Namen in der Einstellungsdatei folgen keiner Regel
Die README fordert dazu auf, `settings.yaml` von Hand zu bearbeiten. Die Namen darin sind also Teil des Produkts.
- **Zwei Schreibweisen:** Meist steht ein Bindestrich (`crossfade-s`, `dj-mode`, `audio-gb`). Im Klangteil und bei `plain_login` steht ein Unterstrich (`preamp_db`, `gain_db`, `attack_ms`).
- **Deutsch zwischen Englisch:** `haptik` steht neben lauter englischen Namen.
- **Ein Begriff, zwei Namen:** Die Art des DJs heißt in den Einstellungen `same-time` und `similar`. Der Grund für den Gast heißt in der Warteschlange `same-era` und `alike`.

**Was es teurer macht:** Nach dem Release braucht jede Umbenennung eine Übersetzung alter Dateien, die dauerhaft bleibt. Ein falsch geschriebener Name wird ohne Meldung übergangen.

**Vorschlag:** Überall Bindestriche, `haptics` statt `haptik`, je Begriff ein Wort; die vorhandenen Dateien einmal umstellen. Dabei entscheiden, ob `mix.style` und `haptik.prefs` zugesagt werden: Keine Seite kann sie ändern, sie gehen nur von Hand.

**Aufwand:** mittel, weil auch die Einstellungsseite und der Equalizer die Namen benutzen. **Risiko:** mittel. Ein Test vergleicht die Namen von drei Seiten mit den Einstellungen, der Equalizer gehört nicht dazu.

**Beleg:** `crates/dsp/src/settings.rs:12`, `:59`, `:75-79`, `:139-144`, `:166-167`; `crates/player/src/settings.rs:43`, `:127`, `:147`, `:273`, `:292`; `crates/player/src/core/queue.rs:60-62`; `crates/ui/qml/eq.js:34`; Test `crates/daemon/src/core/tests.rs:119`

Zwei Prüfer haben das unabhängig gefunden, weitere Belege: `crates/player/src/settings.rs:34`, `:141-147`, `:266-270`; `crates/dsp/src/settings.rs:9-12`, `:59`, `:75-79`; `crates/ui/qml/SettingsPage.qml:180`, `:361`, `:487`; `crates/ui/qml/PlaylistRules.qml:121`

Behoben: #329

### 2. Was das Fenster sich merkt, liegt an drei Orten
- Die Einstellungen stehen in `~/.config/klang/settings.yaml`.
- Stil, letzter Modus, Albumfilter und Milkdrop-Favoriten stehen in `~/.config/shrippen/klang.conf`, ebenso die Merker von Feuer, Sternbild und Webstuhl.
- Bonsai, Die Eine und Globus haben je eine eigene Datei in `~/.config/shrippen/klang/`.

Dazu kommen drei Eigenheiten:
- Der Stil „Eigenes“ ist geteilt: die Wahl liegt in der einen Datei, seine Farben in der anderen.
- Der Stil ist als Nummer 0 bis 3 gespeichert. Bekommt Kante einen weiteren Stil, verschiebt sich die Bedeutung.
- Die Demo benutzt dieselben Merkdateien wie das echte klang. Ein im Demo-Betrieb gemerktes Sternbild landet beim Nutzer.

**Was es teurer macht:** Sicherung, Umzug auf einen neuen Rechner und jeder Modus, der sich etwas merkt. Darunter sind Dinge, die der Nutzer selbst angelegt hat, etwa Sternbilder und Filter.

**Vorschlag:** alles nach `~/.config/klang/`, eine Fensterdatei für alle Modi, der Stil als Wort neben seinen Farben, für die Demo eine eigene Datei.

**Aufwand:** mittel. **Risiko:** mittel. Vorhandene Dateien müssen einmalig übernommen werden; einen Test für die Speicherorte habe ich nicht gefunden.

**Beleg:** `crates/ui/src/main.rs:44-50`; `crates/ui/qml/Main.qml:35-45`; `crates/ui/qml/App.qml:27-31`; `crates/ui/qml/MilkdropState.qml:14-24`; `crates/ui/qml/theme.js:3-11`. Unter `crates/ui/qml/modes/`: `Bonsai.qml:365`, `DieEine.qml:148`, `Globus.qml:43`, `Feuer.qml:215`, `Sternbild.qml:354`, `Webstuhl.qml:226`

Behoben: #332

### 3. Milkdrop-Favoriten hängen am genauen Ordnerpfad
Ein Favorit wird als vollständiger Dateipfad gespeichert. Der Ordner der heruntergeladenen Sammlung trägt die Versionsnummern der Sammlung im Namen. Liefert klang später eine neuere Sammlung aus und lädt der Nutzer sie, wählt klang den neuen Ordner. Dann passt kein alter Favorit mehr. Dasselbe geschieht, wenn der Nutzer seinen Ordner verschiebt. Eine Meldung gibt es nicht: Die Einstellungen zählen die alten Favoriten weiter mit, und „nur Favoriten“ spielt still alles.

**Was es teurer macht:** jede neue Fassung der Sammlung. Nach 0.1 braucht eine Änderung am Format eine Umwandlung der gespeicherten Listen, vorher nicht.

**Vorschlag:** Den Favoriten am Inhalt des Presets erkennen. Den Fingerabdruck dafür berechnet klang beim Durchsuchen schon. Einfacher, aber schwächer wäre der Pfad innerhalb des Ordners.

**Aufwand:** klein bis mittel. **Risiko:** gering. Setzen und Auswählen von Favoriten haben Tests; für einen gewechselten Ordner fehlt einer. Das Verhalten ändert sich, der PR muss das nennen.

**Beleg:** `crates/ui/qml/MilkdropState.qml:19`, `:52`, `:90-95`; `crates/ui/src/stage/dance.rs:441-450`; `crates/ui/qml/MilkdropSettings.qml:191`; `crates/player/src/presets.rs:20`; Fingerabdruck `crates/milkdrop/src/hash.rs:7`

Behoben: #333

### 4. Das Programm „klang“ ist nicht der Player
Wer `klang` startet, bekommt das Testwerkzeug für die Kommandozeile. Das Fenster heißt `klang-ui`, der Dienst `klangd`. Die Meldungen sagen dem Nutzer aber „start klang again“. Eine Kennung für den Desktop (Name der Starter-Datei) setzt der Code nirgends.

**Was es teurer macht:** Starter, Autostart, Tastenkürzel und Paketnamen hängen ab 0.1 an diesen Namen. Das Testwerkzeug schreibt außerdem mit `klang play` in das echte Hörprotokoll.

**Vorschlag:** Das Fenster heißt `klang`, das Testwerkzeug bekommt einen anderen Namen und kommt nicht ins Paket. Die Desktop-Kennung wird einmal festgelegt, passend zum schon benutzten `org.shrippen.klang`.

**Aufwand:** klein bis mittel. **Risiko:** gering. Der Name steht in Dienst, Startskript, Prüfskripten und Doku; ein vergessener fällt beim Start auf.

**Beleg:** `crates/ui/Cargo.toml:11`; `crates/klang/Cargo.toml:2`; `crates/daemon/src/host.rs:41`; `start.sh:27`; `crates/ui/src/link.rs:20`; `docs/PLAYER.md:466`

Zwei Prüfer haben das unabhängig gefunden, weitere Belege: `crates/klang/Cargo.toml:2`, `crates/klang/src/main.rs:5-11`, `:60`; `crates/ui/Cargo.toml:11`; `crates/daemon/src/host.rs:41`; `crates/ui/src/app/wired.rs:35`; Hörprotokoll `crates/player/src/runner.rs:410`

Behoben: #330

### 5. Kein Test hält die Dateiformate als Ganzes fest
Die Tests schreiben eine Datei und lesen sie mit demselben Programm zurück. Wird ein Feld umbenannt, bleiben sie grün, und die alte Datei verliert diesen Wert still. Festgehalten sind nur einzelne Teile, etwa die Namen der DJ-Arten und Einträge des Hörprotokolls. Die Warteschlange speichert die Lieder in der Form, die der Navidrome-Baustein intern benutzt. Eine Umbenennung dort ändert also die Datei.

**Was es teurer macht:** jede Aufräumarbeit an Einstellungen, Lied oder Warteschlange nach dem Release.

**Vorschlag:** Nach Fund 1 je eine vollständige Beispieldatei von `settings.yaml`, `queue.yaml`, `begun.yaml`, `later.yaml` und `history.yaml` als „Stand 0.1“ ablegen. Ein Test liest sie und vergleicht jeden Wert.

**Aufwand:** klein. **Risiko:** keins, es kommen nur Tests dazu.

**Beleg:** `crates/player/src/keep.rs:177`, `:231`; `crates/player/src/settings/tests.rs:284`, `:429`; `crates/player/src/history.rs:384`; `crates/navidrome/src/model.rs:165-168`

Behoben: #335

### 22. klang wirft Einstellungen weg, die es nicht kennt
Steht in `settings.yaml` ein Name, den diese Version nicht kennt, fehlt er nach dem nächsten Speichern. Wer eine spätere Version ausprobiert und zu 0.1 zurückkehrt, verliert so deren neue Einstellungen. Dasselbe gilt für einen neuen Wert unter einem bekannten Namen, etwa eine künftige Art des DJs: 0.1 liest ihn als Vorgabe und speichert die Vorgabe.

**Was es teurer macht:** Nachholen geht nicht. Nur 0.1 selbst kann sie bewahren.

**Vorschlag:** Unbekannte Namen und Werte beim Lesen aufheben und beim Speichern unverändert zurückschreiben, solange der Nutzer sie nicht selbst ändert.

**Aufwand:** klein. **Risiko:** gering, das Lesen und Schreiben der Datei ist getestet.

**Beleg:** `crates/player/src/settings.rs:34`, `crates/player/src/settings/file.rs` (`write`), `crates/dsp/src/known.rs`

Behoben: #331

## Funde: können warten

### 6. Fehlermeldungen werden an ihrem englischen Wortlaut erkannt
Der Dienst schickt einen fertigen englischen Satz. Das Fenster vergleicht ihn Wort für Wort und ersetzt ihn durch den deutschen. Die Sätze stehen deshalb doppelt, im Fenster auf drei Dateien verteilt. Auch der Dienst erkennt Meldungen des Schlüsselspeichers am Satzanfang.

Was nicht in der Liste steht, erscheint in der deutschen Oberfläche auf Englisch. Das betrifft etwa „the chosen output did not open“ und die meisten Meldungen der Server. Manche nennen den Namen doppelt: „Navidrome: Navidrome did not answer“.

Zwei Sätze fehlen in der Übersetzung und erscheinen auch auf Deutsch englisch: „klang's player stopped; start klang again“ und „klang's player does not answer“ (`crates/ui/src/link.rs:20`, `:22`). Das ist ein eigener kleiner Fix, unabhängig vom Umbau.

Teilweise behoben: #326 (Meldungsband, `LoadState`, `Haut`, Begrüßung der `Theke`). Weiter englisch, weil sie den Grund ohne Übersetzung zeigen: unter `crates/ui/qml/` `SearchTab`, `StationsTab`, `RadioList`, `OutputRow`, `AlbumFilterPopup`, `CoverDisplay`, `Waveform`, `MixPage`, `PlaylistRules`, unter `modes/` `Theke`, `ThekeSearch`, `Deck`, `Haiku`, `Linie`, `Geiger`, `Block`.

**Was es teurer macht:** jede neue oder umformulierte Meldung. `TroubleMessage.qml` wurde seit dem letzten Audit zehnmal geändert, `troubles.js` achtmal.

**Vorschlag:** Der Dienst schickt eine Kennung und die Einzelheiten. Das Fenster hat eine einzige Liste mit beiden Sprachen. Für die Serverprüfung ist es schon so gebaut.

**Aufwand:** groß, in Schritten möglich. **Risiko:** gering bis mittel; für die bekannten Sätze gibt es Tests.

**Beleg:** `crates/ui/qml/troubles.js:6-34`, `crates/ui/qml/TroubleMessage.qml:21-34`, `crates/ui/qml/radio.js:13-28`; `crates/daemon/src/core/settings.rs:15-27`; `crates/player/src/core/engine.rs:76`; `crates/player/src/source.rs:25-34` mit `library.rs:75`; Vorbild `crates/daemon/src/views.rs`, Funktion `check`

Zwei Prüfer haben das unabhängig gefunden, weitere Belege: `crates/ui/qml/troubles.js:5-34`; `crates/ui/qml/radio.js:14-29`; `crates/ui/qml/TroubleMessage.qml:20-38`; `crates/ui/src/link.rs:20-22`; `crates/wire/src/message.rs` (`Update::Trouble`), `crates/wire/src/word.rs` (`Outcome::Failed`); Tests `crates/ui/qml/tests/tst_onair.qml:264-310`, `crates/daemon/src/core/tests/first_run.rs:229-237`

### 7. „Sender“ meint zwei Dinge, und jede Herkunft hat eigene Wege
Das letzte Audit riet zu einem eigenen Wort für das Internetradio. Das ist nicht durchgehalten:
- `Stations` sind Ausschnitte der eigenen Bibliothek, `TuneStation` spielt aber einen Sender der Weltliste.
- `Radio` sind ähnliche Lieder, `Radios` sind Internetsender.
- Im Status steht `station` für beides, je nach Ebene.

Dazu gibt es für „vom Server“ und „aus der Weltliste“, jeweils neu gewählt oder nach einem Neustart, vier fast gleiche Befehle im Player und vier Fälle im Dienst.

**Was es teurer macht:** Jede weitere Herkunft eines Senders bringt zwei neue Fälle auf jeder Ebene. Wer einen Namen falsch versteht, ändert das falsche Radio.

**Vorschlag:** Ein Typ „Sender mit Herkunft“ und ein Befehl mit der Angabe „neu“ oder „zurück“; in den Nachrichten ein festes Wort für Internetsender. Erst nach der Senderliste des Globus.

**Aufwand:** mittel. **Risiko:** gering, das Radio ist in Player und Dienst gut getestet.

**Beleg:** `crates/wire/src/message.rs:353-376`; `crates/player/src/lib.rs:457-474`; `crates/daemon/src/core.rs:518-533`; `crates/daemon/src/core/brought.rs:358-391`; `crates/daemon/src/views.rs:363`, `:486`

Zwei Prüfer haben das unabhängig gefunden, weitere Belege: `crates/wire/src/message.rs:351-392`; `crates/ui/src/app/loads.rs:236-270`; `docs/PLAYER.md:22-29`

### 8. Der Ablauf des Players ist an der Grenze
Die Funktion `tick` hat genau 80 Zeilen. Sie meldet die Stelle im Lied, speichert die Warteschlange, gleicht mit dem Server ab und stellt den Status für das Fenster zusammen. Drei Hauptdateien des Players haben 764 bis 778 Zeilen.

**Was es teurer macht:** Der nächste Wert im Status bricht die Strukturprüfung. `runner.rs` wurde seit dem letzten Audit 13-mal geändert.

**Vorschlag:** Das Zusammenstellen des Status zieht in eine eigene Datei `runner/status.rs`.

**Aufwand:** klein. **Risiko:** gering, es wird nur verschoben.

**Beleg:** `crates/player/src/runner.rs:631-710`; Größen `runner.rs` 770, `core.rs` 778, `lib.rs` 764

### 9. Die zentrale Datei der Oberfläche läuft wieder voll
`app.rs` war nach dem letzten Audit auf 690 Zeilen geschrumpft. Zehn Änderungen später sind es 782 von 800. 218 Zeilen davon sind Erklärungen, die großenteils auch in `docs/PLAYER.md` stehen. Sie laufen schon auseinander: Den Werten `places` und `place` fehlt die Beschreibung, und in der Liste der Ladearten fehlen beide.

**Was es teurer macht:** die nächsten ein bis drei Fähigkeiten, dann meldet die Strukturprüfung einen Verstoß.

**Vorschlag:** In `app.rs` bleibt je Eintrag eine kurze Zeile, die Einzelheiten stehen nur in `docs/PLAYER.md`.

**Aufwand:** klein bis mittel. **Risiko:** sehr gering, nur Kommentare ändern sich.

**Beleg:** `crates/ui/src/app.rs:26-124`, `:104-105`, `:369-374`

### 10. Die Seite „Jetzt“ ist von 465 auf 745 Zeilen gewachsen
`NowTab.qml` zeigt Cover, Texte und Bedienung und verwaltet zugleich die Warteschlange: Ziehen, Entfernen, „Davor“, Sichern und Leeren. Seit dem letzten Audit haben 15 Änderungen die Datei berührt.

**Was es teurer macht:** jede Änderung an Player, Radio, DJ oder Warteschlange. Bis zur Grenze sind 55 Zeilen frei.

**Vorschlag:** Die Kopfzeile der Warteschlange mit Umschalter, Sichern und Leeren wird eine eigene Datei, danach der Kopf mit Cover und Bedienung.

**Aufwand:** mittel. **Risiko:** mittel, weil Tastaturfokus und Bildlauf daran hängen. Die Tests dafür sind da (`tst_now.qml`, `tst_now_past.qml`, `tst_tabkeys.qml`).

**Beleg:** `crates/ui/qml/NowTab.qml:303-653` (Kopf), darin `:516-651` (Warteschlange); `:133-235` (Listenlogik)

### 11. Was Fenster und Engine austauschen, ist zweimal von Hand beschrieben
Die Bild-Elemente sind in C++ gebaut, die Engine in Rust. Die Liste der übergebenen Werte steht auf beiden Seiten und muss in Reihenfolge und Art gleich sein. Bei Milkdrop sind es 14 Werte. Kein Compiler und kein eigener Test vergleicht die Listen; nur Kommentare („The same layouts as in …“) verbinden sie. Der kleine Baustein für Texte steht viermal in C++, und der Kommentar auf der Rust-Seite nennt dafür eine Datei, in der er nicht steht.

**Was es teurer macht:** jeden neuen Wert für Zug, Weltkugel oder Milkdrop. Zwei vertauschte Ja/Nein-Werte lassen sich übersetzen und wirken dann falsch.

**Vorschlag:** Den Textbaustein einmal in `vulkan_item.h` legen und die C++-Beschreibungen beim Bauen aus Rust erzeugen, oder wenigstens Größe und Lage der Werte beim Bauen vergleichen.

**Aufwand:** klein für Textbaustein und Vergleich, mittel für das Erzeugen. **Risiko:** gering.

**Beleg:** `crates/ui/src/milkdrop_item.cpp:8-10` und `crates/ui/src/stage/milk.rs:554`, `:573`; `train_ride.cpp:12-14` und `stage/train.rs:96-106`; `globe_item.cpp:14-16` und `stage/globe.rs:105-114`; `preset_folder.cpp:9-10` und `stage/folder.rs:11`; falscher Verweis `crates/ui/src/stage.rs:104`

Zwei Prüfer haben das unabhängig gefunden, weitere Belege: Textform `crates/ui/src/globe_item.cpp:14`, `milkdrop_item.cpp:8`, `preset_folder.cpp:9`, `train_ride.cpp:12`, Gegenstück in `stage.rs` (`struct Utf8`); weitere Formen `milkdrop_item.cpp:9-10` neben `stage/milk.rs` (`Properties`, `Said`), `vulkan_item.h:13-15` neben `stage.rs`

### 12. Eine vergessene Zuordnung beim Radio bliebe wieder stumm
Das letzte Audit hatte Stellen bemängelt, die alles Unbekannte still übergehen (damals Fund 4). Mit dem Radio ist im Fenster eine neue entstanden: Stationen, Radios und Orte laufen durch einen Helfer, der am Ende „alles andere: nichts tun“ sagt.

**Was es teurer macht:** die nächste Liste dieser Art. Trägt man sie in der Verteilung ein, aber nicht im Helfer, bleibt die Seite leer, ohne Meldung.

**Vorschlag:** Diese vier Werte werden in der Verbindung zwischen Fenster und Dienst (`crates/wire`) eine eigene Gruppe, wie es die drei vorhandenen schon sind. Dann prüft der Compiler die Vollständigkeit.

**Aufwand:** klein. **Risiko:** gering.

**Beleg:** `crates/ui/src/app/updates.rs:103-119`; `crates/wire/src/message.rs` (`enum Page`)

### 13. Album- und Playlistseite haben Kopf und Liedknöpfe doppelt
Der Seitenkopf mit Cover und Namen ist in beiden Dateien fast gleich. Die Knopfreihe je Lied (Herz, Hinzufügen, Playlist) steht wortgleich auf drei Seiten.

**Was es teurer macht:** jeder neue Knopf an einem Lied und jede Änderung am Aussehen des Kopfs.

**Vorschlag:** zwei kleine Bausteine, `SongActions.qml` und `PageHead.qml`.

**Aufwand:** klein. **Risiko:** gering, alle drei Seiten haben Tests.

**Beleg:** Knöpfe `crates/ui/qml/AlbumView.qml:114-125`, `PlaylistView.qml:84-95`, `ArtistView.qml:152-163`; Kopf `AlbumView.qml:168-196`, `PlaylistView.qml:196-224`

### 14. Die gemeinsamen Dateien der Zugfahrt kennen wieder einzelne Welten
Die Küste brachte Regeln mit, die nun im gemeinsamen Teil stehen: wo Masten fehlen, wie der Bahnsteig am Meer aussieht, wo die Straße endet, wie dunkel das Bild entwickelt wird. Auch die Morgenstimmung der Küste läuft durch die Strecke aller Welten. Der PR der Küste änderte deshalb auch Stadt, Bahnsteig und Strecke.

**Was es teurer macht:** jede weitere Welt. Wer eine mit Wasser oder eigenem Boden baut, muss die Ausnahmen von Küste und Stadt verstehen und ergänzen. Der Wegweiser in `ARCHITECTURE.md` nennt diese Stellen nicht.

**Vorschlag:** Jede Welt sagt in ihrer eigenen Datei, was sie will (Masten ja/nein, Bahnsteig offen, Helligkeit, eigener Boden). Der gemeinsame Teil fragt nur noch diese Eigenschaften ab.

**Aufwand:** mittel. **Risiko:** mittel. Für Übergänge und Sprünge gibt es Tests; zusätzlich Bilder vorher und nachher vergleichen. Am besten direkt vor der nächsten Welt.

**Beleg:** `crates/buehne/shaders/ride.wgsl:81`, `:94-95`, `:116`, `:200-203`; `crates/buehne/src/ride/mod.rs:215`, `:223`, `:287`, `:341`, `:360-364`; `crates/buehne/src/ride/track.rs:65`, `:98-100`, `:652-671`

### 15. Neue Maße stehen wieder doppelt in Programm und Grafikprogramm
Das letzte Audit hat dafür einen Weg geschaffen: Rust schreibt die Maße in das Grafikprogramm. Neuere und übersehene Stellen nutzen ihn nicht:
- die Küstenlinie, als ganze Formel
- die Lage der Namen auf der Weltkugel
- Lage und Form der Tischlampe, die sich in der Scheibe spiegelt
- der Platz, den ein Bahnsteig freihält: 27, 27 und 24 Meter als bloße Zahlen
- „Reichweite des Fadenkreuzes“: heißt auf beiden Seiten gleich, meint aber Verschiedenes (24 und 30)

**Was es teurer macht:** Wer die Küste umformt, bekommt Gischt neben den Felsen. Wer die Lampe verschiebt, behält ihr Spiegelbild am alten Ort.

**Vorschlag:** Die Zahlen auf dem vorhandenen Weg übergeben und eines der beiden Fadenkreuz-Maße umbenennen. Für die Küstenlinie gibt Rust die Faktoren der Formel mit.

**Aufwand:** klein. **Risiko:** gering, die Werte bleiben gleich. Für die Namen prüft ein Test nur rechts und links.

**Beleg:** `crates/buehne/src/ride/coast.rs:108` und `shaders/coast.wgsl:20`; `src/globe/labels.rs:128`, `:241` und `shaders/globe.wgsl:39`; `src/ride/carriage.rs:49`, `carriage/table.rs:118` und `shaders/ride.wgsl:296-298`; `ride.wgsl:114`, `coast.wgsl:46`, `mine.wgsl:33`; `src/globe/mod.rs:43` und `globe.wgsl:9`

### 16. Ein großer Teil der Engine wird von klang nicht benutzt
Wolken, Land mit Pflanzen, Schwärme, Figuren, Szenenwechsel und das Greifen mit Maus und Hand sind gebaut und getestet, aber keine Szene des Players benutzt sie. Das sind gut 8.000 von 28.500 Zeilen, dazu gut 8.000 Zeilen Tests und Beispiele. Das letzte Audit nannte das einen Vorrat, auch für die Weltkugel. Die Weltkugel ist jetzt da und braucht nichts davon; nur das Wasser fand mit der Küste einen Nutzer.

**Was es teurer macht:** jeden Umbau an den Zeichenschritten. Die Leitung muss alle Arten mitführen, und ihre Tests laufen jedes Mal mit.

**Vorschlag:** Der Eigentümer entscheidet je Art: Welche geplante Welt oder welches Vorhaben braucht sie? Was keinen Namen bekommt, wird entfernt; die Git-Geschichte behält es.

**Aufwand:** mittel, je Art ein PR. **Risiko:** gering, der Compiler findet Reste.

**Beleg:** Einzige Szenen des Players: `crates/buehne/src/ride/mod.rs:277`, `crates/buehne/src/globe/mod.rs:252`; ungenutzt `src/land.rs`, `src/pass/land.rs`, `src/pass/cloud.rs`, `src/pass/flock.rs`, `src/model/`, `src/stage/change.rs`, `src/glide.rs`, `src/hands.rs`; Leitung `src/pass/painter.rs:34-52`

Abgelehnt: 2026-12-30

### 17. Milkdrops Datei fürs Fenster tut drei Dinge
Sie entscheidet, welches von mehreren Bildern führt, zeichnet und kopiert die Bilder und enthält die Schnittstelle zu C++. Wer führt, wird außerdem an zwei Orten entschieden: zwischen den Fenstern in der Oberfläche, innerhalb eines Fensters hier. Die Liste der Zustände steht dreimal, einmal mit anderem Namen für denselben Zustand (`Resting` und `Starting`).

**Was es teurer macht:** jeden weiteren Ort, an dem Milkdrop erscheint. Diese Datei und ihre Nachbardatei `dance.rs` wurden seit dem letzten Audit je siebenmal geändert, so oft wie kaum etwas in diesem Teil.

**Vorschlag:** Die Wahl des führenden Bildes in eine eigene Datei ohne Grafikkarte ziehen, die Schnittstelle in eine zweite, und den Zustand überall gleich nennen.

**Aufwand:** mittel, meist Verschieben. **Risiko:** gering bis mittel; es gibt viele Tests, auch mit zufälligen Abläufen.

**Beleg:** `crates/ui/src/stage/milk.rs:329` (`lead`), ab `:554` Schnittstelle; `crates/ui/qml/MilkdropState.qml` (`leader`), `MilkdropDisplay.qml:23`, `:54`; `crates/ui/src/milkdrop_item.h:55`; `crates/ui/src/stage/dance.rs` (`Status`)

### 18. Zug und Weltkugel führen dieselbe Buchhaltung je selbst
Beide merken sich, wann das letzte Bild kam, wie lange es dauerte, wie viele es waren und ob ein neues fällig ist. Mehrere Funktionen dafür sind wortgleich.

**Was es teurer macht:** die dritte Szene, die alles noch einmal abschreibt, und jede Änderung am Ruhen des Bildes.

**Vorschlag:** Ein kleiner gemeinsamer Baustein hält diese Werte; die Szene liefert nur, was sie zeigt.

**Aufwand:** klein. **Risiko:** gering, das Ruhen des Zuges ist getestet. Kann bis zur dritten Szene warten.

**Beleg:** `crates/ui/src/stage/train.rs:61-72` und `stage/globe.rs:70-81`; `crates/ui/src/journey.rs:24-27`, `:265` und `crates/ui/src/atlas.rs:35-39`, `:326`

### 19. Das Lesen von der Grafikkarte ist dreimal gebaut
Bühne und Milkdrop messen beide, wie lange ein Bild dauert, mit fast gleichem Code. Milkdrop fragt nach demselben Muster zusätzlich, ob ein Bild schwarz ist.

**Was es teurer macht:** eine Korrektur für eine bestimmte Karte oder eine neue Fassung der Grafikbibliothek, an drei Stellen.

**Vorschlag:** Innerhalb von Milkdrop die zwei Stellen zusammenlegen. Die dritte in der Bühne darf bleiben, weil sich beide laut `ARCHITECTURE.md` nicht kennen sollen.

**Aufwand:** klein. **Risiko:** gering bis mittel, betrifft den Ausfall der Karte; dafür gibt es Tests.

**Beleg:** `crates/milkdrop/src/pace.rs:56-160`, `crates/milkdrop/src/glance.rs:58`, `:165-200`, `crates/buehne/src/timer.rs:8-105`

### 20. Ob die Demo läuft, entscheidet der Dienst an zwei Stellen
Das Startprogramm liest den Schalter `--demo` und wählt danach die Verbindung zum Fenster. Der Kern liest den Schalter später selbst noch einmal und wählt danach die Bibliothek. Die erste Entscheidung wird nicht weitergereicht.

**Was es teurer macht:** Wer die Demo anders startet oder den Schalter umbenennt, muss beide Stellen kennen. Vergisst er den Kern, öffnet die Demo die echte Bibliothek.

**Vorschlag:** Die Entscheidung aus dem Startprogramm an den Kern weitergeben.

**Aufwand:** klein. **Risiko:** gering, `crates/daemon/tests/process.rs` startet den echten Dienst mit der Demo.

**Beleg:** `crates/daemon/src/main.rs:15`, `crates/daemon/src/listen.rs:55`, `crates/daemon/src/lib.rs:31`, `crates/daemon/src/core.rs:687-693`

### 21. Der kleine Test-Server ist mehrfach gebaut
Für Tests gibt es einen gemeinsamen Server, der Anfragen beantwortet. Navidrome-, AudioMuse- und Radio-Browser-Baustein benutzen ihn. Player und Dienst lesen Anfragen in mindestens vier Tests mit eigenem Code.

**Was es teurer macht:** jeden neuen Test, der einen Server braucht.

**Vorschlag:** Den gemeinsamen Server um „antwortet je nach Adresse“ erweitern und diese vier umstellen. Die Tests des Senderempfangs bleiben, sie brauchen einen endlosen Strom.

**Aufwand:** klein bis mittel. **Risiko:** sehr gering, nur Tests.

**Beleg:** gemeinsam `crates/http/src/testing.rs:31`; eigene `crates/player/src/source/tests.rs:65-82`, `crates/player/src/library/report_tests.rs:17`, `crates/player/tests/logging.rs:32`, `crates/daemon/src/core/way.rs:117-143`

### Kleineres
- **Datum lesen steht weiter doppelt:** `crates/daemon/src/views.rs:625`, `crates/player/src/date.rs:33`.
- **Dieselbe Zufallsformel steht weiter dreimal:** `crates/player/src/core/queue.rs:667`, `chooser.rs:246`, `demo/past.rs:63`.
- **Irreführende Meldung bleibt:** Auch bei „Später hören“ steht im Protokoll „queue … not readable“ (`crates/player/src/keep.rs:138`).
- **Veralteter Kommentar:** `crates/ui/src/app/wired.rs:34` nennt `TroubleMessage.qml`, die Sätze stehen in `troubles.js`.
- **`ARCHITECTURE.md:151`** verweist weiter auf Nummern des Audits vom 30.11.2026, die es dort nicht mehr gibt.
- **Zeitanzeige, wieder eine eigene Fassung:** Die Uhr schreibt bei 75 Minuten „75:00“, der Player „1:15:00“ (`crates/ui/qml/ClockDisplay.qml:113-117` neben `time.js:6-14`).
- **„Ist der Player da?“** steht weiter zweimal gleich (`OutputRow.qml:38-39`, `ExclusiveRow.qml:30-31`).
- **Drei ungenutzte Werte** stehen noch da (`modes/Feuer.qml:32`, `:59`, `modes/Fenster.qml:33`).
- **Der Taktschlag** (Wert springt auf 1 und fällt) ist in drei Modi gleich gebaut (`modes/Garten.qml:158-172`, `Bohrkern.qml:234-248`, `DieEine.qml:93-107`).
- **Die Überblendung von 1,5 s** beim Verlassen und Öffnen eines Modus steht im Fenster viermal und im Dienst einmal (`Windows.qml:43`, `ShellWindow.qml:24`, `ModeBar.qml:59`, `PlayerPage.qml:328`; `crates/daemon/src/core/window.rs:13`).
- **Veralteter Kommentar:** Herzen gibt es auch für Künstler (`crates/ui/src/app.rs:401`).
- **„Motion“ heißt dreierlei:** zweimal „darf sich etwas bewegen“ (`ride/track.rs:84`, `atlas/motion.rs:29`), einmal „wie unruhig ist ein Preset“ (`milkdrop/src/shelf.rs:20`).
- **Blick auf die Weltkugel doppelt:** Startblick und Grenzen stehen in Engine und Fenster, mit 88 und 85 Grad (`globe/mod.rs:52`, `atlas/motion.rs:14`).
- **Kürzester Abstand auf der Strecke:** Die Küste hat dafür wieder eine eigene Rechnung (`coast.rs:98` neben `world.rs:124`).
- **Bildformat DDS:** Der Download behält solche Dateien, Milkdrop liest sie nicht (`player/src/presets.rs:47`, `milkdrop/src/textures.rs:16`). Ob die Sammlung welche enthält, habe ich nicht geprüft.

### Dateien nahe der Grenze
Über 700 Zeilen und oft geändert: `crates/ui/src/app.rs` (782, Fund 9), `crates/ui/qml/NowTab.qml` (745, Fund 10), `crates/player/src/runner.rs` (770, Fund 8), `crates/player/src/core.rs` (778), `crates/player/src/lib.rs` (764), `crates/engine/src/decode.rs` (771). Die Testdateien `crates/player/src/core/tests.rs` (799), `crates/navidrome/src/tests.rs` (793) und `crates/buehne/tests/water.rs` (793) beim nächsten Test teilen.

## Sicherheit
Entfällt nach der Regel, weil klang keine Verbindungen von anderen Geräten annimmt. Wegen der ersten Veröffentlichung trotzdem geprüft am 30.12.2026, Stand 1045f2d1: alle Eingänge (darunter Unix-Socket, D-Bus, Antworten der Server, Radiosender, Mediendateien, Presets, Einstellungen), Geheimnisse in Dateien und Git-Geschichte, Auslieferung und Abhängigkeiten.

Behoben: #323 (Bibliotheken mit bekannten Lücken), #328 (Härtung vor der ersten Version).

## Seit dem letzten Audit
Alle 17 Funde vom 27.12.2026 sind behoben (#225 bis #242) und halten am Code. Reste davon sind hier neu gemeldet: Fund 9 (damals 2), Fund 11 (damals 1), Fund 12 (damals 4), Fund 14 (damals 6) und Fund 15 (damals 10). Kleine Reste der damaligen Funde 9 (Abstand auf der Strecke) und 11 (Zeitanzeige der Uhr) stehen unter „Kleineres“. Der damalige Hinweis „Vorrat in der Bühne“ ist jetzt Fund 16.

**Abgelehnt:** Fund 16.
