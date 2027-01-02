# Changelog

## [0.2.0] — 2027-01-02

### English

klang for every day: one place for your headphones, transitions that stay in tune, a search that
forgives typos, and a look back that counts what you heard in every app.

#### New

- Headphones have a place of their own in the settings and a button in the player: how you listen, crossfeed, the sound profile and head tracking.
- Head tracking with a webcam, off by default: the music stays in the room while you turn your head. Set the middle, watch it work, switch it with one press. The pictures are neither kept nor sent.
- An equalizer for each output device, and ready-made profiles for your headphones from OPRA, found by name or read from a file. A profile plays about as loud as none. OPRA is asked only after you agree.
- "Next" on the beat: with Smart Mix on, the next song comes in on a bar or in a short blend instead of cutting the song off.
- Where two songs clash in key, the next one may come in a semitone higher or lower and glides back to its own pitch.
- Klangzauber: room, concert hall, old record or dream over your music, with one slider.
- Pause internet radio and wind it back, up to two hours.
- Listening history day by day, and "On this day" on the start page.
- Playlists: a smooth order in which each song leads into the next, and suggestions that fit.
- A running waveform that shows the bars and the transition to come.
- The signal path: a badge says whether the sound reaches the output unchanged, and if not, why.
- Smaller things: time left, ready-made colour schemes, internet radios in your own order, a tap that plays only that song if you like, and a limit on pictures per second for 3D scenes and Milkdrop.

#### Improved

- The search finds songs despite typos, half words and a different order, also while the server is away.
- Looking back, the start page, Sonar, Core sample and Hall of years count all plays Navidrome knows, also from your phone.
- Transitions change the tempo without changing the pitch, and glide back slowly to the song's own tempo.
- klang finds the first beat of the bar and the key right more often, and notices when the beat is unsure. Then it only crossfades instead of mixing on the beat.
- "Next" during a transition only fades out the old song instead of skipping one.
- Long lists scroll smoothly and have a scroll bar you can see.
- The settings open faster.
- In narrow windows buttons wrap instead of reaching past the edge.
- Space works whatever has the keyboard focus.
- Songs you heard while Navidrome was away are reported later.
- Lyrics, time and modes follow what you hear, also with the delay of Bluetooth headphones.
- "Connect" reads the settings file and the key store anew; no restart needed.
- The settings say when Navidrome is readable in your network over http, and offer https where your server leads there.
- The way between two songs can also come from a Navidrome plugin, such as Musicgraph, which goes by what is heard together.
- Milkdrop's full screen keeps the screen on while something plays.

#### Fixed

- Seeking during a transition no longer brings the old song back.
- The analysis of beats no longer crashes on slow songs.
- No more click between gapless songs whose sample rate the output has to convert.
- A broken float file no longer stops playback.

#### Note

- Crossfeed now belongs to the headphones and works only with "Listen on: Headphones"; the default is "Speakers". If you used it in 0.1, switch to "Headphones" once after the update. That also turns on spatial hearing: sounds a mode puts at a place come binaurally from there.
- Listening history and the counts of other apps need Navidrome 0.64 or later. Over http klang asks first, because its sign-in sends your password readable.
- klang works out the beats of your songs anew, in the background.
- Tested on NVIDIA graphics only; AMD and Intel are untested.

### Deutsch

klang für jeden Tag: ein Platz für deine Kopfhörer, Übergänge ohne schiefe Töne, eine Suche, die
Tippfehler verzeiht, und ein Rückblick, der zählt, was du in allen Programmen gehört hast.

#### Neu

- Kopfhörer haben einen eigenen Bereich in den Einstellungen und einen Knopf im Player: Hörweise, Crossfeed, Klangprofil und Headtracking.
- Headtracking mit der Webcam, anfangs aus: Die Musik bleibt im Raum stehen, wenn du den Kopf drehst. Mitte einstellen, zusehen, mit einem Klick an- und ausschalten. Die Bilder werden weder gespeichert noch gesendet.
- Ein Equalizer je Ausgabegerät und fertige Profile für deine Kopfhörer aus OPRA, nach Namen gesucht oder aus einer Datei. Ein Profil spielt etwa so laut wie ohne. OPRA wird erst gefragt, wenn du zustimmst.
- „Weiter“ im Takt: Mit Smart Mix setzt der nächste Song auf einem Taktanfang ein oder blendet kurz über, statt den laufenden abzuschneiden.
- Passen zwei Songs in der Tonart nicht, kann der nächste einen Halbton höher oder tiefer einsetzen und gleitet dann auf seine eigene Tonhöhe zurück.
- Klangzauber: Zimmer, Konzertsaal, alte Platte oder Traum über deiner Musik, mit einem Regler.
- Internetradio anhalten und zurückspulen, bis zu zwei Stunden.
- Hörverlauf Tag für Tag und „An diesem Tag“ auf der Startseite.
- Playlists: eine glatte Reihenfolge, in der jeder Song in den nächsten führt, und passende Vorschläge.
- Eine laufende Wellenform, die die Takte und den nächsten Übergang zeigt.
- Der Signalweg: Ein Abzeichen sagt, ob der Ton unverändert ankommt, und wenn nicht, warum.
- Kleineres: Restzeit, fertige Farbschemata, Internetradios in eigener Reihenfolge, ein Tipp spielt auf Wunsch nur diesen Song, und eine Grenze für Bilder je Sekunde bei 3D-Szenen und Milkdrop.

#### Verbessert

- Die Suche findet Songs trotz Tippfehlern, halber Wörter und anderer Reihenfolge, auch wenn der Server weg ist.
- Rückblick, Startseite, Echolot, Bohrkern und Flur der Jahre zählen alle Wiedergaben, die Navidrome kennt, auch vom Handy.
- Übergänge ändern das Tempo, ohne die Tonhöhe zu verändern, und gleiten langsam auf das eigene Tempo des Songs zurück.
- klang findet den Taktanfang und die Tonart öfter richtig und merkt, wenn der Takt unsicher ist. Dann blendet es nur über, statt im Takt zu mischen.
- „Weiter“ während eines Übergangs blendet nur den alten Song aus, statt einen zu überspringen.
- Lange Listen rollen flüssig und haben einen sichtbaren Scrollbalken.
- Die Einstellungen öffnen schneller.
- In schmalen Fenstern brechen Knöpfe um, statt über den Rand zu stehen.
- Die Leertaste bedient, was den Tastaturfokus hat.
- Songs, die du ohne Verbindung zu Navidrome gehört hast, werden nachgemeldet.
- Liedtext, Zeit und Modi richten sich nach dem, was du hörst, auch bei der Verzögerung von Bluetooth-Kopfhörern.
- „Verbinden“ liest Einstellungsdatei und Schlüsselspeicher neu; ein Neustart ist nicht mehr nötig.
- Die Einstellungen sagen, wenn Navidrome über http im Netz lesbar ist, und bieten https an, wo dein Server dorthin führt.
- Den Weg zwischen zwei Songs kann auch ein Plugin in Navidrome suchen, etwa Musicgraph nach dem, was zusammen gehört wird.
- Das Vollbild von Milkdrop hält den Bildschirm an, solange etwas spielt.

#### Behoben

- Spulen während eines Übergangs holt den alten Song nicht mehr zurück.
- Die Taktanalyse stürzt bei langsamen Songs nicht mehr ab.
- Kein Knacken mehr zwischen lückenlosen Songs, deren Abtastrate umgerechnet wird.
- Eine kaputte Float-Datei hält die Wiedergabe nicht mehr an.

#### Hinweis

- Crossfeed gehört jetzt zu den Kopfhörern und wirkt nur bei „Hören über: Kopfhörer“; voreingestellt ist „Lautsprecher“. Wer ihn in 0.1 benutzt hat, stellt nach dem Update einmal auf „Kopfhörer“ um. Damit geht auch das räumliche Hören an: Klänge, die ein Modus an einen Ort setzt, kommen binaural von dort.
- Hörverlauf und die Zahlen anderer Programme brauchen Navidrome ab 0.64. Über http fragt klang vorher, weil die Anmeldung dein Passwort lesbar sendet.
- klang berechnet die Takte deiner Songs im Hintergrund neu.
- Nur auf NVIDIA-Grafik geprüft; AMD und Intel sind ungetestet.

[Compare 0.1.0 … 0.2.0](https://github.com/shrippen/klang/compare/v0.1.0...v0.2.0)

## [0.1.0] — 2026-12-30

### English

The first public version of klang, an early preview: a music player for your Navidrome
library, for every day and with over 30 other ways of listening.

#### New

- Everyday player with search, albums, playlists, listening statistics and a booklet of a song's credits, so klang can be your only player.
- The music keeps playing when the window is closed; miniplayer from the panel, media keys and Plasma's media controls (MPRIS).
- Over 30 modes, among them Weather, Garden, Sound map, Sonar and Loom: pages that are each their own idea of listening.
- Gapless playback, crossfade or a mix on the beat, so one song leads into the next; albums in order stay gapless.
- ReplayGain per track or album, or "Smart", which keeps an album's own loudness and levels mixed lists.
- Equalizer, compressor, crossfeed, upmix to 2.1 up to 7.1 and a device for klang alone; binaural hearing on headphones for modes that place sounds around you.
- A DJ, off by default, puts guest songs into your queue, in six modes from Explorer to Bridge.
- The internet radios of your Navidrome server, with the title the station names.
- Milkdrop visualizations, also full screen.
- Radio globe: find radio stations of the world on a globe, by search or at random, and keep the ones you like. Radio Browser is asked only after you agree; every station you listen to sees your IP address.

#### Note

- An early preview: expect rough edges, above all in the modes.
- Needs a Navidrome server. AudioMuse-AI is optional; without it many modes, similar songs, search by description and paths are missing.
- A package for Arch Linux (x86_64), installed with `pacman -U`; no automatic update.
- Tested on NVIDIA graphics only; AMD and Intel are untested.

### Deutsch

Die erste öffentliche Version von klang, eine frühe Vorschau: ein Musikplayer für deine
Navidrome-Sammlung, für jeden Tag und mit über 30 weiteren Arten zu hören.

#### Neu

- Player für jeden Tag mit Suche, Alben, Playlists, Hörstatistik und einem Beiheft mit den Mitwirkenden eines Songs, damit klang dein einziger Player sein kann.
- Die Musik läuft weiter, wenn das Fenster zu ist; Miniplayer aus der Leiste, Medientasten und Plasmas Mediensteuerung (MPRIS).
- Über 30 Modi, darunter Wetter, Garten, Klangkarte, Echolot und Webstuhl: Seiten, die je eine eigene Idee vom Hören sind.
- Lückenlose Wiedergabe, Überblenden oder ein Übergang im Takt, damit ein Song in den nächsten führt; Alben in ihrer Reihenfolge bleiben lückenlos.
- ReplayGain je Stück oder Album oder „Smart“: Das Album behält seine eigene Lautheit, gemischte Listen werden angeglichen.
- Equalizer, Kompressor, Crossfeed, Upmix auf 2.1 bis 7.1 und ein Gerät für klang allein; binaurales Hören auf Kopfhörern für Modi, die Klänge um dich herum setzen.
- Ein DJ, anfangs aus, setzt Gast-Songs in deine Schlange, in sechs Modi vom Entdecker bis zur Brücke.
- Die Internetradios deines Navidrome-Servers, mit dem Titel, den der Sender nennt.
- Milkdrop-Visualisierungen, auch als Vollbild.
- Radio-Globus: Sender aus aller Welt auf einer Kugel finden, auch per Suche oder Zufall, und die guten merken. Radio Browser wird erst gefragt, wenn du zustimmst; jeder Sender, den du hörst, sieht deine IP-Adresse.

#### Hinweis

- Eine frühe Vorschau: Rechne mit Ecken und Kanten, vor allem in den Modi.
- Braucht einen Navidrome-Server. AudioMuse-AI ist freigestellt; ohne fehlen viele Modi, ähnliche Songs, die Suche nach Beschreibung und die Wege.
- Ein Paket für Arch Linux (x86_64), installiert mit `pacman -U`; keine automatischen Updates.
- Nur auf NVIDIA-Grafik geprüft; AMD und Intel sind ungetestet.
