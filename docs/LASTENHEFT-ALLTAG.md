# Lastenheft: klang im Alltag

Vom Eigentümer ausgewählt am 11.12.2026. Die Umsetzung kommt später; hier steht nur, was
gewünscht ist, nicht wann und wie.

**Ziel:** ein kleiner Player für den Alltag, eher minimalistisch, der zugleich Spielwiese für
die experimentellen Modi bleibt.

Bedienbare Entwürfe und der Vergleich mit Feishin, Kopuz, Plexamp und Roon:
<https://claude.ai/artifact/VJDMRsDsi1gUqe31gy3cKC> (privat). „Vorhanden“ meint den Stand von
klang am 11.12.2026.

## Entwürfe

### Nehmen

| Nr. | Entwurf | Idee |
|---|---|---|
| 2 | Karte | Schmales Fenster: Cover, Song, die Warteschlange dahinter; Aufteilung siehe Hauptfenster unten. |
| 3 | Suchzeile | Ein Feld für Songs, Alben, Künstler und Modi; Befehle mit `>`. |
| 4 | Plattenregal | Alben als Buchrücken; eines ziehen spielt es ganz, lückenlos, danach Stille. |
| 5 | Drei Platten | Drei vorgeschlagene Alben mit Begründung: oft gehört, lange her, kaum bekannt. |
| 6 | Sender | Drehregler über feste Ausschnitte der Bibliothek, läuft endlos. |
| 7 | Weiterhören | Mehrere angefangene Alben und Radios, jedes merkt sich seine Stelle. |
| 8 | Tagesband | Warteschlange als Zeitachse mit Uhrzeiten; das Ende lässt sich verschieben. |
| 10 | Plasma-Widget | Symbol in der Kontrollleiste mit Steuerung zum Ausklappen. |
| 11 | Drehbühne | Der laufende Song geht in einen Modus mit; für die Warteschlange gilt die Entscheidung unten. |
| 13 | Beiheft | Mitwirkende und Jahrzehnte als Verweise zu weiteren Platten. |

### Vielleicht

- 12 Programmzettel: das Album als reine Schrift, ohne Cover.

### Weglassen

- 1 Leiste, 9 Drei Spalten, 14 Fokus

## Muss

- Weiter und Zurück (teilweise vorhanden)
- Warteschlange ansehen und ändern (teilweise vorhanden)
- Warteschlange beim Neustart behalten
- Lückenlose Wiedergabe (vorhanden)
- Alben nie überblenden
- Lautheit angleichen (ReplayGain) (vorhanden)
- Suche nach Songs, Alben, Künstlern (teilweise vorhanden)
- Cover
- Alben nach Neu, Oft, Zuletzt (teilweise vorhanden)
- Radio ab einem Song (vorhanden)
- Musik läuft nach der Liste weiter, außer im Plattenregal (4) (vorhanden)
- Ähnlichkeit nach Klang statt Tags (vorhanden)
- Favorit setzen
- Gehörtes an den Server melden (vorhanden)
- Sterne vergeben
- Farben aus dem Cover
- Songtexte, mitlaufend
- Medientasten und Plasma-Steuerung (MPRIS)
- Gehörtes lokal behalten (teilweise vorhanden)
- Spielen, während noch geladen wird
- Navidrome und OpenSubsonic (vorhanden)
- Experimentelle Modi (vorhanden)
- Laufenden Song in einen Modus mitnehmen (teilweise vorhanden)
- Zurück zur wartenden Warteschlange
- Weiterlaufen ohne Fenster
- Mitwirkende, alles verlinkt

## Soll

- „Als Nächstes“ getrennt vom Rest
- Ersetzen rückgängig machen
- Mischen und Wiederholen (teilweise vorhanden)
- Schlafzeit, auch bis Songende (teilweise vorhanden)
- Warteschlange mit dem Server abgleichen
- Ausgabegerät wählen (teilweise vorhanden)
- Überblenden (vorhanden)
- Taktgenaue Übergänge (vorhanden)
- Equalizer (teilweise vorhanden)
- Exklusivmodus
- Transkodieren, Bitrate wählen
- Signalweg anzeigen
- Befehlspalette
- Kleine Startseite
- Künstlerseite
- Lange nicht gehört (teilweise vorhanden)
- Filtern und mehrstufig sortieren
- Radio ab Album oder Künstler
- Radio nach Stimmung oder Jahrzehnt (teilweise vorhanden)
- Playlists abspielen
- Hörstatistik (teilweise vorhanden)
- Intelligente Playlists
- Wellenform als Suchleiste
- Wort für Wort, Übersetzung, Umschrift
- Visualisierungen (vorhanden)
- Kleines Fenster
- Tastenkürzel im Fenster

## Kann

- Verlauf in der Warteschlange (teilweise vorhanden)
- Warteschlange als Playlist sichern
- Tempo ändern (teilweise vorhanden)
- Kompressor für leises Hören (vorhanden)
- Kopfhörer: Crossfeed und räumlich (vorhanden)
- Hochmischen auf 2.1 bis 7.1 (vorhanden)
- Genres
- Filter merken und wieder abrufen
- Merkliste „später hören“
- Klangpfad zwischen zwei Songs (vorhanden)
- Mix aus mehreren Songs oder Künstlern
- DJ, der Passendes einstreut
- Suche mit einem Satz (vorhanden)
- Song in Playlist legen
- Playlists verwalten
- Eigene Farbthemen (teilweise vorhanden)
- Meldung bei neuem Song
- Fernsteuerung
- DLNA und Sonos
- Gemeinsam hören
- Alben gezielt offline nehmen
- Offline-Modus
- Internetradio
- Klänge an Orten im Raum (vorhanden)
- Haptik (vorhanden)

## Nein

- Ordneransicht
- Tags und Cover bearbeiten
- Freigabelinks
- CDs einlesen, YouTube laden
- Globale Tastenkürzel
- Discord-Status
- Mehrere Server
- Jellyfin
- Lokale Ordner, Netzlaufwerke
- Streamingdienste

## Entscheidungen des Eigentümers (11.12.2026)

- „Weiterlaufen ohne Fenster“ ist Muss, das Plasma-Widget (10) braucht es.
- „Mitwirkende, alles verlinkt“ ist Muss, es ist der Kern des Beihefts (13).
- **Warteschlange beim Moduswechsel:**
  - Jeder Modus hält die Warteschlange, wenn es möglich ist: Sie spielt dort weiter.
  - Verträgt sich das Konzept eines Modus nicht mit ihr, behält er nur den laufenden Song;
    die Warteschlange wartet.
  - Beim Wechsel ins Hauptfenster oder zu einem Modus, der die Warteschlange hält, wird zu ihr
    zurückgeblendet.
- **Gestaltung:** Kante-Grundsatz „Cyberpunk 2077, aber warm“: harte Kanten und Science-Fiction,
  dabei menschlich, warm und nahbar.
- **Hauptfenster:** ein normaler Player, angelehnt an die untersuchten (Feishin, Kopuz, Plexamp,
  Roon), als ein Fenster mit zwei Breiten
  (Entwurf: <https://claude.ai/artifact/9u1doftHrreqhfd9DuMDAu>, privat):
  - Schmal ist es die Karte: großes Cover, Steuerung und die Reiter Jetzt, Liste, Suchen,
    Alben und Modi; die Farben kommen aus dem Cover.
  - Breiter gezogen öffnet sich rechts ein zweiter Bereich, die Karte bleibt links stehen.
  - Der zweite Bereich hat oben das Suchfeld, darunter die Bibliothek, die Modi und einen Start
    mit Weiterhören (7) und Vorschlägen (5).
- **Neue Modi:** Block (Alben als Wohnhaus), Theke (Gespräch) und Linie (Warteschlange als
  Bahnstrecke). Sie stammen aus fünf ersten Entwürfen für das Hauptfenster
  (<https://claude.ai/artifact/3yMsb4whKF7kygGo5xd1ic>, privat); die beiden anderen, Band
  (Kassette) und Scanner, fallen weg.

## Offen

- Ersetzt die Linie das Tagesband (8) und der Block das Plattenregal (4), oder wird beides gebaut?
- Wie kommt man im schmalen Fenster zu Weiterhören (7) und Vorschlägen (5)?
