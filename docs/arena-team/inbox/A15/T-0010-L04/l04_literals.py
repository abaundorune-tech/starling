#!/usr/bin/env python3
"""T-0010-L04 (A15): generate byte/long literals for the Rust fixture model from the P1 encoder.

Stdlib only, no network. It imports the P1 generator (unchanged), makes the literals, decodes each
one back with the P1 reader, checks it, and writes l04_literals.rs (included by l04_chunk_model.rs).

Run: python3 l04_literals.py            (exit 0 when every check passes)
"""
import importlib.util
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
P1_DIR = os.path.normpath(os.path.join(HERE, "..", "T-0010-L04-P1"))

_spec = importlib.util.spec_from_file_location("p1_fixture", os.path.join(P1_DIR, "chunk_763_764_fixture.py"))
p1 = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(p1)

FAILS = []


def check(name, ok, detail=""):
    print(("PASS " if ok else "FAIL ") + name + (f" :: {detail}" if detail else ""))
    if not ok:
        FAILS.append(name)


def hexb(b):
    return ", ".join(f"0x{x:02x}" for x in b)


def rust_bytes(name, b):
    return f"pub const {name}: &[u8] = &[{hexb(b)}];"


def rust_longs(name, longs):
    return f"pub const {name}: [i64; {len(longs)}] = [{', '.join(str(int(x)) for x in longs)}];"


# 1. Empty named compound (763 style: type, empty name, payload) and anonymous (764 style).
EMPTY_763 = p1.nbt_root({}, True, "")
EMPTY_764 = p1.nbt_root({}, False)
check("EMPTY_763 literal decodes as named root with empty compound",
      p1.nbt_read_root(p1.Buf(EMPTY_763), True) == ("", []))
check("EMPTY_764 literal decodes as anonymous root with empty compound",
      p1.nbt_read_root(p1.Buf(EMPTY_764), False) == ("", []))

# 2. Two long arrays, both key orders. Values are small and distinct so a swap is visible.
A_ENTRIES = [("WORLD_SURFACE", 12, [1, -2, 3]), ("MOTION_BLOCKING", 12, [4, 5, -6])]
B_ENTRIES = list(reversed(A_ENTRIES))
TWO_763_A = p1.nbt_root(A_ENTRIES, True, "")
TWO_763_B = p1.nbt_root(B_ENTRIES, True, "")
TWO_764_A = p1.nbt_root(A_ENTRIES, False)
TWO_764_B = p1.nbt_root(B_ENTRIES, False)


def as_map(compound):
    return {n: v for n, _, v in compound}


check("TWO_763_A decodes to name->array map",
      as_map(p1.nbt_read_root(p1.Buf(TWO_763_A), True)[1]) == {"WORLD_SURFACE": [1, -2, 3], "MOTION_BLOCKING": [4, 5, -6]})
check("TWO_763_B decodes to the same map, bytes differ from A",
      as_map(p1.nbt_read_root(p1.Buf(TWO_763_B), True)[1]) == as_map(p1.nbt_read_root(p1.Buf(TWO_763_A), True)[1])
      and TWO_763_A != TWO_763_B)
check("TWO_764_A/B decode to the same map, bytes differ",
      as_map(p1.nbt_read_root(p1.Buf(TWO_764_A), False)[1]) == as_map(p1.nbt_read_root(p1.Buf(TWO_764_B), False)[1])
      and TWO_764_A != TWO_764_B)

# 3. Exact P1 heightmap packing: 256 columns, 9 bits, 37 longs, from the P1 base2 tops.
cells_tables = p1.TABLES
cells = p1.content(cells_tables)
_, meta = p1.build("763", cells_tables, cells)
TOPS = meta["tops"]
PACKED = p1.pack_raw(TOPS, p1.HEIGHTMAP_BITS)
check("P1 tops: 256 columns", len(TOPS) == 256, f"len={len(TOPS)}")
check("P1 packed heightmap: 37 longs", len(PACKED) == 37, f"len={len(PACKED)}")
check("P1 packing round-trips", p1.unpack_raw(PACKED, p1.HEIGHTMAP_BITS, 256) == TOPS)
check("P1 tops within 0..384", all(0 <= t <= 384 for t in TOPS), f"min={min(TOPS)} max={max(TOPS)}")

# 4. Block registry literals: name -> state id from P1's pinned 763 blocks table (1.20, default states).
#    The Rust side receives the registry as data. A second, synthetic registry (same names, other
#    IDs) is generated to show that no numeric ID is fixed in the model.
blocks763 = cells_tables["blocks"]["763"]
PALETTE_NAMES = ["air", "stone", "grass_block", "dirt", "oak_planks", "chest"]
REG_A = [(n, int(blocks763[n])) for n in PALETTE_NAMES]
check("REG_A ids match P1 pinned blocks table (air 0, stone 1, grass_block 9, dirt 10, oak_planks 15, chest 2955)",
      REG_A == [("air", 0), ("stone", 1), ("grass_block", 9), ("dirt", 10), ("oak_planks", 15), ("chest", 2955)],
      str(REG_A))
REG_B = [(n, 5000 + 7 * i) for i, n in enumerate(reversed(PALETTE_NAMES))]

# 5. Empty light for 26 sections (24 chunk sections + 2 border), all masks as bitsets.
LIGHT_SECTIONS = p1.LIGHT_SECTIONS
ALL = (1 << LIGHT_SECTIONS) - 1
EMPTY_SKY_MASK_LONGS = p1.bitset_value(ALL)
check("light: 26 sections", LIGHT_SECTIONS == 26, f"{LIGHT_SECTIONS}")
check("light: empty bitset value has 26 bits", p1.popcount_longs(EMPTY_SKY_MASK_LONGS) == 26)

# 6. Expected values used by the Rust tests, checked independently here.
check("REG_B translation of PALETTE_NAMES is [5035, 5028, 5021, 5014, 5007, 5000]",
      [dict(REG_B)[n] for n in PALETTE_NAMES] == [5035, 5028, 5021, 5014, 5007, 5000])
check("REG_A translation of PALETTE_NAMES is [0, 1, 9, 10, 15, 2955]",
      [dict(REG_A)[n] for n in PALETTE_NAMES] == [0, 1, 9, 10, 15, 2955])
P1_SKY = 0x1FFFFFE
P1_EMPTY_SKY = 0x2000001
check("p1-style light: sky bits 1..24 (24 bits), empty sky bits 0 and 25, disjoint",
      bin(P1_SKY).count("1") == 24 and (P1_SKY & P1_EMPTY_SKY) == 0 and P1_SKY >> 1 & 0xFFFFFF == 0xFFFFFF
      and P1_EMPTY_SKY == (1 | (1 << 25)))
check("empty light bitset equals 2**26 - 1", EMPTY_SKY_MASK_LONGS == [(1 << 26) - 1])
check("P1 light sky array size constant is 2048", getattr(p1, "SKY_ARRAY_BYTES", None) == 2048,
      f"{getattr(p1, 'SKY_ARRAY_BYTES', None)}")

# 7. R1 checks: literal lengths and the exact leftover after a cross-form read (mirrors the Rust tests).
check("EMPTY_763 literal is 4 bytes", len(EMPTY_763) == 4, f"len={len(EMPTY_763)}")
check("EMPTY_764 literal is 2 bytes", len(EMPTY_764) == 2, f"len={len(EMPTY_764)}")
_b = p1.Buf(EMPTY_763)
_b.u8()
_b.u8()
check("EMPTY_763 read anonymously consumes 2 bytes, leaves 2 (R1 expectation TrailingBytes(2))",
      _b.remaining() == 2, f"remaining={_b.remaining()}")
_b = p1.Buf(TWO_763_A)
_b.u8()
_b.u8()
check("TWO_763_A read anonymously leaves len-2 bytes",
      _b.remaining() == len(TWO_763_A) - 2, f"remaining={_b.remaining()} len={len(TWO_763_A)}")
_name_len = int.from_bytes(TWO_764_A[1:3], "big")
check("TWO_764_A read as named: name length 3072 runs past the buffer",
      _name_len == 3072 and _name_len > len(TWO_764_A) - 3, f"name_len={_name_len} len={len(TWO_764_A)}")

# ---------------------------------------------------------------- write Rust include
lines = [
    "// Generated by l04_literals.py from the P1 encoder. Do not edit by hand.",
    "// Source: docs/arena-team/inbox/A15/T-0010-L04-P1/chunk_763_764_fixture.py (sha256 03b681c5…)",
    "",
    "// Named root (763): type 0x0a, name length 0, end.",
    rust_bytes("EMPTY_763", EMPTY_763),
    "// Anonymous root (764): type 0x0a, end.",
    rust_bytes("EMPTY_764", EMPTY_764),
    "",
    "// Two long arrays, order A then B (763 named root, empty root name).",
    rust_bytes("TWO_763_A", TWO_763_A),
    rust_bytes("TWO_763_B", TWO_763_B),
    "// The same two arrays for 764 (anonymous root).",
    rust_bytes("TWO_764_A", TWO_764_A),
    rust_bytes("TWO_764_B", TWO_764_B),
    "",
    "// P1 base2 column tops packed with 9 bits per column (256 columns, 7 per long, 37 longs).",
    rust_longs("P1_TOPS_PACKED", PACKED),
    f"pub const P1_TOPS_MIN: i64 = {min(TOPS)};",
    f"pub const P1_TOPS_MAX: i64 = {max(TOPS)};",
    "",
    "// Block registry (name -> state id). REG_A is from the P1 pinned 763 table; REG_B is synthetic.",
    "pub const REG_A: &[(&str, i32)] = &[" + ", ".join(f'("{n}", {v})' for n, v in REG_A) + "];",
    "pub const REG_B: &[(&str, i32)] = &[" + ", ".join(f'("{n}", {v})' for n, v in REG_B) + "];",
    "pub const PALETTE_NAMES: &[&str] = &[" + ", ".join(f'"{n}"' for n in PALETTE_NAMES) + "];",
    "",
    "// Empty light: sky and block masks are empty; the empty bitsets cover all 26 sections.",
    rust_longs("EMPTY_SECTION_BITS_26", EMPTY_SKY_MASK_LONGS),
    "",
]
with open(os.path.join(HERE, "l04_literals.rs"), "w", encoding="utf-8") as f:
    f.write("\n".join(lines))

print(f"SUMMARY failures={len(FAILS)}")
sys.exit(0 if not FAILS else 1)
