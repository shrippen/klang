#!/usr/bin/env python3
"""Makes the place names klang ships for internet radios (crates/radiobrowser/data).

From GeoNames (https://download.geonames.org/export/dump/, CC BY 4.0): cities15000.txt and
alternateNamesV2.txt, admin1CodesASCII.txt and countryInfo.txt; from Natural Earth (public domain,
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
# The one country whose states are told apart by Natural Earth.
STATES_OF = "US"
# A list entry names a region in one of these or in a language of its country.
AREA_LANGUAGES = {"de", "en"}


def quoted(text):
    return json.dumps(text, ensure_ascii=False)


def features(folder, name):
    return json.loads((folder / name).read_text())["features"]


def languages(folder):
    """country -> the languages its regions may be named in."""
    spoken = {}
    for line in (folder / "countryInfo.txt").read_text().splitlines():
        if line.startswith("#"):
            continue
        cell = line.split("\t")
        own = {language.split("-")[0] for language in cell[15].split(",")[:4]}
        spoken[cell[0]] = AREA_LANGUAGES | own
    return spoken


def name_area(area, cell, spoken):
    """One of GeoNames' other names, `cell`, of an area."""
    if cell[2] not in spoken.get(area["code"][:2], AREA_LANGUAGES):
        return
    area["also"].add(cell[3])
    if cell[2] == "de" and (cell[4] == "1" or "german" not in area):
        area["german"] = cell[3].removeprefix("Provinz ")


def alternates(folder, wanted, areas):
    """geonameid -> (name, preferred) in German; fills each area's other names."""
    found = {}
    spoken = languages(folder)
    with open(folder / "alternateNamesV2.txt", encoding="utf-8") as table:
        for line in table:
            cell = line.rstrip("\n").split("\t")
            if len(cell) < 8:
                continue
            if cell[1] in areas:
                name_area(areas[cell[1]], cell, spoken)
            if cell[2] != "de" or cell[1] not in wanted:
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


def read_areas(folder):
    """geonameid -> the first-level area (Land, community, region) of that id."""
    areas = {}
    for line in (folder / "admin1CodesASCII.txt").read_text().splitlines():
        code, name, plain, gid = line.split("\t")
        areas[gid] = {"code": code, "name": name, "also": {name, plain}}
    return areas


def area_lines(areas, towns):
    """An area's light stands where its people are."""
    sums = collections.defaultdict(lambda: [0.0, 0.0, 0.0])
    for town in towns:
        weight = max(int(town[14]), 1)
        entry = sums[f"{town[8]}.{town[10]}"]
        entry[0] += float(town[4]) * weight
        entry[1] += float(town[5]) * weight
        entry[2] += weight

    lines = []
    for area in sorted(areas.values(), key=lambda area: area["code"]):
        if area["code"] not in sums:
            continue
        lat, lon, weight = sums[area["code"]]
        also = ", ".join(quoted(n) for n in sorted(area["also"] - {area["name"]}))
        lines.append(f"  {quoted(area['code'])}: {{name: {quoted(area['name'])}, "
                     f"german: {quoted(area.get('german', area['name']))}, "
                     f"at: [{lat / weight:.3f}, {lon / weight:.3f}], also: [{also}]}}\n")
    return lines


def main(folder):
    towns = [line.split("\t") for line in (folder / "cities15000.txt").read_text().splitlines()]
    areas = read_areas(folder)
    german = alternates(folder, {town[0] for town in towns}, areas)
    OUT.mkdir(parents=True, exist_ok=True)

    rows = []
    for town in towns:
        gid, name, lat, lon, code, area, people = (town[i] for i in (0, 1, 4, 5, 8, 10, 14))
        people = int(people)
        local, preferred = german.get(gid, (name, False))
        if not (preferred or people >= BIG):
            local = name
        row = [quoted(name), f"{float(lat):.3f}", f"{float(lon):.3f}", quoted(code), quoted(area), str(people // 1000)]
        if local != name:
            row.append(quoted(local))
        rows.append(f"- [{', '.join(row)}]\n")
    header = "# name, latitude, longitude, country, area, thousands of people, German name if other.\n"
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
        # Natural Earth calls the capital's district like the state.
        german = "Washington, D.C." if p["iso_3166_2"] == "US-DC" else p["name_de"]
        lines.append(f"  {quoted(p['name'])}: {{german: {quoted(german)}, "
                     f"at: [{p['latitude']:.3f}, {p['longitude']:.3f}]}}\n")
    lines.append("# Regions of the other countries: from GeoNames, CC BY 4.0.\nareas:\n")
    lines.extend(area_lines(areas, towns))
    (OUT / "regions.yaml").write_text("".join(lines))
    for path in sorted(OUT.iterdir()):
        print(path.name, path.stat().st_size)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
