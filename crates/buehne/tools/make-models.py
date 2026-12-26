#!/usr/bin/env python3
"""Writes the test models into tests/models/: no foreign files. Run it from anywhere.

box.glb     a red cube and a green glowing one under a moved and scaled parent
card.glb    a square with an embedded picture
tube.glb    a tube of two bones; clips "straight" and "bend"
figure.glb  a person of eleven bones; clips "walk", "dance", "idle"
"""
import json
import math
import struct
import zlib
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "tests" / "models"
FLOAT, UBYTE, USHORT = 5126, 5121, 5123
ARRAY, ELEMENT = 34962, 34963
FORMS = {FLOAT: "f", UBYTE: "B", USHORT: "H"}
KINDS = {1: "SCALAR", 3: "VEC3", 4: "VEC4", 16: "MAT4"}


class Glb:
    def __init__(self):
        self.blob = bytearray()
        self.gltf = {"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": []}],
                     "nodes": [], "meshes": [], "materials": [], "accessors": [],
                     "bufferViews": []}

    def view(self, data, target=None):
        self.blob += bytes(-len(self.blob) % 4)
        view = {"buffer": 0, "byteOffset": len(self.blob), "byteLength": len(data)}
        if target:
            view["target"] = target
        self.blob += data
        self.gltf["bufferViews"].append(view)
        return len(self.gltf["bufferViews"]) - 1

    def accessor(self, rows, kind=FLOAT, target=None, normalized=False):
        rows = [r if isinstance(r, (list, tuple)) else [r] for r in rows]
        flat = [v for r in rows for v in r]
        data = struct.pack("<%d%s" % (len(flat), FORMS[kind]), *flat)
        entry = {"bufferView": self.view(data, target), "componentType": kind,
                 "count": len(rows), "type": KINDS[len(rows[0])]}
        if normalized:
            entry["normalized"] = True
        if kind == FLOAT:
            entry["min"] = [min(r[i] for r in rows) for i in range(len(rows[0]))]
            entry["max"] = [max(r[i] for r in rows) for i in range(len(rows[0]))]
        self.gltf["accessors"].append(entry)
        return len(self.gltf["accessors"]) - 1

    def material(self, colour, rough=0.8, metal=0.0, glow=None, strength=1.0, picture=None):
        pbr = {"baseColorFactor": [*colour, 1.0], "roughnessFactor": rough,
               "metallicFactor": metal}
        if picture is not None:
            pbr["baseColorTexture"] = {"index": picture}
        entry = {"pbrMetallicRoughness": pbr}
        if glow:
            entry["emissiveFactor"] = list(glow)
            entry["extensions"] = {
                "KHR_materials_emissive_strength": {"emissiveStrength": strength}}
            self.gltf["extensionsUsed"] = ["KHR_materials_emissive_strength"]
        self.gltf["materials"].append(entry)
        return len(self.gltf["materials"]) - 1

    def primitive(self, shape, material, bones=None):
        at, normal, uv, order = shape
        attributes = {"POSITION": self.accessor(at, target=ARRAY),
                      "NORMAL": self.accessor(normal, target=ARRAY)}
        if uv:
            attributes["TEXCOORD_0"] = self.pairs(uv)
        if bones:
            joints, weights = bones
            attributes["JOINTS_0"] = self.accessor(joints, UBYTE, ARRAY)
            attributes["WEIGHTS_0"] = self.accessor(weights, UBYTE, ARRAY, normalized=True)
        return {"attributes": attributes, "material": material,
                "indices": self.accessor(order, USHORT, ELEMENT)}

    def pairs(self, rows):
        data = struct.pack("<%df" % (len(rows) * 2), *[v for r in rows for v in r])
        self.gltf["accessors"].append({"bufferView": self.view(data, ARRAY),
                                       "componentType": FLOAT, "count": len(rows),
                                       "type": "VEC2"})
        return len(self.gltf["accessors"]) - 1

    def mesh(self, primitives):
        self.gltf["meshes"].append({"primitives": primitives})
        return len(self.gltf["meshes"]) - 1

    def node(self, name, parent=None, **fields):
        self.gltf["nodes"].append({"name": name, **fields})
        at = len(self.gltf["nodes"]) - 1
        if parent is None:
            self.gltf["scenes"][0]["nodes"].append(at)
        else:
            self.gltf["nodes"][parent].setdefault("children", []).append(at)
        return at

    def clip(self, name, seconds, keys, tracks):
        """`tracks`: (node, path, function of the phase 0..1)."""
        times = [seconds * i / keys for i in range(keys + 1)]
        entry = {"name": name, "samplers": [], "channels": []}
        input_ = self.accessor(times)
        for node, path, value in tracks:
            output = self.accessor([value(i / keys % 1.0) for i in range(keys + 1)])
            entry["samplers"].append(
                {"input": input_, "output": output, "interpolation": "LINEAR"})
            entry["channels"].append(
                {"sampler": len(entry["samplers"]) - 1,
                 "target": {"node": node, "path": path}})
        self.gltf.setdefault("animations", []).append(entry)

    def write(self, name):
        self.blob += bytes(-len(self.blob) % 4)
        self.gltf["buffers"] = [{"byteLength": len(self.blob)}]
        text = json.dumps(self.gltf, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        total = 12 + 8 + len(text) + 8 + len(self.blob)
        data = struct.pack("<4sII", b"glTF", 2, total)
        data += struct.pack("<I4s", len(text), b"JSON") + text
        data += struct.pack("<I4s", len(self.blob), b"BIN\0") + bytes(self.blob)
        (OUT / name).write_bytes(data)
        print(name, len(data))


def cube(side):
    at, normal, order = [], [], []
    h = side / 2
    for axis in range(3):
        for sign in (1, -1):
            n = [0, 0, 0]
            n[axis] = sign
            u, v = [0, 0, 0], [0, 0, 0]
            u[(axis + 1) % 3] = sign
            v[(axis + 2) % 3] = 1
            first = len(at)
            for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                at.append([h * (n[i] + a * u[i] + b * v[i]) for i in range(3)])
                normal.append(n)
            order += [first + k for k in (0, 1, 2, 0, 2, 3)]
    return at, normal, None, order


def across(axis):
    """The unit way along `axis`, and two more at right angles to it and each other."""
    long = math.sqrt(sum(v * v for v in axis))
    up = [v / long for v in axis]
    side = [1, 0, 0] if abs(up[0]) < 0.9 else [0, 0, 1]
    dot = sum(a * b for a, b in zip(side, up))
    one = [s - dot * u for s, u in zip(side, up)]
    size = math.sqrt(sum(v * v for v in one))
    one = [v / size for v in one]
    two = [one[1] * up[2] - one[2] * up[1], one[2] * up[0] - one[0] * up[2],
           one[0] * up[1] - one[1] * up[0]]
    return up, one, two


def bands(rows, sides):
    """The triangles between `rows` rings of `sides` + 1 corners each."""
    order = []
    row = sides + 1
    for r in range(rows - 1):
        for s in range(sides):
            a = r * row + s
            order += [a, a + row + 1, a + 1, a, a + row, a + row + 1]
    return order


def rounded(low, high, radius, sides=9, caps=2, rings=1):
    """An upright capsule from `low` to `high` (points), round ends of `radius`."""
    axis = [b - a for a, b in zip(low, high)]
    up, one, two = across(axis)
    # (share of the way, how far along the normal's tilt)
    stack = [(0.0, -math.pi / 2 * (1 - i / caps)) for i in range(caps)]
    stack += [(i / rings, 0.0) for i in range(rings + 1)]
    stack += [(1.0, math.pi / 2 * (i + 1) / caps) for i in range(caps)]
    at, normal = [], []
    for share, tilt in stack:
        for s in range(sides + 1):
            turn = 2 * math.pi * s / sides
            out = [math.cos(turn) * a + math.sin(turn) * b for a, b in zip(one, two)]
            n = [o * math.cos(tilt) + u * math.sin(tilt) for o, u in zip(out, up)]
            at.append([low[i] + axis[i] * share + n[i] * radius for i in range(3)])
            normal.append(n)
    return at, normal, None, bands(len(stack), sides)


def turn(axis, angle):
    q = [0.0, 0.0, 0.0, math.cos(angle / 2)]
    q[axis] = math.sin(angle / 2)
    return q


def both(a, b):
    """The turn `b`, then `a`."""
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return [aw * bx + ax * bw + ay * bz - az * by,
            aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw,
            aw * bw - ax * bx - ay * by - az * bz]


def box():
    glb = Glb()
    red = glb.material((0.8, 0.02, 0.02))
    green = glb.material((0.02, 0.02, 0.02), glow=(0.0, 1.0, 0.1), strength=4.0)
    root = glb.node("root", translation=[1, 0, 0], scale=[2, 2, 2])
    glb.node("cube", root, translation=[0, 0.5, 0],
             mesh=glb.mesh([glb.primitive(cube(0.5), red)]))
    glb.node("lamp", root, translation=[-1, 0.5, 0],
             mesh=glb.mesh([glb.primitive(cube(0.25), green)]))
    glb.write("box.glb")


def png(width, height, pixel):
    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data
                + struct.pack(">I", zlib.crc32(kind + data)))
    rows = b"".join(b"\0" + b"".join(bytes(pixel(x, y)) for x in range(width))
                    for y in range(height))
    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head)
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def card():
    """A square of 2 m facing +z; its picture blue left, yellow right."""
    glb = Glb()
    data = png(16, 16, lambda x, y: (20, 40, 230, 255) if x < 8 else (240, 210, 20, 255))
    glb.gltf["images"] = [{"bufferView": glb.view(data), "mimeType": "image/png"}]
    glb.gltf["textures"] = [{"source": 0}]
    white = glb.material((1, 1, 1), picture=0)
    at = [[-1, 0, 0], [1, 0, 0], [1, 2, 0], [-1, 2, 0]]
    uv = [[0, 1], [1, 1], [1, 0], [0, 0]]
    shape = (at, [[0, 0, 1]] * 4, uv, [0, 1, 2, 0, 2, 3])
    glb.node("card", mesh=glb.mesh([glb.primitive(shape, white)]))
    glb.write("card.glb")


def weighted(shape, weigh):
    """`weigh(point)` -> [(bone, share), ...]: the bytes of JOINTS_0 and WEIGHTS_0."""
    joints, weights = [], []
    for point in shape[0]:
        pairs = (weigh(point) + [(0, 0.0)] * 4)[:4]
        bytes_ = [round(share * 255) for _, share in pairs]
        bytes_[0] += 255 - sum(bytes_)
        joints.append([bone for bone, _ in pairs])
        weights.append(bytes_)
    return joints, weights


def blend(height, at, soft, below, above):
    share = min(max((height - at) / soft * 0.5 + 0.5, 0.0), 1.0)
    return [(above, share), (below, 1.0 - share)]


def tube():
    glb = Glb()
    skin = glb.material((0.7, 0.5, 0.15), rough=0.5)
    shape = rounded((0, 0.15, 0), (0, 1.85, 0), 0.15, rings=16)
    bones = weighted(shape, lambda p: blend(p[1], 1.0, 0.25, 0, 1))
    mesh = glb.mesh([glb.primitive(shape, skin, bones)])
    low = glb.node("low")
    high = glb.node("high", low, translation=[0, 1, 0])
    glb.node("tube", mesh=mesh, skin=0)
    inverse = [[1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, -y, 0, 1] for y in (0, 1)]
    glb.gltf["skins"] = [{"joints": [low, high], "inverseBindMatrices": glb.accessor(inverse)}]
    glb.clip("straight", 1.0, 2, [(high, "rotation", lambda p: turn(2, 0.0))])
    bent = lambda p: turn(2, -math.pi / 2 * (1 - abs(2 * p - 1)))
    glb.clip("bend", 2.0, 8, [(high, "rotation", bent)])
    glb.write("tube.glb")


# name, parent, where the joint is (from the ground, facing +z)
BONES = [
    ("hips", None, (0, 0.92, 0)),
    ("chest", "hips", (0, 1.10, 0)),
    ("head", "chest", (0, 1.52, 0)),
    ("thigh.l", "hips", (0.11, 0.90, 0)),
    ("shin.l", "thigh.l", (0.11, 0.49, 0)),
    ("thigh.r", "hips", (-0.11, 0.90, 0)),
    ("shin.r", "thigh.r", (-0.11, 0.49, 0)),
    ("arm.l", "chest", (0.25, 1.42, 0)),
    ("fore.l", "arm.l", (0.29, 1.13, 0)),
    ("arm.r", "chest", (-0.25, 1.42, 0)),
    ("fore.r", "arm.r", (-0.29, 1.13, 0)),
]


def parts():
    """material, shape, how it is weighted."""
    place = {name: i for i, (name, _, _) in enumerate(BONES)}
    one = lambda name: lambda p: [(place[name], 1.0)]
    knee = lambda up, down, y: lambda p: blend(p[1], y, 0.08, place[down], place[up])
    out = [
        ("shirt", rounded((0, 1.00, 0), (0, 1.34, 0), 0.165, sides=12, caps=3, rings=3),
         lambda p: blend(p[1], 1.10, 0.14, place["hips"], place["chest"])),
        ("trousers", rounded((-0.07, 0.92, 0), (0.07, 0.92, 0), 0.13), one("hips")),
        ("skin", rounded((0, 1.66, 0), (0, 1.70, 0), 0.14, sides=14, caps=4), one("head")),
        ("hair", rounded((0, 1.726, -0.036), (0, 1.732, -0.036), 0.15, sides=12, caps=3), one("head")),
        ("hair", rounded((-0.05, 1.68, 0.132), (-0.05, 1.70, 0.132), 0.016, sides=6, caps=2),
         one("head")),
        ("hair", rounded((0.05, 1.68, 0.132), (0.05, 1.70, 0.132), 0.016, sides=6, caps=2),
         one("head")),
        ("skin", rounded((0, 1.45, 0), (0, 1.55, 0), 0.05, sides=8, caps=2), one("chest")),
    ]
    for side, x in (("l", 1), ("r", -1)):
        out += [
            ("trousers", rounded((0.11 * x, 0.88, 0), (0.11 * x, 0.49, 0), 0.08, rings=3),
             knee("thigh." + side, "shin." + side, 0.49)),
            ("trousers", rounded((0.11 * x, 0.49, 0), (0.11 * x, 0.10, 0), 0.066, rings=3),
             knee("thigh." + side, "shin." + side, 0.49)),
            ("shoe", rounded((0.11 * x, 0.065, -0.02), (0.11 * x, 0.065, 0.13), 0.065),
             one("shin." + side)),
            ("shirt", rounded((0.23 * x, 1.40, 0), (0.29 * x, 1.13, 0), 0.062, rings=3),
             knee("arm." + side, "fore." + side, 1.13)),
            ("skin", rounded((0.29 * x, 1.13, 0), (0.32 * x, 0.86, 0), 0.047, rings=3),
             knee("arm." + side, "fore." + side, 1.13)),
        ]
    return out


def walking(place):
    wave = lambda p, shift=0.0: math.sin(2 * math.pi * (p + shift))
    hips = lambda p: [0, 0.905 + 0.028 * math.cos(4 * math.pi * p), 0]
    tracks = [(place["hips"], "translation", hips),
              (place["chest"], "rotation",
               lambda p: both(turn(0, 0.06), turn(1, 0.12 * wave(p)))),
              (place["head"], "rotation", lambda p: turn(1, -0.09 * wave(p)))]
    for side, shift in (("l", 0.0), ("r", 0.5)):
        # Forwards is a turn about x below zero.
        tracks += [
            (place["thigh." + side], "rotation",
             lambda p, s=shift: turn(0, -0.55 * wave(p, s))),
            (place["shin." + side], "rotation",
             lambda p, s=shift: turn(0, 0.15 + 0.85 * max(0.0, wave(p, s + 0.22)) ** 2)),
            (place["arm." + side], "rotation",
             lambda p, s=shift: turn(0, 0.45 * wave(p, s))),
            (place["fore." + side], "rotation",
             lambda p, s=shift: turn(0, -0.35 - 0.2 * max(0.0, -wave(p, s)))),
        ]
    return tracks


def dancing(place):
    """Four beats: a dip on each, arms up left and right in turn."""
    beat = lambda p: abs(math.sin(4 * math.pi * p))
    sway = lambda p: math.sin(2 * math.pi * p)
    tracks = [
        (place["hips"], "translation",
         lambda p: [0.09 * sway(p), 0.92 - 0.07 * (1 - beat(p)), 0]),
        (place["hips"], "rotation", lambda p: turn(1, 0.35 * sway(p))),
        (place["chest"], "rotation", lambda p: turn(2, -0.16 * sway(p))),
        (place["head"], "rotation", lambda p: turn(0, 0.22 * (1 - beat(p)))),
    ]
    for side, x in (("l", 1), ("r", -1)):
        lift = lambda p, x=x: 0.5 + 0.5 * math.sin(2 * math.pi * p) * x
        dip = lambda p: 1 - beat(p)
        tracks += [
            (place["arm." + side], "rotation",
             lambda p, x=x, lift=lift: both(turn(2, x * (0.3 + 2.2 * lift(p))),
                                            turn(0, -0.25))),
            (place["fore." + side], "rotation",
             lambda p, x=x: turn(2, x * (0.3 + 0.7 * beat(p)))),
            (place["thigh." + side], "rotation",
             lambda p, x=x, dip=dip: both(turn(2, x * 0.08), turn(0, -0.35 * dip(p)))),
            (place["shin." + side], "rotation", lambda p, dip=dip: turn(0, 0.65 * dip(p))),
        ]
    return tracks


def figure():
    glb = Glb()
    colours = {"shirt": (0.62, 0.07, 0.05), "trousers": (0.03, 0.06, 0.16),
               "skin": (0.72, 0.38, 0.23), "hair": (0.05, 0.025, 0.012),
               "shoe": (0.015, 0.012, 0.012)}
    materials = {name: glb.material(colour) for name, colour in colours.items()}
    place, spot = {}, {}
    root = glb.node("figure")
    for name, parent, at in BONES:
        base = spot[parent] if parent else (0, 0, 0)
        place[name] = glb.node(name, place[parent] if parent else root,
                               translation=[round(a - b, 4) for a, b in zip(at, base)])
        spot[name] = at
    primitives = {}
    for material, shape, weigh in parts():
        have = primitives.setdefault(material, ([], [], [], [], []))
        first = len(have[0])
        joints, weights = weighted(shape, weigh)
        have[0].extend([round(v, 4) for v in p] for p in shape[0])
        have[1].extend([round(v, 3) for v in n] for n in shape[1])
        have[2].extend(joints)
        have[3].extend(weights)
        have[4].extend(first + i for i in shape[3])
    mesh = glb.mesh([glb.primitive((at, normal, None, order), materials[name], (joints, weights))
                     for name, (at, normal, joints, weights, order) in primitives.items()])
    glb.node("body", root, mesh=mesh, skin=0)
    inverse = [[1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -x, -y, -z, 1] for _, _, (x, y, z) in BONES]
    glb.gltf["skins"] = [{"joints": [place[name] for name, _, _ in BONES],
                          "inverseBindMatrices": glb.accessor(inverse)}]
    glb.clip("walk", 1.0, 16, walking(place))
    glb.clip("dance", 2.0, 24, dancing(place))
    glb.clip("idle", 4.0, 8, [(place["chest"], "rotation",
                               lambda p: turn(0, 0.03 * math.sin(2 * math.pi * p)))])
    glb.write("figure.glb")


OUT.mkdir(exist_ok=True)
box()
card()
tube()
figure()
