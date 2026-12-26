#!/usr/bin/env python3
"""T-0010-L04-P2 (A15): heightmap names/order and empty-form variants, derived from the P1 fixture.

Stdlib only, no network, no Starling code. It does NOT regenerate P1's content: it loads the P1
codec and P1's build(), takes the parsed 763/764 chunk, changes only the heightmap compound (and,
in one variant, the light part), re-encodes, and checks the actual bytes and decoded values.

Source facts used (see heightmap_sources.json):
  - the client uses MOTION_BLOCKING and WORLD_SURFACE, "exhaustive as of 1.20.2" (wiki.vg Chunk Format);
  - the heightmap NBT is a compound with one long array per heightmap, no key order is defined;
  - a missing heightmap is initialised by the client to minimum heights; 0 = blank column.

Run: python3 heightmap_variants_fixture.py   (exit 0 when every check passes)
"""
import hashlib
import importlib.util
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
P1_DIR = os.path.normpath(os.path.join(HERE, "..", "T-0010-L04-P1"))
P1_FILE = os.path.join(P1_DIR, "chunk_763_764_fixture.py")

_spec = importlib.util.spec_from_file_location("p1_fixture", P1_FILE)
p1 = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(p1)

with open(os.path.join(HERE, "heightmap_sources.json"), encoding="utf-8") as _f:
    SOURCES = json.load(_f)

CLIENT_HEIGHTMAPS = ["WORLD_SURFACE", "MOTION_BLOCKING"]
P1_EXTRA = sorted(set(p1.HEIGHTMAP_NAMES) - set(CLIENT_HEIGHTMAPS))  # P1 sent these, the client list lacks them
ALL26 = (1 << p1.LIGHT_SECTIONS) - 1

RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    print(("PASS " if ok else "FAIL ") + name + (f" :: {detail}" if detail else ""))


def sha256_file(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


# ---------------------------------------------------------------- heightmap decoding

def hm_by_name(compound):
    """Name-keyed decode: the only check used as the reference (key order is not part of the format)."""
    out = {}
    for name, tag, value in compound:
        if tag != 12:
            raise ValueError(f"heightmap {name!r} is not a long array")
        if name in out:
            raise ValueError(f"duplicate heightmap {name!r}")
        out[name] = p1.unpack_raw(value, p1.HEIGHTMAP_BITS, 256)
    return out


def hm_by_position(compound, expected_order):
    """A WRONG decoder that assumes a fixed key order; kept to show the name-keyed check is what matters."""
    return {expected_order[i]: p1.unpack_raw(v, p1.HEIGHTMAP_BITS, 256)
            for i, (_, _, v) in enumerate(compound[:len(expected_order)])}


def hm_entries(names, values):
    return [(n, 12, p1.pack_raw(values, p1.HEIGHTMAP_BITS)) for n in names]


def light_bytes(lt):
    out = p1.bitset_bytes(lt["sky_mask"]) + p1.bitset_bytes(lt["block_mask"])
    out += p1.bitset_bytes(lt["empty_sky"]) + p1.bitset_bytes(lt["empty_block"])
    out += p1.varint(len(lt["sky"])) + b"".join(p1.varint(len(a)) + a for a in lt["sky"])
    out += p1.varint(len(lt["block"])) + b"".join(p1.varint(len(a)) + a for a in lt["block"])
    return out


# ---------------------------------------------------------------- variants

VARIANTS = ["base2", "permuted", "missing", "blank", "light_empty"]


def build_variant(version, tables, cells, variant):
    named = version == "763"
    payload_p1, meta = p1.build(version, tables, cells)
    orig = p1.parse_chunk(payload_p1, named)
    tops = meta["tops"]
    light = None
    if variant == "base2":
        hm = hm_entries(CLIENT_HEIGHTMAPS, tops)
    elif variant == "permuted":
        hm = list(reversed(hm_entries(CLIENT_HEIGHTMAPS, tops)))
    elif variant == "missing":
        hm = []
    elif variant == "blank":
        hm = hm_entries(CLIENT_HEIGHTMAPS, [0] * 256)
    elif variant == "light_empty":
        hm = hm_entries(CLIENT_HEIGHTMAPS, tops)
        light = {"sky_mask": [], "block_mask": [], "empty_sky": p1.bitset_value(ALL26),
                 "empty_block": p1.bitset_value(ALL26), "sky": [], "block": []}
    else:
        raise ValueError(variant)
    p = dict(orig)
    p["heightmaps"] = hm
    p["hm_name"] = ""
    if light is not None:
        p["light"] = light
    payload = p1.encode_chunk(p, named)
    return payload_p1, orig, payload, meta, named


def root_len(compound, named):
    return len(p1.nbt_root(compound, named, ""))


def main():
    # Provenance: P1 files and the blobs they were built from must match what this folder records.
    check("P1 generator sha256 matches heightmap_sources.json",
          sha256_file(P1_FILE) == SOURCES["p1_files"]["chunk_763_764_fixture.py"]["sha256"])
    check("P1 source_tables sha256 matches heightmap_sources.json",
          sha256_file(os.path.join(P1_DIR, "source_tables.json")) == SOURCES["p1_files"]["source_tables.json"]["sha256"])
    tables = p1.TABLES
    for v in ("763", "764"):
        check(f"{v} protocol blob sha recorded (P1 tables)",
              tables["sources"][v]["protocol_json_blob"] == SOURCES["protocol_blobs"][v])

    cells = p1.content(tables)

    # P1 as built: records the four-name set and shows the correction needed.
    names_p1 = {}
    for version in ("763", "764"):
        payload_p1, orig, _, _, named = build_variant(version, tables, cells, "base2")
        p1_names = [n for n, _, _ in orig["heightmaps"]]
        names_p1[version] = p1_names
        extra = sorted(set(p1_names) - set(CLIENT_HEIGHTMAPS))
        check(f"{version} P1 reference: extra names are exactly OCEAN_FLOOR and MOTION_BLOCKING_NO_LEAVES",
              extra == P1_EXTRA and set(CLIENT_HEIGHTMAPS) <= set(p1_names),
              f"P1 names={p1_names}; extra={extra} (correction: P2 variants send only {CLIENT_HEIGHTMAPS})")

    results = {}
    for version in ("763", "764"):
        named = version == "763"
        print(f"-- {version}")
        built = {}
        for variant in VARIANTS:
            payload_p1, orig, payload, meta, _ = build_variant(version, tables, cells, variant)
            built[variant] = (payload, payload_p1, orig, meta)
            p = p1.parse_chunk(payload, named)
            check(f"{version} {variant}: byte round-trip", p1.encode_chunk(p, named) == payload,
                  f"{len(payload)} bytes, sha256 {hashlib.sha256(payload).hexdigest()[:16]}")
            if variant in ("base2", "permuted", "blank"):
                names = [n for n, _, _ in p["heightmaps"]]
                want = CLIENT_HEIGHTMAPS if variant != "permuted" else list(reversed(CLIENT_HEIGHTMAPS))
                check(f"{version} {variant}: heightmap names are the client two (order as sent)",
                      sorted(names) == sorted(CLIENT_HEIGHTMAPS) and names == want, f"order={names}")
                dec = hm_by_name(p["heightmaps"])
                if variant == "blank":
                    check(f"{version} blank: every value is 0 (blank column)",
                          all(all(x == 0 for x in dec[n]) for n in CLIENT_HEIGHTMAPS))
                else:
                    check(f"{version} {variant}: values equal the P1 column tops",
                          all(dec[n] == meta["tops"] for n in CLIENT_HEIGHTMAPS),
                          f"min={min(meta['tops'])} max={max(meta['tops'])}")
                results[(version, variant)] = dec
            elif variant == "missing":
                check(f"{version} missing: zero heightmap entries (client initialises minimum)",
                      p["heightmaps"] == [] and hm_by_name(p["heightmaps"]) == {})
            elif variant == "light_empty":
                lt = p["light"]
                check(f"{version} light_empty: no sky/block arrays, all 26 sections empty",
                      lt["sky"] == [] and lt["block"] == [] and lt["sky_mask"] == []
                      and lt["block_mask"] == [] and p1.popcount_longs(lt["empty_sky"]) == 26
                      and p1.popcount_longs(lt["empty_block"]) == 26)

        # Byte-level: the variants change only the heightmap region (or the light tail).
        payload_base, payload_p1, orig_base, _ = built["base2"]
        rp1 = len(p1.nbt_root(p1.parse_chunk(payload_p1, named)["heightmaps"], named, ""))
        for variant in ("base2", "permuted", "missing", "blank"):
            payload, _, _, _ = built[variant]
            rv = len(p1.nbt_root(p1.parse_chunk(payload, named)["heightmaps"], named, ""))
            check(f"{version} {variant}: header and everything after heightmaps identical to P1 bytes",
                  payload[:8] == payload_p1[:8] and payload[8 + rv:] == payload_p1[8 + rp1:])
        payload_le, _, _, _ = built["light_empty"]
        p_le = p1.parse_chunk(payload_le, named)
        rle = len(p1.nbt_root(p_le["heightmaps"], named, ""))
        p1_light = light_bytes(p1.parse_chunk(payload_p1, named)["light"])
        le_light = light_bytes(p_le["light"])
        check(f"{version} light_empty: sections and block entities identical to P1 bytes",
              payload_le[8 + rle:len(payload_le) - len(le_light)]
              == payload_p1[8 + rp1:len(payload_p1) - len(p1_light)])

    # Name-keyed decoding is order independent; bytes are not.
    for version in ("763", "764"):
        named = version == "763"
        pb = built_bytes(version, tables, cells, "base2")
        pp = built_bytes(version, tables, cells, "permuted")
        check(f"{version} permuted bytes differ from base2 bytes", pb != pp)
        check(f"{version} permuted decodes to the same heightmaps by name",
              results[(version, "permuted")] == results[(version, "base2")])
        # Sensitivity of the checker itself. In-memory only, not a fixture: here the two heightmaps differ,
        # because P1's two arrays are equal (so a value swap is invisible in the P1-derived fixtures).
        vals_w = results[(version, "base2")]["WORLD_SURFACE"]
        vals_m = list(vals_w)
        vals_m[0] = vals_m[0] + 1
        compound = [("MOTION_BLOCKING", 12, p1.pack_raw(vals_m, p1.HEIGHTMAP_BITS)),
                    ("WORLD_SURFACE", 12, p1.pack_raw(vals_w, p1.HEIGHTMAP_BITS))]
        good = hm_by_name(compound)
        bad = hm_by_position(compound, CLIENT_HEIGHTMAPS)
        check(f"{version} name-keyed decode is right for differing values, position-based decode is caught",
              good["WORLD_SURFACE"] == vals_w and good["MOTION_BLOCKING"] == vals_m
              and bad["WORLD_SURFACE"] != vals_w)

    # Cross-version: same names and values after decoding.
    check("763 base2 and 764 base2 decode to the same heightmaps by name",
          results[("763", "base2")] == results[("764", "base2")])

    passed = sum(1 for _, ok in RESULTS if ok)
    print(f"SUMMARY {passed}/{len(RESULTS)} checks passed")
    return 0 if passed == len(RESULTS) else 1


def built_bytes(version, tables, cells, variant):
    return build_variant(version, tables, cells, variant)[2]


if __name__ == "__main__":
    sys.exit(main())
