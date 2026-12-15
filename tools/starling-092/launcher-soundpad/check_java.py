#!/usr/bin/env python3
"""Compile Starling Java against the cached SDK; resolution stubs represent real value resources."""
import argparse
import collections
import re
from pathlib import Path
import subprocess
import xml.etree.ElementTree as ET


def write_resource_stubs(source_root, theme_source, output):
    values = collections.defaultdict(set)
    for res in ("res", "res-preview"):
        for directory in sorted((source_root / res).glob("*")):
            kind = directory.name.split("-", 1)[0]
            for file in sorted(directory.iterdir()):
                if not file.is_file():
                    continue
                if kind != "values":
                    values[kind].add(file.name.split(".", 1)[0])
                    continue
                if file.suffix != ".xml":
                    continue
                for element in ET.parse(file).getroot():
                    name = element.attrib.get("name")
                    if not name or element.tag.startswith("declare-"):
                        continue
                    real_kind = element.attrib.get("type") if element.tag == "item" else element.tag
                    if real_kind:
                        if real_kind.endswith("-array"):
                            real_kind = "array"
                        values[real_kind].add(name.replace(".", "_"))
    # build_apk.link_resources generates these six palette entries before aapt2.
    palette = theme_source.read_text(encoding="utf-8").split("pub const DARK: Palette = Palette {", 1)[1].split("};", 1)[0]
    provided = set(re.findall(r"(\w+): 0x[0-9a-fA-F]{6}", palette))
    generated = {"page", "rule", "ink", "ink_soft", "accent", "on_accent"}
    if not generated <= provided:
        raise ValueError(f"source palette missing generated colors: {generated - provided}")
    values["color"].update(f"starling_{name}" for name in generated)
    lines = ["package io.github.juanluci.starling;", "public final class R {"]
    for kind, names in sorted(values.items()):
        kind = kind.replace("-", "_")
        lines.append(f"  public static final class {kind} {{")
        for idx, name in enumerate(sorted(names), 1):
            lines.append(f"    public static final int {name} = {idx};")
        lines.append("  }")
    output.write_text("\n".join(lines + ["}", ""]), encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tree", type=Path)
    parser.add_argument("sdk", type=Path, help="directory with ecj.jar and API 36 android.jar")
    parser.add_argument("out", type=Path, help="isolated compile output directory")
    args = parser.parse_args()
    source = args.tree / "packaging/android"
    args.out.mkdir(parents=True, exist_ok=True)
    names = sorted((source / "java").rglob("*.java"))
    if not names:
        parser.error("could not locate Android Java files")
    stub = args.out / "R.java"
    write_resource_stubs(source, args.tree / "crates/sunrise-theme/src/lib.rs", stub)
    subprocess.run(
        ["java", "-jar", str(args.sdk / "ecj.jar"), "-8", "-nowarn",
         "-encoding", "UTF-8", "-cp", str(args.sdk / "android.jar"),
         "-proc:none", "-d", str(args.out / "classes"),
         *map(str, names), str(stub)],
        check=True,
    )
    print(f"Compiled {len(names)} Starling Java source files (ECJ, API 36). Packaging not tested.")


if __name__ == "__main__":
    main()
