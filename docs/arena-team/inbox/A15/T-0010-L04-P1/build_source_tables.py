#!/usr/bin/env python3
"""T-0010-L04-P1 (A15): builds source_tables.json, the only data the chunk fixture reads.

Test/data tooling only: stdlib, no network. You pass local copies of the pinned source blobs;
this script checks each one against its expected git blob SHA (or SHA256 for ViaVersion files)
before using it, and writes a subset: the block/biome names the fixture uses, with the
numeric ID each pinned version gives them.

Usage:
  python3 build_source_tables.py --dir DIR   (DIR holds the files named in SOURCES below)
"""
import argparse
import hashlib
import json
import os

SOURCES = {
    "763": {
        "protocol": ("p763.json", "ded2ed27cd56818fef731b65738fbe6c7fe0893a"),
        "blocks": ("1.20_blocks.json", "f265dc1be54a0b7d6ee60a541c5c5df2c075a51d"),
        "biomes": ("1.20_biomes.json", "f897032b1b7e7f351bfb74446e9f966f72b1e690"),
        "mapping": ("mapping-1.20.json", "024191b621e44266f66e1b11c2ca0b63c4450fd71201b51f56487ee35a19c024"),
    },
    "764": {
        "protocol": ("p764.json", "e527ecd721cc4c07edc5e1d961daad4c576eeea3"),
        "blocks": ("1.20.2_blocks.json", "053351c02c1a80eda405c7d28491cb1e8899ec30"),
        "biomes": ("1.20.2_biomes.json", "f897032b1b7e7f351bfb74446e9f966f72b1e690"),
        "mapping": ("mapping-1.20.2.json", "d0b054f3241bb0c55169cdb0dbec4235278c3bce3d93428edadefdc0b3fce7b0"),
    },
}
# Git blob SHA for PrismarineJS minecraft-data files; SHA256 for ViaVersion mapping files.
GIT_BLOB_KINDS = ("protocol", "blocks", "biomes")

FIXED_BLOCKS = ["air", "stone", "dirt", "grass_block", "chest"]
BULK_COUNT = 300
BIOME_CYCLE = 9
FIXED_BIOMES = ["plains", "forest"]


def git_blob_sha(data):
    return hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest()


def load(directory, version, kind):
    name, expected = SOURCES[version][kind]
    with open(os.path.join(directory, name), "rb") as f:
        data = f.read()
    if kind in GIT_BLOB_KINDS:
        got = git_blob_sha(data)
    else:
        got = hashlib.sha256(data).hexdigest()
    if got != expected:
        raise SystemExit(f"{version} {kind} {name}: expected {expected}, got {got}")
    return data, got


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dir", required=True)
    ap.add_argument("--out", default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "source_tables.json"))
    args = ap.parse_args()

    out = {"sources": {}, "blocks": {}, "biomes": {}, "chest": {}, "bulk_names": [], "biome_cycle": []}
    all_defaults = {}
    for version in ("763", "764"):
        proto, proto_sha = load(args.dir, version, "protocol")
        blocks_raw, blocks_sha = load(args.dir, version, "blocks")
        biomes_raw, biomes_sha = load(args.dir, version, "biomes")
        mapping_raw, mapping_sha256 = load(args.dir, version, "mapping")
        blocks = sorted(json.loads(blocks_raw), key=lambda b: b["id"])
        biomes = sorted(json.loads(biomes_raw), key=lambda b: b["id"])
        mapping = json.loads(mapping_raw)

        defaults = {b["name"]: b["defaultState"] for b in blocks}
        if len(set(defaults.values())) != len(defaults):
            raise SystemExit(f"{version}: default state IDs are not unique")
        all_defaults[version] = defaults
        if defaults["air"] != 0:
            raise SystemExit(f"{version}: air default is not 0")

        bio = {b["name"]: b["id"] for b in biomes}
        if len(bio) != 64:
            raise SystemExit(f"{version}: expected 64 biomes, got {len(bio)}")

        be = mapping["blockentities"]
        if len(be) != 41 or be.index("chest") != 1:
            raise SystemExit(f"{version}: unexpected block entity mapping")

        out["sources"][version] = {
            "protocol_json_blob": proto_sha,
            "blocks_json_blob": blocks_sha,
            "biomes_json_blob": biomes_sha,
            "viaversion_mapping_sha256": mapping_sha256,
            "protocol_json_bytes": len(proto),
        }
        out["chest"][version] = be.index("chest")
        out["biomes"][version] = {n: bio[n] for n in FIXED_BIOMES}

    # Bulk: first BULK_COUNT non-air blocks in 1.20 id order, excluding the fixed names.
    blocks_763 = sorted(json.loads(load(args.dir, "763", "blocks")[0]), key=lambda b: b["id"])
    skip = set(FIXED_BLOCKS)
    bulk = [b["name"] for b in blocks_763 if b["name"] not in skip and b["defaultState"] != 0][:BULK_COUNT]
    if len(bulk) != BULK_COUNT:
        raise SystemExit("not enough bulk blocks")
    out["bulk_names"] = bulk
    biomes_763 = sorted(json.loads(load(args.dir, "763", "biomes")[0]), key=lambda b: b["id"])
    out["biome_cycle"] = [b["name"] for b in biomes_763[:BIOME_CYCLE]]

    used_blocks = FIXED_BLOCKS + bulk
    used_biomes = FIXED_BIOMES + out["biome_cycle"]
    for version in ("763", "764"):
        d = all_defaults[version]
        missing = [n for n in used_blocks if n not in d]
        if missing:
            raise SystemExit(f"{version}: blocks missing: {missing[:5]}")
        out["blocks"][version] = {n: d[n] for n in used_blocks}
        biome_ids = {}
        # reload the biome map for this version
        raw, _ = load(args.dir, version, "biomes")
        bmap = {b["name"]: b["id"] for b in json.loads(raw)}
        missing_b = [n for n in used_biomes if n not in bmap]
        if missing_b:
            raise SystemExit(f"{version}: biomes missing: {missing_b}")
        out["biomes"][version] = {n: bmap[n] for n in used_biomes}

    out["selection"] = {
        "blocks": "stone, dirt, grass_block, chest fixed; bulk = first 300 non-air blocks by ID excluding fixed names",
        "biomes": "plains, forest fixed; cycle = first 9 biomes by ID",
        "block_entity_type": "index of 'chest' in ViaVersion blockentities (41 entries)",
    }
    with open(args.out, "w", encoding="utf-8") as f:
        json.dump(out, f, indent=1, sort_keys=True)
        f.write("\n")
    print("wrote", args.out, "bytes", os.path.getsize(args.out))


if __name__ == "__main__":
    main()
