# Alpen: Vorbild und Stand vom 01.01.2027

- Das Vorbild des Eigentümers für die Güte (nicht für Aufbau, Inhalt oder Perspektive) liegt nur
  lokal auf Geralt: `~/.cache/claude/klang/referenz/alpen-vorbild.jpg`. Nicht ins Repo legen, es
  wird öffentlich gespiegelt.
- `205s-vorher.jpg`: vor der Arbeit am Look. `030s-ohne-luft.jpg`: mit neuem Fels und Wald, noch
  ohne beleuchtete Luft.
- `030s.jpg`, `128s.jpg`, `205s.jpg`: mit beleuchteter Luft, Engine-Bilder aus dem Abteil
  (ohne Grafikkarte gerechnet, vor der tieferen Schattenkarte in 4e7dbcb5).
- `lied.yaml`: das erfundene Lied dieser Bilder.

Bilder neu rechnen (`s30`: nur Abteil, `30`: auch von außen) und Kosten messen:

```sh
cargo run --release -p klang-buehne --example alps -- skizzen/alpen/lied.yaml at ORDNER s30 128.6 205
cargo run --release -p klang-buehne --example alps -- skizzen/alpen/lied.yaml cost
```

Plan und Stand: Issue #166.
