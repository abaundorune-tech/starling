#!/usr/bin/env python3
"""T-0010-L04-P1 (A15): test-only chunk fixtures, 763 (1.20.1) and 764 (1.20.2).

Stdlib only, no network, no Starling code. It builds one ordinary, valid LevelChunkWithLight
payload per version from block/biome NAMES (the same content in both), encodes it with the
public wire layout, then checks: decode, expansion to block/biome names, heightmaps, light,
canonical repack, byte round-trip, and that each version's bytes are rejected by the other
version's NBT reader.

Layout used (both versions, from the pinned protocol.json blobs in source_tables.json):
  i32 chunkX, i32 chunkZ
  heightmaps: NBT compound; 763 = NAMED root (type, u16 name, payload); 764 = ANONYMOUS root
  VarInt length + section buffer (24 sections: i16 non-air count, block container, biome container)
  VarInt block entity count; each: u8 packed xz, i16 y, VarInt type, NBT root (END when empty)
  4 bit sets (VarInt length + i64s): sky mask, block mask, empty sky mask, empty block mask
  VarInt count + arrays (VarInt length + bytes, 2048 each): sky light, block light

Run: python3 chunk_763_764_fixture.py   (exit 0 when every check passes)
"""
import hashlib
import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
with open(os.path.join(HERE, "source_tables.json"), encoding="utf-8") as _f:
    TABLES = json.load(_f)

CHUNK_X, CHUNK_Z = 12, -7
WORLD_MIN_Y = -64
SECTION_COUNT = 24
LIGHT_SECTIONS = SECTION_COUNT + 2
CHEST_LOCAL = (5, 3, 9)  # local x, absolute y, local z; sits on grass at y=2
HEIGHTMAP_NAMES = ["WORLD_SURFACE", "OCEAN_FLOOR", "MOTION_BLOCKING", "MOTION_BLOCKING_NO_LEAVES"]
HEIGHTMAP_BITS = 9  # ceil(log2(384 + 1)); 7 values per long, 37 longs for 256 columns
SKY_ARRAY_BYTES = 2048


# ---------------------------------------------------------------- primitives

def ceil_log2(n):
    return (n - 1).bit_length() if n > 1 else 0


def varint(v):
    v &= 0xFFFFFFFF
    out = bytearray()
    while True:
        b = v & 0x7F
        v >>= 7
        if v:
            out.append(b | 0x80)
        else:
            out.append(b)
            return bytes(out)


class Buf:
    def __init__(self, data):
        self.d = data
        self.p = 0

    def remaining(self):
        return len(self.d) - self.p

    def take(self, n):
        if n < 0 or self.p + n > len(self.d):
            raise ValueError(f"read of {n} at {self.p} runs past {len(self.d)}")
        v = self.d[self.p:self.p + n]
        self.p += n
        return v

    def u8(self):
        return self.take(1)[0]

    def i16(self):
        return struct.unpack(">h", self.take(2))[0]

    def i32(self):
        return struct.unpack(">i", self.take(4))[0]

    def i64(self):
        return struct.unpack(">q", self.take(8))[0]

    def varint(self):
        n = 0
        for i in range(5):
            b = self.u8()
            n |= (b & 0x7F) << (7 * i)
            if not b & 0x80:
                break
        else:
            raise ValueError("VarInt longer than 5 bytes")
        n &= 0xFFFFFFFF
        return n - (1 << 32) if n & 0x80000000 else n


def to_signed64(v):
    v &= 0xFFFFFFFFFFFFFFFF
    return v - (1 << 64) if v >= (1 << 63) else v


# ---------------------------------------------------------------- NBT (subset: End, Int, String, Compound, LongArray)

def nbt_str(s):
    b = s.encode("utf-8")
    return struct.pack(">H", len(b)) + b


def nbt_payload(tag, value):
    if tag == 3:
        return struct.pack(">i", value)
    if tag == 8:
        return nbt_str(value)
    if tag == 12:
        return struct.pack(">i", len(value)) + b"".join(struct.pack(">q", x) for x in value)
    if tag == 10:
        out = bytearray()
        for name, sub, v in value:
            out += bytes([sub]) + nbt_str(name) + nbt_payload(sub, v)
        out += b"\x00"
        return bytes(out)
    raise ValueError(f"unsupported NBT tag {tag}")


def nbt_root(compound, named, name=""):
    """Root compound: named (763 style: type, name, payload) or anonymous (764 style)."""
    return bytes([10]) + (nbt_str(name) if named else b"") + nbt_payload(10, compound)


def nbt_read_payload(b, tag):
    if tag == 3:
        return b.i32()
    if tag == 8:
        n = struct.unpack(">H", b.take(2))[0]
        return b.take(n).decode("utf-8")
    if tag == 12:
        n = b.i32()
        if n < 0:
            raise ValueError("negative long array length")
        return [b.i64() for _ in range(n)]
    if tag == 10:
        out = []
        while True:
            sub = b.u8()
            if sub == 0:
                return out
            n = struct.unpack(">H", b.take(2))[0]
            name = b.take(n).decode("utf-8")
            out.append((name, sub, nbt_read_payload(b, sub)))
    raise ValueError(f"unsupported NBT tag {tag}")


def nbt_read_root(b, named):
    """Returns (name, compound) or (name, None) for TAG_End (no data)."""
    tag = b.u8()
    if tag == 0:
        return "", None
    if tag != 10:
        raise ValueError(f"root tag {tag} is not a compound")
    name = ""
    if named:
        n = struct.unpack(">H", b.take(2))[0]
        name = b.take(n).decode("utf-8")
    return name, nbt_read_payload(b, 10)


# ---------------------------------------------------------------- bit packing (no value spans a long)

def pack_raw(values, bits):
    per = 64 // bits
    mask = (1 << bits) - 1
    longs = []
    for i in range(0, len(values), per):
        acc = 0
        for k, v in enumerate(values[i:i + per]):
            if v < 0 or v > mask:
                raise ValueError(f"value {v} does not fit {bits} bits")
            acc |= v << (k * bits)
        longs.append(to_signed64(acc))
    return longs


def unpack_raw(longs, bits, count):
    per = 64 // bits
    mask = (1 << bits) - 1
    if len(longs) != -(-count // per):
        raise ValueError(f"expected {-(-count // per)} longs for {count} x {bits} bits, got {len(longs)}")
    out = []
    for i in range(count):
        li, k = divmod(i, per)
        out.append(((longs[li] & 0xFFFFFFFFFFFFFFFF) >> (k * bits)) & mask)
    return out


# ---------------------------------------------------------------- paletted containers

def canon_container(values, volume, is_biome):
    """The canonical container for `values` (first-seen palette order), as a vanilla writer chooses."""
    uniq = []
    seen = set()
    for v in values:
        if v not in seen:
            seen.add(v)
            uniq.append(v)
    if len(uniq) == 1:
        return {"kind": "single", "bits": 0, "palette": None, "value": uniq[0], "longs": []}
    if is_biome:
        if len(uniq) <= 8:
            bits, kind = max(1, ceil_log2(len(uniq))), "indirect"
        else:
            bits, kind = 6, "direct"
    else:
        if len(uniq) <= 256:
            bits, kind = max(4, ceil_log2(len(uniq))), "indirect"
        else:
            bits, kind = 15, "direct"
    if kind == "indirect":
        index = {v: i for i, v in enumerate(uniq)}
        raw = [index[v] for v in values]
    else:
        raw = list(values)
    return {"kind": kind, "bits": bits, "palette": uniq if kind == "indirect" else None,
            "value": None, "longs": pack_raw(raw, bits)}


def enc_container(c):
    if c["kind"] == "single":
        return bytes([0]) + varint(c["value"]) + varint(0)
    out = bytearray([c["bits"]])
    if c["kind"] == "indirect":
        out += varint(len(c["palette"]))
        for p in c["palette"]:
            out += varint(p)
    out += varint(len(c["longs"]))
    for x in c["longs"]:
        out += struct.pack(">q", x)
    return bytes(out)


def dec_container(b, volume, is_biome):
    bits = b.u8()
    if bits == 0:
        value = b.varint()
        if b.varint() != 0:
            raise ValueError("single-value container with a data array")
        return {"kind": "single", "bits": 0, "palette": None, "value": value, "longs": []}
    if is_biome:
        if bits > 3 and bits != 6:
            raise ValueError(f"biome bits {bits} is neither indirect (1-3) nor global (6)")
    else:
        if 0 < bits < 4:
            raise ValueError(f"block bits {bits} below the 4-bit minimum")
        if bits > 8 and bits != 15:
            raise ValueError(f"block bits {bits} is neither indirect (4-8) nor global (15)")
    palette = None
    if (is_biome and bits <= 3) or (not is_biome and bits <= 8):
        n = b.varint()
        palette = [b.varint() for _ in range(n)]
    n = b.varint()
    longs = [b.i64() for _ in range(n)]
    kind = "indirect" if palette is not None else "direct"
    per = 64 // bits
    if n != -(-volume // per):
        raise ValueError(f"container has {n} longs, expected {-(-volume // per)}")
    return {"kind": kind, "bits": bits, "palette": palette, "value": None, "longs": longs}


def expand(c, volume):
    if c["kind"] == "single":
        return [c["value"]] * volume
    raw = unpack_raw(c["longs"], c["bits"], volume)
    if c["palette"] is None:
        return raw
    out = []
    for r in raw:
        if r >= len(c["palette"]):
            raise ValueError(f"palette index {r} out of range {len(c['palette'])}")
        out.append(c["palette"][r])
    return out


# ---------------------------------------------------------------- sections, heightmaps, light

def enc_section(nonempty, blocks, biomes):
    return struct.pack(">h", nonempty) + enc_container(blocks) + enc_container(biomes)


def dec_section(b):
    nonempty = b.i16()
    blocks = dec_container(b, 4096, False)
    biomes = dec_container(b, 64, True)
    return {"nonempty": nonempty, "blocks": blocks, "biomes": biomes}


def bitset_bytes(longs):
    out = varint(len(longs))
    for x in longs:
        out += struct.pack(">q", x)
    return out


def bitset_value(mask):
    return [to_signed64(mask)] if mask else []


def dec_bitset(b):
    n = b.varint()
    return [b.i64() for _ in range(n)]


def popcount_longs(longs):
    return sum(bin(x & 0xFFFFFFFFFFFFFFFF).count("1") for x in longs)


# ---------------------------------------------------------------- content and build

def content(tables):
    """World-coordinate block names: a stone/dirt/grass base, one chest, and BULK_COUNT other blocks."""
    cells = {}
    for z in range(16):
        for x in range(16):
            cells[(x, 0, z)] = "stone"
            cells[(x, 1, z)] = "dirt"
            cells[(x, 2, z)] = "grass_block"
    cells[(CHEST_LOCAL[0], CHEST_LOCAL[1], CHEST_LOCAL[2])] = "chest"
    for k, name in enumerate(tables["bulk_names"]):
        cells[(k % 16, 16 + k // 256, (k // 16) % 16)] = name
    return cells


def biome_name(tables, section, x4, y4, z4):
    if section == 4:
        return "plains" if x4 < 2 else "forest"
    if section == 5:
        cycle = tables["biome_cycle"]
        return cycle[((y4 << 4) | (z4 << 2) | x4) % len(cycle)]
    return "plains"


def build(version, tables, cells):
    named = version == "763"
    blocks = tables["blocks"][version]
    biomes = tables["biomes"][version]
    air = blocks["air"]

    sections = []
    nonempty_counts = []
    block_containers = []
    biome_containers = []
    for s in range(SECTION_COUNT):
        base = WORLD_MIN_Y + 16 * s
        vals = [air] * 4096
        for ly in range(16):
            for z in range(16):
                for x in range(16):
                    name = cells.get((x, base + ly, z), "air")
                    vals[(ly << 8) | (z << 4) | x] = blocks[name]
        ne = sum(1 for v in vals if v != air)
        bvals = [0] * 64
        for y4 in range(4):
            for z4 in range(4):
                for x4 in range(4):
                    bvals[(y4 << 4) | (z4 << 2) | x4] = biomes[biome_name(tables, s, x4, y4, z4)]
        bc = canon_container(vals, 4096, False)
        bic = canon_container(bvals, 64, True)
        block_containers.append(bc)
        biome_containers.append(bic)
        nonempty_counts.append(ne)
        sections.append(enc_section(ne, bc, bic))
    buf = b"".join(sections)

    tops = []
    for z in range(16):
        for x in range(16):
            top = None
            for y in range(WORLD_MIN_Y + 16 * SECTION_COUNT - 1, WORLD_MIN_Y - 1, -1):
                if cells.get((x, y, z), "air") != "air":
                    top = y
                    break
            tops.append(top - WORLD_MIN_Y + 1 if top is not None else 0)
    hm_longs = pack_raw(tops, HEIGHTMAP_BITS)
    hm_compound = [(name, 12, list(hm_longs)) for name in HEIGHTMAP_NAMES]

    sky_mask = 0
    for i in range(1, SECTION_COUNT + 1):
        sky_mask |= 1 << i
    empty_sky = (1 << 0) | (1 << (LIGHT_SECTIONS - 1))
    block_mask = 0
    empty_block = (1 << LIGHT_SECTIONS) - 1
    sky_arrays = [bytes([0xFF]) * SKY_ARRAY_BYTES for _ in range(SECTION_COUNT)]

    chest_nbt = [("id", 8, "minecraft:chest"),
                 ("x", 3, CHUNK_X * 16 + CHEST_LOCAL[0]),
                 ("y", 3, CHEST_LOCAL[1]),
                 ("z", 3, CHUNK_Z * 16 + CHEST_LOCAL[2])]
    packed_xz = (CHEST_LOCAL[0] << 4) | CHEST_LOCAL[2]

    out = bytearray(struct.pack(">ii", CHUNK_X, CHUNK_Z))
    out += nbt_root(hm_compound, named)
    out += varint(len(buf)) + buf
    out += varint(1)
    out += bytes([packed_xz]) + struct.pack(">h", CHEST_LOCAL[1])
    out += varint(tables["chest"][version]) + nbt_root(chest_nbt, named)
    out += bitset_bytes(bitset_value(sky_mask))
    out += bitset_bytes(bitset_value(block_mask))
    out += bitset_bytes(bitset_value(empty_sky))
    out += bitset_bytes(bitset_value(empty_block))
    out += varint(len(sky_arrays))
    for a in sky_arrays:
        out += varint(len(a)) + a
    out += varint(0)
    return bytes(out), {"nonempty": nonempty_counts, "block_containers": block_containers,
                        "biome_containers": biome_containers, "tops": tops}


# ---------------------------------------------------------------- parse and re-encode the whole packet

def parse_chunk(payload, named):
    b = Buf(payload)
    x = b.i32()
    z = b.i32()
    hm_name, hm = nbt_read_root(b, named)
    if hm is None:
        raise ValueError("heightmaps: no compound")
    n = b.varint()
    buf = b.take(n)
    sb = Buf(buf)
    sections = [dec_section(sb) for _ in range(SECTION_COUNT)]
    if sb.remaining():
        raise ValueError(f"{sb.remaining()} bytes left after {SECTION_COUNT} sections")
    nbe = b.varint()
    block_entities = []
    for _ in range(nbe):
        packed = b.u8()
        y = b.i16()
        t = b.varint()
        name, data = nbt_read_root(b, named)
        block_entities.append({"packed": packed, "y": y, "type": t, "name": name, "nbt": data})
    light = {
        "sky_mask": dec_bitset(b), "block_mask": dec_bitset(b),
        "empty_sky": dec_bitset(b), "empty_block": dec_bitset(b),
    }
    light["sky"] = [b.take(b.varint()) for _ in range(b.varint())]
    light["block"] = [b.take(b.varint()) for _ in range(b.varint())]
    if b.remaining():
        raise ValueError(f"{b.remaining()} trailing bytes")
    return {"x": x, "z": z, "hm_name": hm_name, "heightmaps": hm, "buffer": buf,
            "sections": sections, "block_entities": block_entities, "light": light}


def encode_chunk(p, named):
    out = bytearray(struct.pack(">ii", p["x"], p["z"]))
    out += nbt_root(p["heightmaps"], named, p["hm_name"])
    buf = b"".join(enc_section(s["nonempty"], s["blocks"], s["biomes"]) for s in p["sections"])
    out += varint(len(buf)) + buf
    out += varint(len(p["block_entities"]))
    for be in p["block_entities"]:
        out += bytes([be["packed"]]) + struct.pack(">h", be["y"]) + varint(be["type"])
        out += b"\x00" if be["nbt"] is None else nbt_root(be["nbt"], named, be["name"])
    lt = p["light"]
    out += bitset_bytes(lt["sky_mask"]) + bitset_bytes(lt["block_mask"])
    out += bitset_bytes(lt["empty_sky"]) + bitset_bytes(lt["empty_block"])
    out += varint(len(lt["sky"])) + b"".join(varint(len(a)) + a for a in lt["sky"])
    out += varint(len(lt["block"])) + b"".join(varint(len(a)) + a for a in lt["block"])
    return bytes(out)


def dec_section_names(container, volume, reverse):
    return [reverse[v] for v in expand(container, volume)]


# ---------------------------------------------------------------- checks

RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    print(("PASS " if ok else "FAIL ") + name + (f" :: {detail}" if detail else ""))


def expected_names(tables, cells, section):
    base = WORLD_MIN_Y + 16 * section
    out = []
    for ly in range(16):
        for z in range(16):
            for x in range(16):
                out.append(cells.get((x, base + ly, z), "air"))
    # index (ly<<8)|(z<<4)|x: built in the same order above
    return out


def expected_biome_names(tables, section):
    out = [None] * 64
    for y4 in range(4):
        for z4 in range(4):
            for x4 in range(4):
                out[(y4 << 4) | (z4 << 2) | x4] = biome_name(tables, section, x4, y4, z4)
    return out


def run_version(version, tables, cells, other_payload_named):
    named = version == "763"
    payload, meta = build(version, tables, cells)
    print(f"-- {version}: payload {len(payload)} bytes, sha256 {hashlib.sha256(payload).hexdigest()}")
    blocks = tables["blocks"][version]
    biomes = tables["biomes"][version]
    rev_b = {v: k for k, v in blocks.items()}
    rev_bi = {v: k for k, v in biomes.items()}

    p = parse_chunk(payload, named)
    check(f"{version} xz", (p["x"], p["z"]) == (CHUNK_X, CHUNK_Z), f"{p['x']},{p['z']}")
    check(f"{version} heightmap root name", p["hm_name"] == ("" if named else ""), repr(p["hm_name"]))
    check(f"{version} heightmap names in order",
          [n for n, _, _ in p["heightmaps"]] == HEIGHTMAP_NAMES)
    check(f"{version} heightmap tags are long arrays", all(t == 12 for _, t, _ in p["heightmaps"]))
    for name, _, longs in p["heightmaps"]:
        vals = unpack_raw(longs, HEIGHTMAP_BITS, 256)
        check(f"{version} {name} decodes to expected tops", vals == meta["tops"],
              f"longs={len(longs)} min={min(vals)} max={max(vals)}")

    ok_nonempty = True
    ok_blocks = True
    ok_biomes = True
    ok_repack = True
    names_by_section = []
    for s, sec in enumerate(p["sections"]):
        vals = expand(sec["blocks"], 4096)
        names = [rev_b[v] for v in vals]
        names_by_section.append(names)
        if names != expected_names(tables, cells, s):
            ok_blocks = False
        air = blocks["air"]
        if sec["nonempty"] != sum(1 for v in vals if v != air) or sec["nonempty"] != meta["nonempty"][s]:
            ok_nonempty = False
        bnames = [rev_bi[v] for v in expand(sec["biomes"], 64)]
        if bnames != expected_biome_names(tables, s):
            ok_biomes = False
        canon = canon_container(vals, 4096, False)
        if canon != sec["blocks"]:
            ok_repack = False
        canon_b = canon_container(expand(sec["biomes"], 64), 64, True)
        if canon_b != sec["biomes"]:
            ok_repack = False
    check(f"{version} non-air counts match", ok_nonempty)
    check(f"{version} all 24x4096 block names match content", ok_blocks)
    check(f"{version} all 24x64 biome names match content", ok_biomes)
    check(f"{version} canonical repack equals decoded containers", ok_repack)

    s4, s5 = p["sections"][4], p["sections"][5]
    check(f"{version} section 4 block palette indirect 4-bit",
          s4["blocks"]["kind"] == "indirect" and s4["blocks"]["bits"] == 4)
    check(f"{version} section 5 block palette global 15-bit",
          s5["blocks"]["kind"] == "direct" and s5["blocks"]["bits"] == 15)
    check(f"{version} section 4 biome palette indirect 1-bit",
          s4["biomes"]["kind"] == "indirect" and s4["biomes"]["bits"] == 1)
    check(f"{version} section 5 biome palette global 6-bit",
          s5["biomes"]["kind"] == "direct" and s5["biomes"]["bits"] == 6)
    check(f"{version} empty sections are single-valued air",
          all(p["sections"][i]["blocks"]["kind"] == "single" and p["sections"][i]["nonempty"] == 0
              for i in (0, 1, 2, 3, 6, 7, 23)))

    be = p["block_entities"]
    check(f"{version} one chest block entity",
          len(be) == 1 and be[0]["type"] == tables["chest"][version] and be[0]["y"] == CHEST_LOCAL[1]
          and be[0]["packed"] == ((CHEST_LOCAL[0] << 4) | CHEST_LOCAL[2]),
          f"type={be[0]['type'] if be else None}")
    if be:
        ids = {n: v for n, _, v in be[0]["nbt"]} if be[0]["nbt"] else {}
        check(f"{version} chest NBT id and coordinates",
              ids.get("id") == "minecraft:chest" and ids.get("x") == CHUNK_X * 16 + CHEST_LOCAL[0]
              and ids.get("z") == CHUNK_Z * 16 + CHEST_LOCAL[2] and ids.get("y") == CHEST_LOCAL[1])

    lt = p["light"]
    sky_n = popcount_longs(lt["sky_mask"])
    empty_sky_n = popcount_longs(lt["empty_sky"])
    check(f"{version} light masks partition 26 sections",
          (popcount_longs(lt["sky_mask"]) + empty_sky_n == LIGHT_SECTIONS)
          and not (set_bits(lt["sky_mask"]) & set_bits(lt["empty_sky"])))
    check(f"{version} sky light arrays match mask, each 2048 bytes",
          len(lt["sky"]) == sky_n and all(len(a) == SKY_ARRAY_BYTES for a in lt["sky"]),
          f"arrays={len(lt['sky'])} mask={sky_n}")
    check(f"{version} no block light arrays", len(lt["block"]) == 0 and popcount_longs(lt["block_mask"]) == 0)

    rebuilt = encode_chunk(p, named)
    check(f"{version} byte round-trip parse->encode", rebuilt == payload,
          f"{len(rebuilt)} vs {len(payload)}")

    # Cross-check: the other reader must not accept these bytes as its own layout.
    wrong = False
    try:
        q = parse_chunk(payload, not named)
        wrong = encode_chunk(q, not named) != payload
    except ValueError:
        wrong = True
    check(f"{version} bytes rejected by the other version's NBT reader", wrong)
    return payload, names_by_section


def set_bits(longs):
    out = set()
    for i, x in enumerate(longs):
        x &= 0xFFFFFFFFFFFFFFFF
        for k in range(64):
            if x >> k & 1:
                out.add(i * 64 + k)
    return out


def main():
    tables = TABLES
    cells = content(tables)
    names_seen = {}
    payloads = {}
    for version in ("763", "764"):
        payloads[version], names_seen[version] = run_version(version, tables, cells, None)

    check("763 and 764 decode to the same block names everywhere",
          names_seen["763"] == names_seen["764"])

    # Corrupted palette index must be rejected, not silently mapped.
    bad = canon_container([0, 1, 2, 3] * 1024, 4096, False)
    bad["longs"] = [to_signed64(0xF)] + bad["longs"][1:]
    try:
        expand(bad, 4096)
        rejected = False
    except ValueError:
        rejected = True
    check("corrupt palette index rejected", rejected)

    passed = sum(1 for _, ok in RESULTS if ok)
    print(f"SUMMARY {passed}/{len(RESULTS)} checks passed")
    return 0 if passed == len(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
