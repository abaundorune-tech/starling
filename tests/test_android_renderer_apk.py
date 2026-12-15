"""Verify the Android renderer contract against simulated aapt and readelf output."""
import importlib.util
import io
from pathlib import Path
import unittest
from unittest.mock import patch
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    "starling_renderer_apk", ROOT / "tools/starling-092/check-renderer-apk.py"
)
renderer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(renderer)

GLES = "  uses-gl-es: '0x30000'\n"
OPTIONAL = "  uses-feature-not-required: name='android.hardware.vulkan.version' version='4194307'\n"


class RendererManifest(unittest.TestCase):
    def test_accepts_gles_30_with_optional_vulkan(self):
        for value in ("0x30000", "0x00030000"):
            with self.subTest(value=value):
                renderer.check_manifest(GLES.replace("0x30000", value) + OPTIONAL)

    def test_rejects_missing_or_incompatible_es_versions(self):
        for value in ("", "  uses-gl-es: '0x20000'\n", "  uses-gl-es: '0x30001'\n"):
            with self.subTest(value=value), self.assertRaisesRegex(SystemExit, "OpenGL ES"):
                renderer.check_manifest(value + OPTIONAL)

    def test_optional_version_does_not_cancel_other_vulkan_requirements(self):
        for feature in ("version", "level", "compute"):
            line = f"  uses-feature: name='android.hardware.vulkan.{feature}'\n"
            with self.subTest(feature=feature), self.assertRaisesRegex(SystemExit, "requires Vulkan"):
                renderer.check_manifest(GLES + OPTIONAL + line)

    def test_missing_optional_declaration_is_reported(self):
        with self.assertRaisesRegex(SystemExit, "missing optional"):
            renderer.check_manifest(GLES)


def inspect_libraries(files):
    # Each fake library carries its own readelf output. The checker still has
    # to open every library in the APK, including the small startup helpers.
    apk = io.BytesIO()
    with ZipFile(apk, "w") as archive:
        for name, output in files.items():
            archive.writestr("lib/arm64-v8a/" + name, output)

    def read_dynamic(command, *, text):
        return Path(command[-1]).read_text(encoding="utf-8")

    with patch.object(renderer.subprocess, "check_output", side_effect=read_dynamic):
        return renderer.check_native(apk)


class RendererLibraries(unittest.TestCase):
    def test_both_engine_versions_can_ship_with_egl(self):
        for engine in ("libsunrise_android.so", "libhorizon_android.so"):
            with self.subTest(engine=engine):
                self.assertEqual(inspect_libraries({
                    engine: "(NEEDED) Shared library: [libEGL.so]",
                    "libc++_shared.so": "(NEEDED) Shared library: [libc.so]",
                }), 2)

    def test_checks_every_library_even_if_the_engine_uses_only_egl(self):
        for dependency in ("libvulkan.so", "libvulkan.so.1"):
            with self.subTest(dependency=dependency), self.assertRaisesRegex(SystemExit, "libhelper"):
                inspect_libraries({
                    "libsunrise_android.so": "(NEEDED) Shared library: [libEGL.so]",
                    "libhelper.so": f"(NEEDED) Shared library: [{dependency}]",
                })

    def test_empty_or_incomplete_packages_are_rejected(self):
        for files in ({}, {"libhelper.so": ""}):
            with self.subTest(files=files), self.assertRaisesRegex(SystemExit, "missing Starling"):
                inspect_libraries(files)


if __name__ == "__main__":
    unittest.main()
