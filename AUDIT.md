# Code-Audit klang, 30.11.2026, Stand 1abdb8a

## Urteil
klang ist gut wartbar. Die Bausteine sind sauber getrennt (Klangverarbeitung, Wiedergabe, die beiden Server, Haptik, Player, Oberfläche), keine Datei und keine Funktion überschreitet die Grenzen der Strukturprüfung, und die unteren Bausteine haben Tests. Die Schwächen liegen in der Mitte, zwischen Player und Oberfläche. Dort werden die Einstellungen an zwei Stellen gehalten, die Server auf zwei Wegen geprüft, und der Teil, der entscheidet, was als Nächstes spielt, hat keine Tests. Dazu kommen kleine Doppelungen, die schnell zu beheben sind. Dies ist das erste Audit, einen Vergleich gibt es noch nicht.

## Kennzahlen
| | letztes Audit | jetzt |
|---|---|---|
| Quelldateien | | 95 |
| Einträge in der Bestandsliste | | 0 |
| größte Datei (Zeilen) | | 671 (`crates/player/src/worker.rs`) |
| längste Funktion (Zeilen) | | 57 (`Player::with_library`) |

Die Strukturprüfung nennt als längste Stelle 64 Zeilen in `crates/ui/src/app.rs:100`. Das ist keine Funktion, sondern die Liste der Befehle, die die Oberfläche aufrufen kann; das Messwerkzeug liest sie falsch.

## Funde

### 1. Die Einstellungen liegen zweimal im Speicher, und nur ein Teil wird abgeglichen
Die Oberfläche hält eine eigene Fassung der Einstellungen, und der Player hält eine zweite. Ändert jemand auf der Einstellungsseite etwas, gibt die Oberfläche nur Lautstärke, Klang und Mischung an den Player weiter. Die Lautheitsangleichung bleibt im Player auf dem alten Wert, bis klang neu startet. Gespeichert wird sie trotzdem, also sieht die Einstellung richtig aus und wirkt nicht. Das Gleiche gilt für die Adresse der Haptik: Der Player schreibt sie in seine Fassung, die niemand mehr liest. Wer eine neue Einstellung einführt, muss an drei Stellen daran denken: an der Oberfläche, an einem neuen Befehl an den Player und an dessen Ablaufschleife (Worker-Thread). Vergisst er eine, merkt es niemand.
Vorschlag: Der Player besitzt die Einstellungen allein und nimmt Änderungen mit einem einzigen Befehl entgegen. Die Oberfläche liest sie von dort und speichert nur.
Aufwand klein bis mittel. Risiko mittel: Für das Zusammenspiel von Oberfläche und Player gibt es nur Tests für das Lesen und Schreiben der Datei.
Beleg: `crates/ui/src/core.rs:69`, `crates/ui/src/core.rs:390-405`, `crates/player/src/lib.rs:128`, `crates/player/src/lib.rs:284-301`, `crates/player/src/worker.rs:202-204`, `crates/player/src/worker.rs:547`, `crates/ui/qml/SettingsPage.qml:208`.

### 2. Ob die Server antworten, wird auf zwei Wegen geprüft
Die Oberfläche prüft Navidrome und AudioMuse-AI mit eigenem Code, der die Verbindungen selbst aufbaut und jede Fehlerart einzeln benennt („falsche Adresse“, „Passwort abgelehnt“ …). Die Kommandozeile (`klang check`) nimmt einen zweiten Weg über die Bibliothek. Dort sind die Fehler schon zu bloßem Text geworden, und die Arten lassen sich nicht mehr unterscheiden. Auch die Verbindungsdaten für Navidrome werden an beiden Stellen getrennt zusammengestellt, und beide Stellen behandeln eine leere Adresse verschieden: Die eine kürzt Leerzeichen, die andere nicht. Wer eine Fehlermeldung verbessert oder einen dritten Server anbindet, muss beide Wege ändern und gleich halten.
Vorschlag: Die Bibliothek behält die Fehlerart, statt sie in Text umzuwandeln, und bietet die eine Prüfung an. Oberfläche und Kommandozeile rufen beide diese Prüfung auf.
Aufwand klein. Risiko gering: Für die Prüfung der Oberfläche gibt es drei Tests, für die Server-Bausteine viele.
Beleg: `crates/player/src/connect.rs:35-79`, `crates/player/src/library.rs:22-29`, `crates/player/src/library.rs:44-50`, `crates/player/src/library.rs:72-85`, `crates/player/src/library.rs:129-143`, `crates/klang/src/main.rs:87-89`.

### 3. Die Kalenderrechnung steht dreimal im Repo
Aus einer Zahl von Tagen ein Jahr machen, aus einem Datum Tage seit 1970 machen und „heute“ bestimmen (im Demo über `DEMO_TODAY` festgelegt): Das ist dreimal gebaut, in der Hörgeschichte, in der Anzeige der Oberfläche und in der Demo-Welt. Zwei der Kopien sind Zeile für Zeile gleich. Wer etwa die Zeitzone berücksichtigen will, muss drei Stellen finden.
Vorschlag: eine kleine Datumsdatei im Player, die alle drei benutzen.
Aufwand klein. Risiko gering: Die Jahresrechnung der Hörgeschichte hat einen Test, die anderen Kopien haben keinen.
Beleg: `crates/player/src/history.rs:110-128`, `crates/ui/src/views.rs:138-184`, `crates/player/src/demo/world.rs:87-100`, `crates/player/src/demo/world.rs:199-233`.

### 4. Der Ablauf der Mischplanung ist doppelt, die Ausgabe wird zweimal eingerichtet
Wie ein Übergang entsteht (Ende von A und Anfang von B auf Takte prüfen, planen, sonst überblenden), steht einmal für die Wiedergabe und ein zweites Mal fast gleich für den Kommandozeilenbefehl `mix`. Dazu gibt es zwei gleichnamige Aufzählungen „Anfang/Ende“ in zwei Bausteinen, die hin und her übersetzt werden. Auch die Einstellungen für die Audioausgabe werden an zwei Stellen gleich zusammengesetzt. Wer an der Planung etwas ändert, ändert sie leicht nur für einen der beiden Wege.
Vorschlag: Den Planungsschritt einmal schreiben und von beiden Wegen aus aufrufen. Die Einstellungen für die Ausgabe an einer Stelle aus den Einstellungen bilden.
Aufwand klein. Risiko mittel: Die Planung des Players hat keine Tests, die Planung selbst (smartmix) hat viele.
Beleg: `crates/player/src/mixer.rs:52-90`, `crates/player/src/mixer.rs:119-148`, `crates/player/src/mixer.rs:158-162`, `crates/engine/src/excerpt.rs:21`, `crates/smartmix/src/analysis.rs:17`, `crates/player/src/lib.rs:148-153`, `crates/player/src/offline.rs:18-23`.

### 5. Jede Abfrage der Bibliothek ist für Demo und Server von Hand verzweigt, in zwei Formen
Die Bibliothek fragt in 17 Funktionen einzeln ab, ob das Demo läuft oder die echten Server. Bei Navidrome-Abfragen geschieht das als Fallunterscheidung, bei AudioMuse-AI als Sprung am Anfang. Fehlt die Demo-Abzweigung, fällt das nicht auf. Ein Beispiel gibt es schon: Das Demo meldet, AudioMuse-AI sei vorhanden, aber die Mischplanung über den Server endet im Demo jedes Mal mit „nicht eingerichtet“. Jede neue Abfrage muss zweimal geschrieben werden, und nichts erzwingt das.
Vorschlag: eine gemeinsame Schnittstelle für die Herkunft der Musik mit zwei Umsetzungen (Server, Demo). Dann meldet der Compiler eine vergessene Funktion.
Aufwand mittel. Risiko mittel: Die Demo-Seite hat neun Tests, die Bibliothek selbst hat keinen.
Beleg: `crates/player/src/library.rs:53-60`, `crates/player/src/library.rs:145-150`, `crates/player/src/library.rs:220-226`, `crates/player/src/library.rs:229-235`, `crates/player/src/library.rs:287-289`.

### 6. Die Schichten im README stimmen nicht ganz mit dem Code überein
Das Schaubild im README zeigt einen Stapel, in dem jede Schicht nur die darunter benutzt. Tatsächlich sind die Typen der Klangverarbeitung (Mischplan, Pegel, Klangeinstellungen) das gemeinsame Vokabular von fünf Bausteinen: Player, AudioMuse-AI, smartmix und Haptik benutzen sie direkt. Außerdem reicht der Player das ganze Haptik-Modul an die Oberfläche durch, und die Oberfläche liest die Geräteliste selbst daraus. Wer neuen Code einordnet, findet im README keine Antwort, was erlaubt ist. Eine `ARCHITECTURE.md` gibt es nicht.
Vorschlag: `ARCHITECTURE.md` anlegen, die die Klangverarbeitung als gemeinsames Vokabular ausweist, und die Geräteliste über den Player anbieten statt das Haptik-Modul durchzureichen.
Aufwand klein. Risiko gering.
Beleg: `README.md:7-21`, `crates/player/src/lib.rs:27`, `crates/player/src/lib.rs:32`, `crates/ui/src/views.rs:6`, `crates/ui/src/views.rs:84-95`, `crates/ui/src/core.rs:221`, `crates/audiomuse/Cargo.toml`, `crates/haptik/Cargo.toml`, `crates/smartmix/Cargo.toml`.

### 7. Die Teile, die die Wiedergabe steuern, haben keine Tests
Ungetestet sind: die Ablaufschleife des Players, die das nächste Lied wählt, veraltete Ergebnisse verwirft, einen zu spät fertigen Plan in eine Überblendung verwandelt und nach der Last.fm-Regel meldet, dass ein Lied gehört wurde; die Steuerung des Übergangs in der Wiedergabe; die Bibliothek mit ihrem Zwischenspeicher; und die Auswahlregeln (Liste, Radio, Pfad, Zufall). Das sind die Stellen, an denen die Funde 1, 4 und 5 umbauen. Ohne Tests merkt dabei niemand, wenn ein Übergang bricht.
Vorschlag: zuerst Tests für den Player über die Demo-Bibliothek und ein stummes Ausgabegerät (`KLANG_DEVICE=alsa:null`, das gibt es schon), die Verhalten prüfen: nächstes Lied, Skip, Pause, gemeldetes Hören.
Aufwand mittel. Risiko: Die Tests sind selbst die Absicherung.
Beleg: `crates/player/src/worker.rs:475-541`, `crates/player/src/worker.rs:440-455`, `crates/engine/src/render.rs:322-463`, `crates/player/src/library.rs:297-337`, `crates/player/src/chooser.rs:28-107`.

### 8. Mischplaner und Haptik sind Kopien aus den kopuz-Repos, nicht geteilt
Die Takterkennung (`kopuz-beat`) wird mit dem Nachbar-Repo geteilt. Der Mischplaner und die Haptik-Anbindung dagegen sind kopiert und laufen jetzt in zwei Repos getrennt weiter. Rund 1.800 Zeilen sind fast gleich: Planung, Phrasen, Taktraster, Tonarten sowie WebSocket, Protokoll und Testhilfen. In der Planung unterscheidet sich nur der Name eines Typs. Ein Fehler, der in kopuz-smartmix oder kopuz-buttplug behoben wird, bleibt in klang bestehen, und umgekehrt.
Vorschlag: Die Teile, die nicht vom Gastprogramm abhängen, als eigene Bausteine teilen, wie schon bei `kopuz-beat`: den Planer mit einem gemeinsamen Plan-Typ, dazu WebSocket und Buttplug-Protokoll.
Aufwand groß, über mehrere Repos. Risiko gering: Beide Seiten haben viele Tests.
Beleg: `crates/smartmix/src/plan.rs` (12 von 576 Zeilen anders als `../kopuz-smartmix/src/plan.rs`), `crates/smartmix/src/phrase.rs` und `crates/smartmix/src/grid.rs` (gleich), `crates/haptik/src/ws.rs` (15 von 566 anders als `../kopuz-buttplug/src/ws.rs`), `crates/haptik/src/protocol.rs` (15 von 361), `crates/haptik/src/testkit.rs` (25 von 197), `Cargo.toml:27`.

### Bestandsliste
Die Bestandsliste (`structure.baseline`) enthält keinen Eintrag, nur die zwei Ausnahmen für die Skizzen und die Kante-Kopie. Hier gibt es nichts aufzuteilen.

## Seit dem letzten Audit
Dies ist das erste Audit; es gibt noch keine behobenen, offenen oder abgelehnten Funde.
