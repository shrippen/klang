#!/usr/bin/env python3
"""A made-up music graph for `tools/navidrome.sh`'s way check, in the format the Musicgraph
plugin reads (Octo's `.octograph`, version 1): songs `Step 01` to `Step 44`, each by an
artist of its own, linked in a chain, and a second song of the first artist leading into it.
The song `Alone` is linked to nothing.

    navidrome-graph.py <file>    writes the graph
    navidrome-graph.py --songs   lists "artist<TAB>title", for the script to make the files
"""

import struct
import sys

STEPS = 44
FULL = 0xFFFF
HEADER_LEN = 160
ARTIST_LEN = 48
RECORDING_LEN = 56


def songs():
    chain = [(f"Wanderer {n:02}", f"Step {n:02}") for n in range(1, STEPS + 1)]
    return chain + [("Wanderer 01", "Step 01 Again"), ("Hermit", "Alone")]


def links():
    return [(at, at + 1) for at in range(STEPS - 1)] + [(STEPS, 1)]


def norm(text):
    """Lower case, everything but letters and digits as one space."""
    spaced = "".join(ch.lower() if ch.isalnum() else " " for ch in text)
    return " ".join(spaced.split())


def fnv(text):
    value = 0xCBF29CE484222325
    for byte in text.encode():
        value = (value ^ byte) * 0x100000001B3 % 2**64
    return value


def places(keys):
    """Where each row lands in a table sorted by its key."""
    order = sorted(range(len(keys)), key=keys.__getitem__)
    at = [0] * len(keys)
    for place, row in enumerate(order):
        at[row] = place
    return at


def build():
    music = songs()
    names = list(dict.fromkeys(artist for artist, _ in music))
    artist_keys = [fnv(norm(name)) for name in names]
    song_keys = [fnv(f"{norm(artist)}\0{norm(title)}") for artist, title in music]
    artist_at, song_at = places(artist_keys), places(song_keys)

    edges = bytearray()
    spans = [(0, 0)] * len(music)
    for song in range(len(music)):
        start = len(edges) // 6
        for source, target in links():
            if source == song:
                edges += struct.pack("<IH", song_at[target], FULL)
        spans[song] = (start, len(edges) // 6 - start)

    strings = bytearray()
    artists = bytearray(ARTIST_LEN * len(names))
    tops = bytearray()
    for artist, name in enumerate(names):
        row = artist_at[artist] * ARTIST_LEN
        struct.pack_into("<QIH", artists, row, artist_keys[artist], len(strings), len(name))
        strings += name.encode()

        own = [song for song, (by, _) in enumerate(music) if by == name]
        struct.pack_into("<H", artists, row + 26, len(own))
        struct.pack_into("<I", artists, row + 28, len(tops) // 4)
        for song in own:
            tops += struct.pack("<I", song_at[song])

    recordings = bytearray(RECORDING_LEN * len(music))
    for song, (name, title) in enumerate(music):
        row = song_at[song] * RECORDING_LEN
        struct.pack_into(
            "<QIIH", recordings, row,
            song_keys[song], artist_at[names.index(name)], len(strings), len(title),
        )
        struct.pack_into("<IH", recordings, row + 28, *spans[song])
        strings += title.encode()

    # The tables in file order, each with the header field that says where it starts.
    tables = [
        (40, artists), (48, b""), (64, b""), (72, tops), (80, recordings),
        (88, b""), (104, edges), (112, b""), (120, b""), (128, strings),
    ]
    file = bytearray(HEADER_LEN)
    for field, table in tables:
        struct.pack_into("<Q", file, field, len(file))
        file += table
    file[:8] = b"OCTOGR01"
    struct.pack_into("<I", file, 8, 1)
    struct.pack_into("<II", file, 24, len(names), len(music))
    struct.pack_into("<Q", file, 136, len(strings))

    # The seal, which the plugin checks only on graphs it downloads.
    return bytes(file) + bytes(32)


def main():
    if sys.argv[1:] == ["--songs"]:
        for artist, title in songs():
            print(f"{artist}\t{title}")
        return
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    with open(sys.argv[1], "wb") as out:
        out.write(build())


if __name__ == "__main__":
    main()
