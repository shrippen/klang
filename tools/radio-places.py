#!/usr/bin/env python3
"""Makes the place names klang ships for internet radios (crates/radiobrowser/data).

From GeoNames (https://download.geonames.org/export/dump/, CC BY 4.0): cities15000.txt and
alternateNamesV2.txt; from Natural Earth (public domain,
github.com/nvkelso/natural-earth-vector/geojson): ne_50m_admin_0_countries.geojson and
ne_50m_admin_1_states_provinces.geojson. Unpacked into one folder, then:

    python3 tools/radio-places.py <folder>
"""
import collections
import json
import math
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "crates" / "radiobrowser" / "data"
EARTH_KM = 6371.0
# Smaller towns get a German name only where GeoNames marks it as the preferred one: the
# others are often of long ago.
BIG = 100_000
# The one country whose states are told apart.
STATES_OF = "US"


def quoted(text):
    return json.dumps(text, ensure_ascii=False)


def features(folder, name):
    return json.loads((folder / name).read_text())["features"]


def german_names(folder, wanted):
    """geonameid -> (name, preferred) in German."""
    found = {}
    with open(folder / "alternateNamesV2.txt", encoding="utf-8") as table:
        for line in table:
            cell = line.rstrip("\n").split("\t")
            if len(cell) < 8 or cell[2] != "de" or cell[1] not in wanted:
                continue
            preferred, short, colloquial, historic = (cell[i] == "1" for i in (4, 5, 6, 7))
            if short or colloquial or historic:
                continue
            if cell[1] not in found or (preferred and not found[cell[1]][1]):
                found[cell[1]] = (cell[3], preferred)
    return found


def ring_middle(ring):
    """Centroid (lat, lon) and area in square degrees of latitude of a polygon's outline."""
    area = x = y = 0.0
    for (ax, ay, *_), (bx, by, *_) in zip(ring, ring[1:]):
        cross = ax * by - bx * ay
        area += cross
        x += (ax + bx) * cross
        y += (ay + by) * cross
    if abs(area) < 1e-9:
        return (ring[0][1], ring[0][0]), 0.0
    lat, lon = y / (3 * area), x / (3 * area)
    return (lat, lon), abs(area / 2) * math.cos(math.radians(lat))


def countries(folder):
    best = {}
    for feature in features(folder, "ne_50m_admin_0_countries.geojson"):
        p, g = feature["properties"], feature["geometry"]
        code = p["ISO_A2_EH"]
        if code == "-99":
            continue
        polygons = [g["coordinates"]] if g["type"] == "Polygon" else g["coordinates"]
        parts = [ring_middle(polygon[0]) for polygon in polygons]
        area = sum(a for _, a in parts)
        if code in best and best[code][0] >= area:
            continue
        largest = max(parts, key=lambda part: part[1])
        whole = tuple(sum(m[i] * a for m, a in parts) / (area or 1) for i in (0, 1))
        size = math.sqrt(largest[1]) * math.radians(1) * EARTH_KM
        middles = [largest[0], whole, (p["LABEL_Y"], p["LABEL_X"])]
        best[code] = (area, p["NAME_EN"], p["NAME_DE"], (p["LABEL_Y"], p["LABEL_X"]), size, middles)
    return best


def main(folder):
    towns = [line.split("\t") for line in (folder / "cities15000.txt").read_text().splitlines()]
    german = german_names(folder, {town[0] for town in towns})
    OUT.mkdir(parents=True, exist_ok=True)

    rows = []
    largest = collections.defaultdict(lambda: (0, None))
    for town in towns:
        gid, name, lat, lon, code, people = (town[i] for i in (0, 1, 4, 5, 8, 14))
        people = int(people)
        local, preferred = german.get(gid, (name, False))
        if not (preferred or people >= BIG):
            local = name
        row = [quoted(name), f"{float(lat):.3f}", f"{float(lon):.3f}", quoted(code), str(people // 1000)]
        if local != name:
            row.append(quoted(local))
        rows.append(f"- [{', '.join(row)}]\n")
        if people >= largest[code][0]:
            largest[code] = (people, (float(lat), float(lon)))
    header = "# name, latitude, longitude, country, thousands of people, German name if other.\n"
    credit = "# From GeoNames (https://www.geonames.org), CC BY 4.0. Made by tools/radio-places.py.\n"
    (OUT / "towns.yaml").write_text(header + credit + "".join(rows))

    lines = ["# Made by tools/radio-places.py from Natural Earth (public domain).\n",
             "# Where a country's light stands, how wide it is (km) and where its middle may be.\n",
             "countries:\n"]
    for code, (_, name, local, light, size, middles) in sorted(countries(folder).items()):
        points = ", ".join(f"[{a:.3f}, {b:.3f}]" for a, b in middles)
        lines.append(f"  {quoted(code)}: {{name: {quoted(name)}, german: {quoted(local)}, "
                     f"at: [{light[0]:.3f}, {light[1]:.3f}], size: {size:.0f}, middles: [{points}]}}\n")
    lines.append("# The states of the USA, by the name Radio Browser gives them.\nstates:\n")
    for feature in features(folder, "ne_50m_admin_1_states_provinces.geojson"):
        p = feature["properties"]
        if p["iso_a2"] != STATES_OF:
            continue
        lines.append(f"  {quoted(p['name'])}: {{german: {quoted(p['name_de'])}, "
                     f"at: [{p['latitude']:.3f}, {p['longitude']:.3f}]}}\n")
    (OUT / "regions.yaml").write_text("".join(lines))
    for path in sorted(OUT.iterdir()):
        print(path.name, path.stat().st_size)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
