#!/usr/bin/env python3
"""Makes the map the globe of the stage ships (crates/buehne/data/globe).

From Natural Earth (public domain, https://www.naturalearthdata.com), in one folder:
  github.com/nvkelso/natural-earth-vector/geojson: ne_10m_land, ne_10m_minor_islands,
  ne_10m_lakes, ne_10m_coastline, ne_50m_admin_0_boundary_lines_land (.geojson)
  SR_50M.zip (shaded relief, 1:50m), unpacked: SR_50M.tif
Then (needs numpy, scipy, Pillow):

    python3 tools/globe-map.py <folder>

Writes:
  face0..5.png  the faces of a cube round the earth, gray and alpha, FACE pixels square:
                gray the distance to the coast in pixels (land positive, 128 the coast, 0 and
                255 are REACH off), alpha the relief (128 flat).
  coasts.bin, borders.bin
                lines on the unit ball: "KLN1", u32 lines, u32 points, then per line a u32 of
                its points and each point as three i16 (x, y up, z; 32767 is 1). Little
                endian. The build checks this (`globe/map.rs`).
"""
import json
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import distance_transform_edt, map_coordinates

OUT = Path(__file__).resolve().parent.parent / "crates" / "buehne" / "data" / "globe"
Image.MAX_IMAGE_PIXELS = None
FACE = 1024  # pixels to each side of a face
OVER = 2  # computed this much finer
PAD = 48  # fine pixels beyond the edges, so distances agree across faces
REACH = 16.0  # picture pixels the distance field reaches, as in globe/map.rs
MASK_W = 16384
MAGIC = b"KLN1"
ONE = 32767
LAKE_RANK = 3  # lakes up to this scalerank are water, with a shore
STEP = np.radians(0.5)  # no chord longer: it would dip below the ball
# How far a thinned line may stray, in radii.
COAST_STRAY = 0.00012
BORDER_STRAY = 0.0003
# Each face: the way to its middle, to its right, and downwards (x, y up, z).
FACES = [((1, 0, 0), (0, 0, -1), (0, -1, 0)), ((-1, 0, 0), (0, 0, 1), (0, -1, 0)),
         ((0, 1, 0), (1, 0, 0), (0, 0, 1)), ((0, -1, 0), (1, 0, 0), (0, 0, -1)),
         ((0, 0, 1), (1, 0, 0), (0, -1, 0)), ((0, 0, -1), (-1, 0, 0), (0, -1, 0))]


def geo(folder, name):
    return json.loads((folder / f"{name}.geojson").read_text())["features"]


def polygons(feature):
    g = feature["geometry"]
    return [g["coordinates"]] if g["type"] == "Polygon" else g["coordinates"]


def lines(feature):
    g = feature["geometry"]
    if g["type"].endswith("Polygon"):
        return [ring for poly in polygons(feature) for ring in poly]
    return [g["coordinates"]] if g["type"] == "LineString" else g["coordinates"]


def wet(lake):
    return lake.get("scalerank", 9) <= LAKE_RANK


def land_mask(folder):
    size = (MASK_W, MASK_W // 2)
    img = Image.new("L", size, 0)
    draw = ImageDraw.Draw(img)

    def flat(ring):
        return [((lon + 180) / 360 * size[0], (90 - lat) / 180 * size[1]) for lon, lat, *_ in ring]

    for f in geo(folder, "ne_10m_land") + geo(folder, "ne_10m_minor_islands"):
        for poly in polygons(f):
            draw.polygon(flat(poly[0]), fill=255)
            for hole in poly[1:]:
                draw.polygon(flat(hole), fill=0)
    for f in geo(folder, "ne_10m_lakes"):
        if wet(f["properties"]):
            for poly in polygons(f):
                draw.polygon(flat(poly[0]), fill=0)
    return np.asarray(img, dtype=np.float32) / 255


def faces(folder):
    land = land_mask(folder)
    tif = next(folder.rglob("SR_50M.tif"))
    relief = np.asarray(Image.open(tif).convert("L"), dtype=np.float32) / 255
    level = float(np.median(relief[::37, ::37]))
    n = FACE * OVER + 2 * PAD
    # Equal angles: s runs -1..1 over the face's 90 degrees.
    s = ((np.arange(n) + 0.5 - PAD) / (FACE * OVER)) * 2 - 1
    t = np.tan(s * np.pi / 4)
    u, v = np.meshgrid(t, t)
    for k, (m, right, down) in enumerate(FACES):
        d = np.array(m)[None, None] + u[..., None] * np.array(right) + v[..., None] * np.array(down)
        d /= np.linalg.norm(d, axis=-1, keepdims=True)
        lat = np.degrees(np.arcsin(np.clip(d[..., 1], -1, 1)))
        lon = np.degrees(np.arctan2(-d[..., 2], d[..., 0]))

        def sample(a):
            h, w = a.shape
            at = [(90 - lat) / 180 * h - 0.5, (lon + 180) / 360 * w - 0.5]
            return map_coordinates(a, at, order=1, mode="grid-wrap")

        here = sample(land)
        inside = here > 0.5
        far = np.where(inside, distance_transform_edt(inside) - 0.5, 0.5 - distance_transform_edt(~inside))
        # At the coast the mask's own coverage says it finer.
        far = np.where(np.abs(far) < 1, here - 0.5, far) / OVER
        high = np.clip((sample(relief) - level) * 2.2 * here, -0.5, 0.5)

        def byte(a):
            a = a[PAD:-PAD, PAD:-PAD].reshape(FACE, OVER, FACE, OVER).mean(axis=(1, 3))
            return (np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)

        face = np.stack([byte(0.5 + far / (2 * REACH)), byte(0.5 + high)], axis=-1)
        Image.fromarray(face, "LA").save(OUT / f"face{k}.png", optimize=True)
        print("face", k, (OUT / f"face{k}.png").stat().st_size // 1024, "KiB")


def thinned(points, stray):
    """Douglas-Peucker on unit vectors."""
    keep = np.zeros(len(points), bool)
    keep[0] = keep[-1] = True
    stack = [(0, len(points) - 1)]
    while stack:
        a, b = stack.pop()
        if b - a < 2:
            continue
        chord = points[b] - points[a]
        rel = points[a + 1:b] - points[a]
        length = np.dot(chord, chord)
        along = np.clip(rel @ chord / length, 0, 1) if length > 0 else np.zeros(len(rel))
        off = np.linalg.norm(rel - along[:, None] * chord, axis=1)
        i = int(off.argmax())
        if off[i] > stray:
            keep[a + 1 + i] = True
            stack += [(a, a + 1 + i), (a + 1 + i, b)]
    return points[keep]


def on_ball(line):
    a = np.radians(np.array([p[:2] for p in line], dtype=np.float64))
    lon, lat = a[:, 0], a[:, 1]
    return np.stack([np.cos(lat) * np.cos(lon), np.sin(lat), -np.cos(lat) * np.sin(lon)], axis=1)


def split(points):
    out = [points[:1]]
    for a, b in zip(points[:-1], points[1:]):
        n = max(1, int(np.ceil(np.linalg.norm(b - a) / STEP)))
        share = (np.arange(1, n + 1) / n)[:, None]
        p = a + (b - a) * share
        out.append(p / np.linalg.norm(p, axis=1, keepdims=True))
    return np.concatenate(out)


def line_file(folder, name, sources, stray):
    data, count, total = bytearray(), 0, 0
    for source, wanted in sources:
        for f in geo(folder, source):
            if not wanted(f["properties"]):
                continue
            for line in lines(f):
                if len(line) < 2:
                    continue
                p = on_ball(line)
                if len(p) > 2 and np.linalg.norm(p.max(0) - p.min(0)) < stray * 3:
                    continue
                p = split(thinned(p, stray))
                data += struct.pack("<I", len(p)) + np.round(p * ONE).astype("<i2").tobytes()
                count += 1
                total += len(p)
    head = MAGIC + struct.pack("<II", count, total)
    (OUT / f"{name}.bin").write_bytes(head + bytes(data))
    print(name, count, "lines", total, "points", len(data) // 1024, "KiB")


def main():
    folder = Path(sys.argv[1])
    OUT.mkdir(parents=True, exist_ok=True)
    faces(folder)
    line_file(folder, "coasts", [("ne_10m_coastline", lambda p: True),
                                 ("ne_10m_lakes", wet)],
              COAST_STRAY)
    line_file(folder, "borders", [("ne_50m_admin_0_boundary_lines_land", lambda p: True)],
              BORDER_STRAY)


if __name__ == "__main__":
    main()
