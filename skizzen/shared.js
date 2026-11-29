// Gemeinsame Basis aller Experimente: Beispielsammlung, Klangerzeuger, Zeichenhilfe.
//
//   Seite ──> KLANG.albums / KLANG.tracks   (stehen für Navidrome + AudioMuse)
//        ──> KLANG.solo(track)              (steht für den Audiostream)
//
// Die Sammlung ist erfunden. Der Klang wird aus den Werten eines Stücks erzeugt
// (Tempo, Energie, Stimmung), damit jedes Experiment hörbar ist, ohne Server.
(function () {
  'use strict';

  // [Künstler, Album, Jahr, Genre, bpm, Energie, Stimmung, Farbton, Jahr der meisten Hördauer, Titel]
  const ROWS = [
    ['Mara Lindqvist', 'Salzwiesen', 2014, 'Ambient', 68, .15, .45, 190, 2020, ['Priel', 'Ebbe, langsam', 'Queller', 'Das Licht über dem Watt']],
    ['Kollektiv Nordhafen', 'Schichtwechsel', 2019, 'Techno', 128, .9, .5, 280, 2022, ['Kran 4', 'Nachtschicht', 'Container', 'Frühbus']],
    ['Tomasz Brenner Trio', 'Halbe Treppe', 1998, 'Jazz', 96, .4, .6, 35, 2017, ['Zwischengeschoss', 'Blau für Hanna', 'Der Hausmeister tanzt', 'Letzte Runde']],
    ['Die Fernen', 'Postkarten ohne Absender', 2007, 'Indie', 118, .65, .7, 10, 2013, ['Bahnsteig 2', 'Wir waren schneller', 'Kleingeld', 'Sommer in der Stadt']],
    ['Ilse Katz', 'Wintergarten', 1983, 'Chanson', 84, .3, .35, 330, 2019, ['Der Mantel meiner Mutter', 'Tee um vier', 'Glashaus', 'Niemand ruft an']],
    ['Okonkwo & Söhne', 'Lagos–Leipzig', 2021, 'Afrobeat', 108, .8, .9, 50, 2024, ['Ankunft', 'Markttag', 'Onkel Emeka', 'Die lange Straße']],
    ['Hohlraum', 'Beton atmet', 2011, 'Post-Rock', 74, .55, .25, 215, 2015, ['Parkdeck', 'Fugen', 'Regen auf Flachdach', 'Abriss']],
    ['Yuki Tanabe', 'Papierlaternen', 2016, 'Klavier', 60, .1, .55, 45, 2016, ['Erste Laterne', 'Fluss bei Nacht', 'Kinderlied ohne Worte', 'Asche und Reis']],
    ['Rostrot', 'Kein Morgen', 1994, 'Punk', 172, .98, .4, 0, 2012, ['Zaun', 'Alles kaputt', 'Dosenbier', 'Drei Akkorde']],
    ['Elena Vargas', 'Las Horas', 2003, 'Folk', 92, .35, .65, 25, 2021, ['La mañana', 'Pan y sal', 'Carta a mi hermano', 'La tarde']],
    ['Sub Rosa Ensemble', 'Vier Räume', 1976, 'Kammermusik', 66, .25, .4, 260, 2023, ['Vorzimmer', 'Bibliothek', 'Küche bei Nacht', 'Dachboden']],
    ['DJ Milchglas', 'Spätkauf', 2022, 'House', 122, .75, .8, 160, 2025, ['Pfandflasche', 'Neonröhre', 'Zwei Uhr dreißig', 'Kassenzettel']],
    ['Aske', 'Under isen', 2009, 'Downtempo', 88, .3, .3, 200, 2018, ['Vinterlys', 'Hull i isen', 'Sakte', 'Tø']],
    ['Hazel & the Low Tide', 'Driftwood Hymns', 2012, 'Americana', 100, .45, .6, 30, 2014, ['Porch Light', 'Salt Road', 'Second Hand Coat', 'Low Tide']],
    ['Brachland', 'Staub', 2018, 'Drone', 54, .6, .1, 300, 2026, ['Halde', 'Staub I', 'Staub II', 'Schacht']],
    ['Les Sœurs Minuit', 'Néon', 1987, 'Synthpop', 116, .7, .75, 310, 2025, ['Minuit', 'Cabine téléphonique', 'Rouge à lèvres', 'Dernier métro']],
  ];

  const clamp = (v, lo = 0, hi = 1) => Math.max(lo, Math.min(hi, v));

  // Kleiner Zufallsgenerator mit festem Startwert: dieselbe Sammlung bei jedem Laden.
  function rng(seed) {
    let s = seed >>> 0;
    return () => {
      s = (s * 1664525 + 1013904223) >>> 0;
      return s / 4294967296;
    };
  }

  const hash = (n) => (Math.imul(n | 0, 2654435761) >>> 0);

  const albums = [];
  const tracks = [];

  ROWS.forEach((row, ai) => {
    const r = rng(ai * 977 + 13);
    const spread = () => r() - .5;

    const album = {
      id: ai, artist: row[0], title: row[1], year: row[2], genre: row[3],
      bpm: row[4], energy: row[5], valence: row[6], hue: row[7], peak: row[8],
      plays: Math.floor(20 + r() * 260),
      last: Math.floor(Math.pow(r(), 1.5) * 800), // Tage seit dem letzten Hören
      tracks: [],
    };

    row[9].forEach((title, ti) => {
      const track = {
        id: tracks.length, nr: ti + 1, title,
        artist: album.artist, album: album.title, albumId: ai,
        year: album.year, genre: album.genre, hue: album.hue,
        bpm: Math.round(album.bpm + spread() * 14),
        energy: clamp(album.energy + spread() * .25),
        valence: clamp(album.valence + spread() * .3),
        dur: 150 + Math.floor(r() * 210),
        root: Math.floor(r() * 12),
      };
      album.tracks.push(track);
      tracks.push(track);
    });

    albums.push(album);
  });

  // Abstand zweier Punkte im Raum Stimmung × Energie (so würde AudioMuse Ähnlichkeit liefern).
  function dist(a, b) {
    return Math.hypot(a.valence - b.valence, a.energy - b.energy);
  }

  function nearest(point, skip = []) {
    let best = null;
    let bestD = Infinity;

    for (const t of tracks) {
      if (skip.includes(t.id)) { continue; }
      const d = dist(t, point);
      if (d < bestD) { bestD = d; best = t; }
    }
    return best;
  }

  // ---- Klang -------------------------------------------------------------

  const MINOR = [0, 2, 3, 5, 7, 8, 10];
  const MAJOR = [0, 2, 4, 5, 7, 9, 11];
  const CHORD_STEPS = [0, 3, 4, 5];
  const LOOKAHEAD_S = .25;
  const TICK_MS = 80;

  let ctx = null;
  let master = null;

  // Browser erlauben Ton erst nach einer Eingabe; jede Seite ruft das im ersten Klick.
  function unlock() {
    if (!ctx) {
      ctx = new (window.AudioContext || window.webkitAudioContext)();
      master = ctx.createGain();
      master.gain.value = .8;
      master.connect(ctx.createDynamicsCompressor()).connect(ctx.destination);
    }
    if (ctx.state === 'suspended') { ctx.resume(); }
    return ctx;
  }

  const unlocked = () => !!ctx && ctx.state === 'running';

  // Eine Stimme spielt ein Stück als Schleife: Fläche, Bass, kleine Melodie, bei viel Energie ein Puls.
  function voice(track, level = 1) {
    unlock();

    const out = ctx.createGain();
    out.gain.value = 0;
    out.connect(master);

    const lowpass = ctx.createBiquadFilter();
    lowpass.type = 'lowpass';
    lowpass.frequency.value = 400 + track.energy * 3200;
    lowpass.connect(out);

    const r = rng(track.id * 7919 + 1);
    const scale = track.valence < .5 ? MINOR : MAJOR;
    const base = 110 * Math.pow(2, track.root / 12);
    const pattern = Array.from({ length: 8 }, () => (r() < .25 ? -1 : Math.floor(r() * 7)));
    const half = 30 / track.bpm;
    const wave = track.energy > .7 ? 'sawtooth' : track.energy > .35 ? 'triangle' : 'sine';

    let step = 0;
    let next = ctx.currentTime + .05;
    let alive = true;

    const pitch = (degree, octave) => base * octave * Math.pow(2, (scale[degree % 7] + (degree >= 7 ? 12 : 0)) / 12);

    function note(freq, at, len, vol, type) {
      const osc = ctx.createOscillator();
      const g = ctx.createGain();
      osc.type = type;
      osc.frequency.value = freq;
      g.gain.setValueAtTime(0, at);
      g.gain.linearRampToValueAtTime(vol, at + .02);
      g.gain.exponentialRampToValueAtTime(.001, at + len);
      osc.connect(g).connect(lowpass);
      osc.start(at);
      osc.stop(at + len + .05);
    }

    function kick(at) {
      const osc = ctx.createOscillator();
      const g = ctx.createGain();
      osc.frequency.setValueAtTime(140, at);
      osc.frequency.exponentialRampToValueAtTime(40, at + .12);
      g.gain.setValueAtTime(.5, at);
      g.gain.exponentialRampToValueAtTime(.001, at + .2);
      osc.connect(g).connect(out);
      osc.start(at);
      osc.stop(at + .25);
    }

    function schedule() {
      if (!alive) { return; }

      while (next < ctx.currentTime + LOOKAHEAD_S) {
        const s = step % 8;

        if (s === 0) {
          const degree = CHORD_STEPS[Math.floor(step / 8) % 4];
          [0, 2, 4].forEach((k) => note(pitch(degree + k, 1), next, half * 8, .07, 'sine'));
          note(pitch(degree, .5), next, half * 4, .16, 'triangle');
        }
        if (pattern[s] >= 0) {
          note(pitch(pattern[s], 2), next, half * (1.2 + (1 - track.energy) * 2), .06 + track.energy * .05, wave);
        }
        if (track.energy > .6 && s % 2 === 0) { kick(next); }

        step++;
        next += half;
      }
    }

    const timer = setInterval(schedule, TICK_MS);
    schedule();
    out.gain.setTargetAtTime(level, ctx.currentTime, .2);

    return {
      track,
      gain(v, slew = .12) { out.gain.setTargetAtTime(v, ctx.currentTime, slew); },
      stop(fade = .6) {
        alive = false;
        clearInterval(timer);
        out.gain.setTargetAtTime(0, ctx.currentTime, fade / 3);
        setTimeout(() => out.disconnect(), fade * 1000 + 400);
      },
    };
  }

  // Rauschen zwischen den Sendern.
  function noise(level = 0) {
    unlock();

    const buf = ctx.createBuffer(1, ctx.sampleRate * 2, ctx.sampleRate);
    const data = buf.getChannelData(0);
    for (let i = 0; i < data.length; i++) { data[i] = Math.random() * 2 - 1; }

    const src = ctx.createBufferSource();
    src.buffer = buf;
    src.loop = true;

    const band = ctx.createBiquadFilter();
    band.type = 'bandpass';
    band.frequency.value = 1800;
    band.Q.value = .4;

    const out = ctx.createGain();
    out.gain.value = level;
    src.connect(band).connect(out).connect(master);
    src.start();

    return { gain(v) { out.gain.setTargetAtTime(v, ctx.currentTime, .05); } };
  }

  let current = null;

  // Genau ein Stück spielt; das vorige blendet aus.
  function solo(track) {
    if (current && current.track === track) { return current; }
    silence();
    current = voice(track);
    return current;
  }

  function silence(fade) {
    if (current) { current.stop(fade); }
    current = null;
  }

  // ---- Zeichenfläche und Kopfzeile ---------------------------------------

  // Hält ein Canvas scharf und ruft draw(ctx, breite, höhe, sekunden) je Bild.
  function canvas(el, draw) {
    const c2d = el.getContext('2d');
    let w = 0;
    let h = 0;

    function fit() {
      const ratio = Math.min(2, window.devicePixelRatio || 1);
      w = el.clientWidth;
      h = el.clientHeight;
      el.width = w * ratio;
      el.height = h * ratio;
      c2d.setTransform(ratio, 0, 0, ratio, 0, 0);
    }

    fit();
    window.addEventListener('resize', fit);

    const start = performance.now();
    (function loop(now) {
      draw(c2d, w, h, (now - start) / 1000);
      requestAnimationFrame(loop);
    })(start);
  }

  const HUD_CSS = `
.kh{position:fixed;z-index:50;top:calc(env(safe-area-inset-top,0px) + 10px);
  left:max(16px,env(safe-area-inset-left,0px));right:max(16px,env(safe-area-inset-right,0px));
  display:flex;justify-content:space-between;align-items:flex-start;gap:12px;
  font:12px/1.5 ui-monospace,'JetBrains Mono','Fira Code',Consolas,monospace;pointer-events:none}
.kh>*{pointer-events:auto}
.kh a,.kh summary{color:inherit;text-decoration:none;opacity:.7;padding:4px 0;cursor:pointer}
.kh a:hover,.kh a:focus-visible,.kh summary:hover,.kh details[open] summary{opacity:1}
.kh a:focus-visible,.kh summary:focus-visible{outline:1px solid currentColor;outline-offset:3px}
.kh details{max-width:min(38ch,72vw);text-align:right}
.kh summary{list-style:none}
.kh summary::-webkit-details-marker{display:none}
.kh div{margin-top:6px;padding:12px 14px;text-align:left;background:var(--hud-bg,#141312);color:var(--hud-fg,#ebdbb2)}
.kh p{margin:0}
.kh p+p{margin-top:8px;opacity:.75}`;

  // Rückweg zur Übersicht und der Gedanke hinter dem Experiment.
  function hud(nr, name, thought, needs) {
    const style = document.createElement('style');
    style.textContent = HUD_CSS;
    document.head.appendChild(style);

    const bar = document.createElement('nav');
    bar.className = 'kh';
    bar.innerHTML = `<a href="index.html">← Experimente</a>
<details><summary>${nr} ${name} · Gedanke</summary><div><p>${thought}</p><p>Braucht: ${needs}</p></div></details>`;
    document.body.appendChild(bar);
  }

  window.KLANG = { albums, tracks, clamp, rng, hash, dist, nearest, unlock, unlocked, voice, noise, solo, silence, canvas, hud };
})();
