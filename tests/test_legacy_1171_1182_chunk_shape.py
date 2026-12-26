"""T-0009 (A39): the 1.17.1 -> 1.18.2 chunk shape change, carried as two valid fixtures.

Nothing here reaches a server and nothing here is compiled: it is a data-only pair of
Level Chunk (map_chunk) payloads for one Overworld column, plus the checks that say the pair
is internally consistent with what the cited sources describe. Read the checks as a model of
the wire, not as a proof about the game.

Every number the fixtures lean on lives in ``tests/fixtures/legacy-1171-1182/shape.json``, and
``source-table.json`` next to it carries the source, licence and confidence of each. The two
fixtures describe one terrain and one set of biome names, so what differs between them is only
the part this task is about: how many sections a column carries and where they start, how a
heightmap value reads, where a biome cell lives, and how biomes are numbered.

Regenerate the committed bytes with
``python3 tests/test_legacy_1171_1182_chunk_shape.py --write``; the default run fails if the
committed files no longer match the model that made them.
"""

import base64
import hashlib
import json
import struct
import sys
import unittest
from pathlib import Path

FIXTURES = Path(__file__).resolve().parent / "fixtures" / "legacy-1171-1182"
TABLE_PATH = FIXTURES / "source-table.json"
SHAPE_PATH = FIXTURES / "shape.json"
CHUNK_1171_PATH = FIXTURES / "chunk-1.17.1-overworld.json"
CHUNK_1182_PATH = FIXTURES / "chunk-1.18.2-overworld.json"

CHUNK_X = 3
CHUNK_Z = -2

# The four states the column uses. Their numbers come from the registry the table cites.
STATES = ("air", "stone", "dirt", "grass_block")
# The biome names the column uses. Their numbers differ between the two releases - that is one
# of the findings - so the fixtures carry them by name and only write a version's own numbers.
BIOME_NAMES = ("plains", "desert", "forest", "deep_cold_ocean", "the_void")


# --- wire primitives ---------------------------------------------------------------------


def varint(value):
    """VarInt as written on the wire: seven bits a byte, low group first."""
    out = bytearray()
    n = value & 0xFFFFFFFF
    while True:
        byte = n & 0x7F
        n >>= 7
        if n:
            out.append(byte | 0x80)
        else:
            out.append(byte)
            return bytes(out)


class Reader:
    """A cursor over the handful of types these two packets use."""

    def __init__(self, data):
        self.data = data
        self.pos = 0

    def remaining(self):
        return len(self.data) - self.pos

    def take(self, n):
        if n < 0 or self.pos + n > len(self.data):
            raise ValueError(f"needs {n} bytes at {self.pos}, {self.remaining()} left")
        out = self.data[self.pos : self.pos + n]
        self.pos += n
        return out

    def u8(self):
        return self.take(1)[0]

    def i16(self):
        return struct.unpack(">h", self.take(2))[0]

    def i32(self):
        return struct.unpack(">i", self.take(4))[0]

    def i64(self):
        return struct.unpack(">q", self.take(8))[0]

    def boolean(self):
        return self.u8() != 0

    def varint(self):
        result = 0
        for step in range(5):
            byte = self.u8()
            result |= (byte & 0x7F) << (7 * step)
            if not byte & 0x80:
                return result - (1 << 32) if step == 4 and result & 0x10000000 else result
        raise ValueError("a VarInt of more than five bytes")

    def long_array(self):
        return [self.i64() for _ in range(self.varint())]

    def byte_array(self):
        return self.take(self.varint())


def ceil_log2(n):
    return (n - 1).bit_length() if n > 1 else 0


def pack_entries(values, bits):
    """PalettedContainer's packed longs: whole entries only, `64 // bits` of them to a long."""
    if bits <= 0 or bits > 32:
        raise ValueError(f"{bits} bits per entry")
    per = 64 // bits
    longs = []
    for start in range(0, len(values), per):
        word = 0
        for k, v in enumerate(values[start : start + per]):
            if v >> bits:
                raise ValueError(f"value {v} does not fit {bits} bits")
            word |= v << (k * bits)
        longs.append(word - (1 << 64) if word >> 63 else word)
    return longs


def unpack_entries(longs, bits, count):
    per = 64 // bits
    out = []
    for word in longs:
        word &= (1 << 64) - 1
        for k in range(per):
            out.append((word >> (k * bits)) & ((1 << bits) - 1))
    if len(out) < count:
        raise ValueError(f"{len(longs)} longs hold {len(out)} entries, not {count}")
    return out[:count]


# --- the NBT subset a heightmap arrives in -------------------------------------------------


def nbt_string(text):
    raw = text.encode("utf-8")
    return struct.pack(">H", len(raw)) + raw


def nbt_long_array(name, longs):
    return b"\x0c" + nbt_string(name) + struct.pack(">i", len(longs)) + b"".join(
        struct.pack(">q", v) for v in longs
    )


def nbt_heightmaps(entries, bits):
    """The heightmaps NBT: a root compound with one packed long array per heightmap name.

    `entries` carries the 256 column values, not the longs: a value never spans a long, so 256
    values at nine bits land in 37 longs of seven values each, the last one partly used.
    """
    return b"\x0a" + nbt_string("") + b"".join(
        nbt_long_array(n, pack_entries(v, bits)) for n, v in entries
    ) + b"\x00"


def read_nbt_heightmaps(reader):
    if reader.u8() != 0x0A:
        raise ValueError("heightmaps: the first tag is not a compound")
    if struct.unpack(">H", reader.take(2))[0] != 0:
        raise ValueError("heightmaps: the root compound is named")
    out = []
    while True:
        kind = reader.u8()
        if kind == 0x00:
            return out
        if kind != 0x0C:
            raise ValueError(f"heightmaps: tag {kind} is not a long array")
        name = reader.take(struct.unpack(">H", reader.take(2))[0]).decode("utf-8")
        count = struct.unpack(">i", reader.take(4))[0]
        out.append((name, [reader.i64() for _ in range(count)]))


# --- paletted containers -------------------------------------------------------------------


def container(entries, entries_count, strategy, global_bits):
    """`Strategy::configuration`: 4..8 bits for blocks, 1..3 for biomes, wider means the global palette."""
    if len(entries) != entries_count:
        raise ValueError(f"container holds {len(entries)} entries, not {entries_count}")
    palette = []
    for value in entries:
        if value not in palette:
            palette.append(value)
    if len(palette) == 1:
        return {"bits": 0, "palette": palette, "entries": list(entries)}
    needed = ceil_log2(len(palette))
    ceiling = 8 if strategy == "block" else 3
    if needed > ceiling:
        return {"bits": max(needed, global_bits), "palette": None, "entries": list(entries)}
    bits = max(needed, 4) if strategy == "block" else max(needed, 1)
    return {"bits": bits, "palette": palette, "entries": list(entries)}


def write_container(out, container):
    out += bytes([container["bits"]])
    if container["bits"] == 0:
        out += varint(container["palette"][0]) + varint(0)
        return
    if container["palette"] is not None:
        out += varint(len(container["palette"]))
        for value in container["palette"]:
            out += varint(value)
    longs = pack_entries([index_of(container, v) for v in container["entries"]], container["bits"])
    out += varint(len(longs))
    for word in longs:
        out += struct.pack(">q", word)


def index_of(container, value):
    if container["palette"] is None:
        return value
    return container["palette"].index(value)


def read_container(reader, entries_count, strategy, global_bits):
    bits = reader.u8()
    if bits == 0:
        value = reader.varint()
        if reader.varint() != 0:
            raise ValueError("a single-valued container carries longs")
        return {"bits": 0, "palette": [value], "entries": [value] * entries_count}
    floor, ceiling = (4, 8) if strategy == "block" else (1, 3)
    palette = None
    if floor <= bits <= ceiling:
        palette = [reader.varint() for _ in range(reader.varint())]
    elif strategy == "block" and 1 <= bits <= 3:
        # Starling's own Strategy::configuration reads a block width of 1..4 as 4 bits; a frame
        # that claims one has no palette here, so it cannot be a 1.17/1.18 section.
        raise ValueError(f"block container claims {bits} bits, below the 4-bit floor")
    elif bits > 32:
        raise ValueError(f"{bits} bits per entry, more than 32")
    else:
        if bits > global_bits + 1:
            raise ValueError(f"{bits} bits per entry, wider than the {global_bits}-bit global palette")
    entries = unpack_entries(reader.long_array(), bits, entries_count)
    return {
        "bits": bits,
        "palette": palette,
        "entries": [palette[i] if palette else i for i in entries],
    }


# --- the column, in world coordinates -------------------------------------------------------


def terrain_at(x, y, z):
    """Stone from y 0 to 14, a dirt top layer at y 15, a grass/dirt floor at y 64, stone at y 65.

    The dirt layer is not decoration: it is what keeps two distinct states in every section the
    1.17.1 fixture sends. The single-valued container (bits per entry 0) is only verified for
    1.18 and later, so a 1.17.1 fixture stays inside the 4-bit indirect form everywhere.
    """
    if y == 15:
        return "dirt"
    if 0 <= y <= 14:
        return "stone"
    if y == 64:
        return "grass_block" if x < 4 and z < 4 else "dirt"
    if y == 65:
        return "stone" if x < 8 and z < 8 else "air"
    return "air"


def biome_at(x, y, z):
    """Biomes chosen by section band and by the 4x4x4 cell the coordinate falls in."""
    section = y // 16
    x4, z4, y4 = (x >> 2) & 3, (z >> 2) & 3, (y >> 2) % 4
    if section < 4:
        return "plains" if (x4 + z4) % 2 == 0 else "desert"
    if section < 8:
        return "forest" if x4 < 2 else "deep_cold_ocean"
    if section < 12:
        return "the_void" if z4 < 2 and y4 == 0 else "plains"
    if (x4 * z4) % 2 == 0:
        return "desert" if y4 < 2 else "forest"
    return "deep_cold_ocean"


def state(shape_table, version, name):
    return shape_table["state_ids"][version][name]


def column_heights(shape_table, version, min_y, height):
    """One heightmap: `world_y - min_y + 1` per column, so a value counts up from the floor.

    Ordered x fastest, then z, as the packed arrays are; the air id is the version's own so the
    count of a column does not depend on which release is being written.
    """
    air = state(shape_table, version, "air")
    out = []
    for z in range(16):
        for x in range(16):
            top = next((y for y in range(min_y + height - 1, min_y - 1, -1)
                        if state(shape_table, version, terrain_at(x, y, z)) != air), None)
            out.append(0 if top is None else top - min_y + 1)
    return out


def shift_heightmap(values, bits, shift, clamp):
    """`fixes_cliffs.rs:fixed_heightmap_long`: nine bits a value, seven of them a long, +64."""
    out = []
    for word in pack_entries(values, bits):
        unsigned = word & ((1 << 64) - 1)
        rebuilt, bit = 0, 0
        while bit + bits <= 64:
            old = (unsigned >> bit) & ((1 << bits) - 1)
            rebuilt |= (0 if old == 0 else min(old + shift, clamp)) << bit
            bit += bits
        out.append(rebuilt - (1 << 64) if rebuilt >> 63 else rebuilt)
    return out


def old_biome_grid(shape_table):
    """The 1.17.1 column array: index = section * 64 + cell, cell = (y4 << 4) | (z4 << 2) | x4."""
    ids = shape_table["biome_ids"]["1.17.1"]
    return [ids[biome_at(x4 * 4 + 2, section * 16 + y4 * 4 + 2, z4 * 4 + 2)]
            for section in range(shape_table["shapes"]["1.17.1"]["sections"])
            for y4 in range(4) for z4 in range(4) for x4 in range(4)]


def upgraded_biome_containers(shape_table):
    """`ChunkHeightAndBiomeFix` / `biome_containers`: 16 groups of 64 plus the repeated rows."""
    old = old_biome_grid(shape_table)
    rows = [[old[i % 16] for i in range(64)] for _ in range(4)]
    rows += [[old[section * 64 + i] for i in range(64)] for section in range(16)]
    rows += [[old[1008 + i % 16] for i in range(64)] for _ in range(4)]
    return renumber(rows, shape_table, "1.17.1", "1.18.2")


def renumber(containers, shape_table, from_version, to_version):
    """Registry numbers are a version's own, so carry every cell by name."""
    names = {v: k for k, v in shape_table["biome_ids"][from_version].items()}
    ids = shape_table["biome_ids"][to_version]
    return [[ids[names[value]] for value in row] for row in containers]


def section_block_entries(shape_table, version, section_index, min_y):
    base = min_y + section_index * 16
    return [state(shape_table, version, terrain_at(x, base + y, z))
            for y in range(16) for z in range(16) for x in range(16)]


def section_biome_entries(shape_table, version, section_index, min_y):
    base = min_y + section_index * 16
    return [shape_table["biome_ids"][version][biome_at(x * 4 + 2, base + y * 4 + 2, z * 4 + 2)]
            for y in range(4) for z in range(4) for x in range(4)]


# --- the two packets -------------------------------------------------------------------------


def encode_chunk_1171(shape_table):
    """x, z, bitMap, heightmaps, biomes, chunkData, blockEntities: 1.17.1's field order."""
    shape = shape_table["shapes"]["1.17.1"]
    present = [s for s in range(shape["sections"])
               if any(state(shape_table, "1.17.1", terrain_at(x, s * 16 + y, z)) !=
                      state(shape_table, "1.17.1", "air")
                      for y in range(16) for z in range(16) for x in range(16))]
    out = bytearray(struct.pack(">ii", CHUNK_X, CHUNK_Z))
    mask = pack_entries([1 if s in present else 0 for s in range(shape["sections"])], 1)
    out += varint(len(mask)) + b"".join(struct.pack(">q", w) for w in mask)
    heights = column_heights(shape_table, "1.17.1", shape["min_y"], shape["height"])
    out += nbt_heightmaps([("WORLD_SURFACE", heights), ("MOTION_BLOCKING", heights)],
                           shape_table["heightmap_bits"])
    biomes = old_biome_grid(shape_table)
    out += varint(len(biomes)) + b"".join(varint(b) for b in biomes)
    data = bytearray()
    for s in present:
        entries = section_block_entries(shape_table, "1.17.1", s, shape["min_y"])
        data += struct.pack(">h", sum(1 for e in entries if e != state(shape_table, "1.17.1", "air")))
        write_container(data, container(entries, 4096, "block", shape["global_block_bits"]))
    out += varint(len(data)) + data
    out += varint(0)
    return bytes(out), {"present_sections": present, "heights": heights, "biomes": biomes}


def encode_chunk_1182(shape_table):
    """x, z, heightmaps, chunkData, blockEntities, trustEdges, four masks, two light arrays."""
    shape = shape_table["shapes"]["1.18.2"]
    heights = shift_heightmap(column_heights(shape_table, "1.17.1", 0, 256),
                              shape_table["heightmap_bits"], shape_table["heightmap_upgrade_shift"], 511)
    containers = upgraded_biome_containers(shape_table)
    air = state(shape_table, "1.18.2", "air")
    data = bytearray()
    for s in range(shape["sections"]):
        old = s - 4
        entries = (section_block_entries(shape_table, "1.18.2", old, 0) if 0 <= old < 16
                   else [air] * 4096)
        data += struct.pack(">h", sum(1 for e in entries if e != air))
        write_container(data, container(entries, 4096, "block", shape["global_block_bits"]))
        write_container(data, container(containers[s], 64, "biome", shape["global_biome_bits"]))
    out = bytearray(struct.pack(">ii", CHUNK_X, CHUNK_Z))
    out += nbt_heightmaps([("WORLD_SURFACE", unpack_entries(heights, shape_table["heightmap_bits"], 256)),
                           ("MOTION_BLOCKING", unpack_entries(heights, shape_table["heightmap_bits"], 256))],
                           shape_table["heightmap_bits"])
    out += varint(len(data)) + data
    out += varint(0) + bytes([0])
    light_sections = shape["sections"] + 2
    masks = [
        pack_entries([1 if i == 6 else 0 for i in range(light_sections)], 1),
        pack_entries([0] * light_sections, 1),
        pack_entries([0] * light_sections, 1),
        pack_entries([1 if i != 6 else 0 for i in range(light_sections)], 1),
    ]
    for mask in masks:
        out += varint(len(mask)) + b"".join(struct.pack(">q", w) for w in mask)
    out += varint(1) + varint(shape_table["data_layer_bytes"]) + bytes(shape_table["data_layer_bytes"])
    out += varint(0)
    return bytes(out), {"heights": heights, "biome_containers": containers}


def decode_chunk_1171(shape_table, payload):
    shape = shape_table["shapes"]["1.17.1"]
    r = Reader(payload)
    x, z = struct.unpack(">ii", r.take(8))
    present = [i for i, v in enumerate(unpack_entries(r.long_array(), 1, shape["sections"])) if v]
    heightmaps = read_nbt_heightmaps(r)
    biomes = [r.varint() for _ in range(r.varint())]
    data = r.take(r.varint())
    sections, d = [], Reader(data)
    while d.remaining():
        non_air = d.i16()
        sections.append({"non_air": non_air,
                         "blocks": read_container(d, 4096, "block", shape["global_block_bits"])})
    block_entities = r.varint()
    return {"x": x, "z": z, "present": present, "heightmaps": dict(heightmaps), "biomes": biomes,
            "sections": sections, "block_entities": block_entities, "leftover": r.remaining()}


def decode_chunk_1182(shape_table, payload):
    shape = shape_table["shapes"]["1.18.2"]
    r = Reader(payload)
    x, z = struct.unpack(">ii", r.take(8))
    heightmaps = dict(read_nbt_heightmaps(r))
    data = r.take(r.varint())
    d, sections = Reader(data), []
    for _ in range(shape["sections"]):
        non_air = d.i16()
        blocks = read_container(d, 4096, "block", shape["global_block_bits"])
        biomes = read_container(d, 64, "biome", shape["global_biome_bits"])
        sections.append({"non_air": non_air, "blocks": blocks, "biomes": biomes})
    if d.remaining():
        raise ValueError(f"chunkData carries {d.remaining()} bytes past {shape['sections']} sections")
    block_entities = r.varint()
    trust_edges = r.boolean()
    masks = [r.long_array() for _ in range(4)]
    sky = [r.byte_array() for _ in range(r.varint())]
    block = [r.byte_array() for _ in range(r.varint())]
    return {"x": x, "z": z, "heightmaps": heightmaps, "sections": sections,
            "block_entities": block_entities, "trust_edges": trust_edges, "masks": masks,
            "sky": sky, "block": block, "leftover": r.remaining()}


# --- building and loading the committed files ------------------------------------------------


def build(shape_table):
    payload_1171, meta_1171 = encode_chunk_1171(shape_table)
    payload_1182, meta_1182 = encode_chunk_1182(shape_table)
    shape_1171, shape_1182 = shape_table["shapes"]["1.17.1"], shape_table["shapes"]["1.18.2"]
    return {
        CHUNK_1171_PATH: {
            "task": "T-0009 A39",
            "version": "1.17.1",
            "protocol": shape_table["protocol"]["1.17.1"],
            "data_version": shape_table["data_version"]["1.17.1"],
            "packet_id": shape_table["packet_id"]["1.17.1"],
            "dimension": "minecraft:overworld",
            "chunk_x": CHUNK_X,
            "chunk_z": CHUNK_Z,
            "min_y": shape_1171["min_y"],
            "height": shape_1171["height"],
            "sections": shape_1171["sections"],
            "present_sections": meta_1171["present_sections"],
            "biome_array_length": len(meta_1171["biomes"]),
            "heightmap_long_count": len(pack_entries(
                meta_1171["heights"], shape_table["heightmap_bits"])),
            "block_entity_count": 0,
            "payload_base64": base64.b64encode(payload_1171).decode("ascii"),
            "payload_bytes": len(payload_1171),
            "payload_sha256": hashlib.sha256(payload_1171).hexdigest(),
            "notes": [
                "Bytes generated by this test's model: no game data, no capture, no jar read.",
                "biomes is the column's 4x4x64 grid as varints of the numbering this release uses.",
                "Only sections 0 and 4 are flagged in bitMap: a 1.17.1 column may be sparse.",
                "The terrain is only motion-blocking blocks, so MOTION_BLOCKING equals WORLD_SURFACE.",
                "No block entities: no licensed 1.18.2 tile type number was reachable (see the table).",
                "Light is not in this packet in 1.17.1; it arrives in update_light.",
            ],
        },
        CHUNK_1182_PATH: {
            "task": "T-0009 A39",
            "version": "1.18.2",
            "protocol": shape_table["protocol"]["1.18.2"],
            "data_version": shape_table["data_version"]["1.18.2"],
            "packet_id": shape_table["packet_id"]["1.18.2"],
            "dimension": "minecraft:overworld",
            "chunk_x": CHUNK_X,
            "chunk_z": CHUNK_Z,
            "min_y": shape_1182["min_y"],
            "height": shape_1182["height"],
            "sections": shape_1182["sections"],
            "old_sections_at": [4, 19],
            "light_sections": shape_1182["sections"] + 2,
            "biome_array_length": None,
            "block_entity_count": 0,
            "heightmap_long_count": len(meta_1182["heights"]),
            "payload_base64": base64.b64encode(payload_1182).decode("ascii"),
            "payload_bytes": len(payload_1182),
            "payload_sha256": hashlib.sha256(payload_1182).hexdigest(),
            "notes": [
                "The same column as chunk-1.17.1-overworld.json after the documented upgrade:",
                "sections shift by four, biomes move into per-section containers, heights gain 64.",
                "All 24 entries are in chunkData: 1.18.2 has no bitMap to skip the air sections.",
                "One sky DataLayer is carried; the other light sections are marked empty.",
            ],
        },
    }


def load_shape():
    return json.loads(SHAPE_PATH.read_text())


SHAPE = load_shape() if SHAPE_PATH.exists() else None


class ModelTests(unittest.TestCase):
    """The rules the fixtures are built from, before any bytes are involved."""

    maxDiff = None

    def setUp(self):
        self.table = self.require_table()

    @staticmethod
    def require_table():
        if SHAPE is None:
            raise AssertionError(f"{SHAPE_PATH} is missing; the fixtures cannot be checked without it")
        return SHAPE

    def test_section_counts_follow_the_dimension_height(self):
        for key in ("1.17.1", "1.18.2"):
            shape = self.table["shapes"][key]
            self.assertEqual(shape["sections"], shape["height"] // 16, key)
            self.assertEqual(shape["min_y"] % 16, 0, key)

    def test_the_old_grid_is_exactly_four_by_four_by_sixty_four(self):
        grid = old_biome_grid(self.table)
        self.assertEqual(len(grid), 4 * 4 * (256 // 4))
        self.assertEqual(len(grid), self.table["biome_array_length"]["1.17.1"])

    def test_the_upgrade_rule_gives_one_container_per_new_section(self):
        containers = upgraded_biome_containers(self.table)
        self.assertEqual(len(containers), self.table["shapes"]["1.18.2"]["sections"])
        for row in containers:
            self.assertEqual(len(row), 64)

    def test_heightmap_values_count_up_from_the_bottom_of_the_world(self):
        low = column_heights(self.table, "1.17.1", 0, 256)
        self.assertEqual(len(low), 256)
        self.assertEqual(low[0], 66, "x 0, z 0: stone at y 65, so 66 blocks above the floor")
        self.assertTrue(all(0 < v <= 385 for v in low), "a value is a count, never a raw Y")
        self.assertEqual(low[15 * 16 + 15], 65, "the far corner reaches the dirt floor at y 64")
        self.assertEqual(sorted(set(low)), [65, 66], "the column has a floor everywhere and a step at y 65")

    def test_the_shift_rule_adds_exactly_the_new_depth(self):
        low = column_heights(self.table, "1.17.1", 0, 256)
        longs = shift_heightmap(low, self.table["heightmap_bits"],
                                self.table["heightmap_upgrade_shift"], 511)
        self.assertEqual(len(longs), self.table["heightmap_long_count"])
        back = unpack_entries(longs, self.table["heightmap_bits"], 256)
        self.assertEqual(back, [min(v + 64, 511) for v in low])
        self.assertEqual(back[0], 130)

    def test_the_two_releases_do_not_share_a_biome_numbering(self):
        b171, b182 = self.table["biome_ids"]["1.17.1"], self.table["biome_ids"]["1.18.2"]
        self.assertEqual(sorted(b171), sorted(b182))
        self.assertEqual([b171[n] for n in BIOME_NAMES], [1, 2, 4, 49, 127])
        self.assertEqual([b182[n] for n in BIOME_NAMES], [1, 5, 7, 45, 0])
        self.assertTrue(self.table["biome_registry_dense"]["1.18.2"])
        self.assertFalse(self.table["biome_registry_dense"]["1.17.1"])


class WireTests(unittest.TestCase):
    """Both packets, read back through the layout their own version is documented to use."""

    maxDiff = None

    def setUp(self):
        self.table = SHAPE
        self.chunk_1171 = json.loads(CHUNK_1171_PATH.read_text())
        self.chunk_1182 = json.loads(CHUNK_1182_PATH.read_text())

    def payload(self, record):
        return base64.b64decode(record["payload_base64"])

    def test_the_committed_bytes_are_the_bytes_the_model_makes(self):
        built = build(self.table)
        for path, record in built.items():
            committed = json.loads(path.read_text())
            self.assertEqual(committed["payload_sha256"], record["payload_sha256"], path.name)
            self.assertEqual(committed["payload_base64"], record["payload_base64"], path.name)

    def test_1_17_1_carries_a_bitmask_and_a_column_biome_array(self):
        got = decode_chunk_1171(self.table, self.payload(self.chunk_1171))
        self.assertEqual(got["leftover"], 0, "bytes were left over")
        self.assertEqual((got["x"], got["z"]), (CHUNK_X, CHUNK_Z))
        self.assertEqual(got["present"], self.chunk_1171["present_sections"])
        self.assertEqual(len(got["biomes"]), self.table["biome_array_length"]["1.17.1"])
        self.assertEqual(got["block_entities"], 0)
        self.assertEqual(len(got["sections"]), len(got["present"]))

    def test_1_18_2_has_neither_the_bitmask_nor_the_column_array(self):
        got = decode_chunk_1182(self.table, self.payload(self.chunk_1182))
        self.assertEqual(got["leftover"], 0, "bytes were left over")
        self.assertEqual(len(got["sections"]), self.table["shapes"]["1.18.2"]["sections"])
        self.assertEqual(got["block_entities"], 0)
        self.assertFalse(got["trust_edges"])

    def test_the_packet_ids_match_the_table(self):
        for record in (self.chunk_1171, self.chunk_1182):
            self.assertEqual(record["packet_id"], self.table["packet_id"][record["version"]])

    def test_the_heightmaps_arrive_as_named_long_arrays_of_37_longs(self):
        for record, decode in ((self.chunk_1171, decode_chunk_1171),
                               (self.chunk_1182, decode_chunk_1182)):
            r = Reader(self.payload(record))
            r.take(8)
            if decode is decode_chunk_1171:
                r.long_array()
            names = read_nbt_heightmaps(r)
            self.assertEqual([n for n, _ in names], ["WORLD_SURFACE", "MOTION_BLOCKING"])
            for _, longs in names:
                self.assertEqual(len(longs), self.table["heightmap_long_count"])

    def test_every_biome_cell_survives_the_move_into_the_sections(self):
        """The 1024 cells of the 1.17.1 column re-read as the same biome in 1.18.2."""
        old = decode_chunk_1171(self.table, self.payload(self.chunk_1171))["biomes"]
        new = decode_chunk_1182(self.table, self.payload(self.chunk_1182))["sections"]
        name_1171 = {v: k for k, v in self.table["biome_ids"]["1.17.1"].items()}
        name_1182 = {v: k for k, v in self.table["biome_ids"]["1.18.2"].items()}
        checked = 0
        for section in range(16):
            for cell in range(64):
                self.assertEqual(
                    name_1182[new[section + 4]["biomes"]["entries"][cell]],
                    name_1171[old[section * 64 + cell]],
                    f"section {section} cell {cell}",
                )
                checked += 1
        self.assertEqual(checked, 1024)

    def test_the_new_bottom_and_top_sections_repeat_the_rows_they_touch(self):
        old = old_biome_grid(self.table)
        new = decode_chunk_1182(self.table, self.payload(self.chunk_1182))["sections"]
        name_1171 = {v: k for k, v in self.table["biome_ids"]["1.17.1"].items()}
        name_1182 = {v: k for k, v in self.table["biome_ids"]["1.18.2"].items()}
        for section in range(4):
            got = [name_1182[c] for c in new[section]["biomes"]["entries"]]
            self.assertEqual(got, [name_1171[old[i % 16]] for i in range(64)], f"section {section}")
        for section in range(20, 24):
            got = [name_1182[c] for c in new[section]["biomes"]["entries"]]
            self.assertEqual(got, [name_1171[old[1008 + i % 16]] for i in range(64)],
                             f"section {section}")

    def test_the_1_17_1_fixture_stays_inside_the_pre_1_18_container_forms(self):
        """No single-valued block container in the 1.17.1 frame; the 1.18.2 frame does use them."""
        old = decode_chunk_1171(self.table, self.payload(self.chunk_1171))["sections"]
        new = decode_chunk_1182(self.table, self.payload(self.chunk_1182))["sections"]
        self.assertTrue(all(s["blocks"]["bits"] >= 4 for s in old),
                        [s["blocks"]["bits"] for s in old])
        self.assertEqual([len(s["blocks"]["palette"]) for s in old], [2, 4],
                         "each 1.17.1 section carries a real palette")
        self.assertEqual([s["blocks"]["bits"] for s in new[:4]], [0, 0, 0, 0],
                         "the four new sections are single-valued air in 1.18.2")
        self.assertEqual(new[4]["blocks"]["bits"], 4, "the old stone-plus-dirt section is still indirect")
        self.assertEqual(new[8]["blocks"]["bits"], 4)
        self.assertEqual(sum(1 for s in new if s["blocks"]["bits"] == 0), 22)

    def test_the_sections_start_four_lower_and_the_terrain_stays_put(self):
        old = decode_chunk_1171(self.table, self.payload(self.chunk_1171))["sections"]
        new = decode_chunk_1182(self.table, self.payload(self.chunk_1182))["sections"]
        self.assertEqual([s["non_air"] for s in old], [4096, 320])
        self.assertEqual([s["non_air"] for s in new[:4]], [0, 0, 0, 0], "y -64..-1 are air")
        self.assertEqual(new[4]["non_air"], 4096, "the old stone section sits at index 4")
        self.assertEqual(new[8]["non_air"], 320, "the grass floor sits four sections higher up")
        self.assertEqual([s["non_air"] for s in new[9:]], [0] * 15)
        self.assertEqual(new[4]["blocks"]["entries"][:16], old[0]["blocks"]["entries"][:16])

    def test_heightmap_values_gain_the_sixty_four_blocks_of_new_depth(self):
        old = decode_chunk_1171(self.table, self.payload(self.chunk_1171))["heightmaps"]
        new = decode_chunk_1182(self.table, self.payload(self.chunk_1182))["heightmaps"]
        bits = self.table["heightmap_bits"]
        low = unpack_entries(old["WORLD_SURFACE"], bits, 256)
        high = unpack_entries(new["WORLD_SURFACE"], bits, 256)
        self.assertEqual(high, [min(v + 64, 511) for v in low])
        self.assertEqual(old["MOTION_BLOCKING"], old["WORLD_SURFACE"])
        self.assertEqual(new["MOTION_BLOCKING"], new["WORLD_SURFACE"])

    def test_the_light_masks_cover_the_sections_the_column_has_plus_two(self):
        got = decode_chunk_1182(self.table, self.payload(self.chunk_1182))
        light_sections = self.table["shapes"]["1.18.2"]["sections"] + 2
        self.assertEqual(self.chunk_1182["light_sections"], light_sections)
        sky = unpack_entries(got["masks"][0], 1, light_sections)
        empty_block = unpack_entries(got["masks"][3], 1, light_sections)
        self.assertEqual(sum(sky), 1)
        self.assertEqual(sum(empty_block), light_sections - 1)
        self.assertEqual(len(got["sky"]), 1)
        self.assertEqual(len(got["sky"][0]), self.table["data_layer_bytes"])
        self.assertEqual(got["block"], [])

    def test_a_1_17_1_frame_does_not_parse_as_1_18_2(self):
        """The shape difference is load-bearing: read the wrong way round, it stops early."""
        with self.assertRaises(ValueError) as caught:
            decode_chunk_1182(self.table, self.payload(self.chunk_1171))
        self.assertIn("heightmaps", str(caught.exception))

    def test_a_1_18_2_frame_does_not_parse_as_1_17_1(self):
        payload = self.payload(self.chunk_1182)
        try:
            got = decode_chunk_1171(self.table, payload)
        except ValueError:
            return
        self.fail(f"1.18.2 bytes read as 1.17.1: present={got['present']} leftover={got['leftover']}")


class TableTests(unittest.TestCase):
    """Every number the fixtures lean on is attributed; nothing is asserted silently."""

    def setUp(self):
        self.table = SHAPE
        self.doc = json.loads(TABLE_PATH.read_text())

    def rows(self):
        return self.doc["rows"]

    def test_every_row_names_its_sources_and_where_they_say_it(self):
        for row in self.rows():
            self.assertTrue(row["sources"], row["field"])
            self.assertTrue(row["where"].strip(), row["field"])
            self.assertIn(row["confidence"], self.doc["confidence"], row["field"])
            for source in row["sources"]:
                self.assertIn(source, self.doc["sources"], row["field"])

    def test_every_source_carries_a_url_a_licence_and_a_way_it_was_read(self):
        self.assertIn("retrieved", self.doc, "the table needs one retrieval date")
        for slug, source in self.doc["sources"].items():
            self.assertTrue(source["url"].startswith("https://"), slug)
            self.assertTrue(source.get("license"), slug)
            self.assertTrue(source.get("retrieved_by"), slug)
            if "commit" in source:
                self.assertRegex(source["commit"], r"^[0-9a-f]{40}$", slug)
            self.assertTrue(source.get("name"), slug)

    def test_the_machine_table_agrees_with_the_provenance_table(self):
        checks = (("protocol_version", lambda t, v: t["protocol"][v]),
                  ("data_version", lambda t, v: t["data_version"][v]),
                  ("map_chunk_packet_id", lambda t, v: t["packet_id"][v]),
                  ("overworld_min_y", lambda t, v: t["shapes"][v]["min_y"]),
                  ("overworld_height", lambda t, v: t["shapes"][v]["height"]),
                  ("overworld_sections_per_column", lambda t, v: t["shapes"][v]["sections"]),
                  ("heightmap_long_count", lambda t, v: t["heightmap_long_count"]),
                  ("data_layer_bytes", lambda t, v: t["data_layer_bytes"]))
        for field, pick in checks:
            row = next(r for r in self.rows() if r["field"] == field)
            for version in ("1.17.1", "1.18.2"):
                got = row["v1_17_1"] if version == "1.17.1" else row["v1_18_2"]
                self.assertEqual(got, pick(self.table, version), f"{field} {version}")

    def test_the_field_order_row_is_the_field_order_the_codecs_use(self):
        row = next(r for r in self.rows() if r["field"] == "chunk_data_field_order")
        for version in ("1.17.1", "1.18.2"):
            key = "v1_17_1" if version == "1.17.1" else "v1_18_2"
            self.assertEqual(row[key].split(", "), self.table["field_order"][version], version)

    def test_the_fixture_numbers_are_the_table_numbers(self):
        for record in (json.loads(CHUNK_1171_PATH.read_text()),
                       json.loads(CHUNK_1182_PATH.read_text())):
            version = record["version"]
            self.assertEqual(record["protocol"], self.table["protocol"][version], version)
            self.assertEqual(record["data_version"], self.table["data_version"][version], version)
            self.assertEqual(record["packet_id"], self.table["packet_id"][version], version)
            for key in ("min_y", "height", "sections"):
                self.assertEqual(record[key], self.table["shapes"][version][key], f"{version} {key}")
            self.assertEqual(record["heightmap_long_count"], self.table["heightmap_long_count"])
            self.assertEqual(record["payload_sha256"],
                             hashlib.sha256(base64.b64decode(record["payload_base64"])).hexdigest())

    def test_the_ids_the_fixtures_write_are_the_ids_the_table_ships(self):
        for version in ("1.17.1", "1.18.2"):
            for name in BIOME_NAMES:
                self.assertIn(name, self.table["biome_ids"][version], f"{version} {name}")
            for name in STATES:
                self.assertIn(name, self.table["state_ids"][version], f"{version} {name}")

    def test_the_cross_check_with_a_second_implementation_is_recorded(self):
        check = self.doc["cross_check"]
        for key in ("tool", "registries", "reads", "round_trip", "correction_it_forced"):
            self.assertTrue(check.get(key), key)
        self.assertIn("0 mismatches", check["reads"])

    def test_the_out_of_scope_findings_are_recorded_for_the_dispatcher(self):
        notes = [n["note"] for n in self.doc["out_of_scope_findings"]]
        self.assertTrue(any("Nether" in n for n in notes), notes)
        self.assertTrue(any("fluid count" in n or "ServerVersion" in n for n in notes), notes)


class BuildTests(unittest.TestCase):
    def test_the_fixtures_are_reproducible(self):
        first, second = build(SHAPE), build(SHAPE)
        self.assertEqual(list(first), list(second))
        for path, record in first.items():
            self.assertEqual(record["payload_sha256"], second[path]["payload_sha256"], path.name)
            self.assertEqual(json.loads(path.read_text())["payload_sha256"],
                             record["payload_sha256"], path.name)

    def test_no_fixture_is_big_enough_to_burden_a_reviewer(self):
        for record in (json.loads(CHUNK_1171_PATH.read_text()),
                       json.loads(CHUNK_1182_PATH.read_text())):
            self.assertLess(record["payload_bytes"], 8192, record["version"])
            self.assertLess(len(record["payload_base64"]), 12000, record["version"])

    def test_the_containers_the_model_writes_stay_inside_their_bit_floors(self):
        """A block width below 4 or a biome width above 3 is not what either release writes."""
        for shape_key, strategy, entries_count, floor, ceiling in (
            ("block", "block", 4096, 4, 8), ("biome", "biome", 64, 1, 3)
        ):
            del shape_key
            made = container([0] * entries_count, entries_count, strategy, 16)
            self.assertEqual(made["bits"], 0)
            made = container(list(range(4)) * (entries_count // 4), entries_count, strategy, 16)
            self.assertGreaterEqual(made["bits"], floor)
            self.assertLessEqual(made["bits"], ceiling)


def write():
    table = load_shape()
    built = build(table)
    for path, record in built.items():
        path.write_text(json.dumps(record, indent=1) + "\n")
    print("wrote:", ", ".join(p.name for p in built))
    print("payload bytes:", {p.name: r["payload_bytes"] for p, r in built.items()})
    print("sha256:", {p.name: r["payload_sha256"][:16] for p, r in built.items()})


if __name__ == "__main__":
    if "--write" in sys.argv:
        write()
    else:
        unittest.main(verbosity=2)
