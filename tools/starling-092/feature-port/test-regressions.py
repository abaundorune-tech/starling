#!/usr/bin/env python3
"""Static regression checks for helper handoff and localised UI strings.

These do not exercise a renderer, a server, or an Android device.
"""
import json
from pathlib import Path
import re
import unittest

HERE = Path(__file__).resolve().parent


class PortRegressions(unittest.TestCase):
    def test_window_handoffs_resume_meshing_before_renderer_rebuild(self):
        source = (HERE / "multiaccount_display.rs").read_text(encoding="utf-8")
        helper = source.split("fn adopt_window_renderer(", 1)[1].split("\n}", 1)[0]
        enable = helper.index("game.client.streaming.mesh = true;")
        rebuild = helper.index("game.adopt_renderer(renderer);")
        self.assertLess(enable, rebuild)
        self.assertIn("game.client.world_renderer_ready = true;", helper)
        for owner in ("target", "host"):
            self.assertEqual(source.count(f"adopt_window_renderer({owner}, renderer);"), 1)
            self.assertLess(
                source.index(f"{owner}.common.options.headless = false;"),
                source.index(f"adopt_window_renderer({owner}, renderer);"),
            )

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
