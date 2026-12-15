#!/usr/bin/env python3
"""Regression checks for helper handoff and localised UI strings.

These do not exercise a renderer, a server, or an Android device.
"""
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
import unittest

HERE = Path(__file__).resolve().parent


class PortRegressions(unittest.TestCase):
    def test_render_lifecycle(self):
        with TemporaryDirectory() as work:
            binary = Path(work) / "render-lifecycle"
            subprocess.run(
                ["rustc", "--edition=2024", "--test", HERE / "render_lifecycle_tests.rs", "-o", binary],
                check=True,
            )
            subprocess.run([binary], check=True)

    def test_all_multiaccount_and_baritone_literal_keys_are_translated(self):
        pattern = re.compile(r'"(starling\.(?:multiaccount|baritone)\.[a-z0-9_.]+)"')
        keys = set()
        for source in HERE.glob("multiaccount*.rs"):
            keys.update(pattern.findall(source.read_text(encoding="utf-8")))
        self.assertTrue(keys)
        locales = {}
        for locale in ("en_us", "ru_ru"):
            data = json.loads((HERE / "lang" / f"{locale}.json").read_text(encoding="utf-8"))
            missing = sorted(key for key in keys if not isinstance(data.get(key), str) or not data[key])
            self.assertEqual(missing, [], f"{locale} has missing strings")
            locales[locale] = data
        for key in keys:
            # Both translations must accept the same number of Minecraft-style arguments.
            count = lambda value: len(re.findall(r"%(?:[0-9]+\$)?s", value))
            self.assertEqual(count(locales["en_us"][key]), count(locales["ru_ru"][key]), key)


if __name__ == "__main__":
    unittest.main()
