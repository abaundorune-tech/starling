# Preview42: optional Material 3, update over Preview41
Scope: display-only update of `io.github.juanluci.starling.preview`. R6.dev is not the baseline. This project uses native Rust UI, not Android Compose; service-level automation/content descriptions cannot prove screen geometry or TalkBack support.

## Trusted build/CI
1. Use a distinct `preview-quarry-md3-42` branch derived from commit `42b679736c1b73468c1a4b816e1286f566c2803a`. Retain the complete Preview41 effective source reconstruction and the exact upstream pin. Keep main and the older Preview41 workflow untouched. Ensure the new workflow checks the new exact ref for both jobs, the push-path includes the new overlay, and its concurrency/artifact names are specific to Preview42.
2. In the **unsigned** job after layer 14, verify the new patch hash and run `git -C "$src" apply --check` before applying. The only new app packaging edit should be VERSION_CODE 41 → 42: same package, versionName, ABI/target, manifest/permissions and signing identity. Run below from the outer fork checkout (QA files shown as `$qa`):
   ```sh
   python3 "$qa/verify_upgrade.py" source "$src" --code 42
   python3 "$qa/test_launcher_entry.py" "$src" tools/starling-092/launcher-redesign/check_launcher.py
   ```
   The source checker compares 20 protected paths/279 files to the reconstructed Preview41 baseline, including the protocol and gameplay remote trees, networking/transport gates (the mixed multiplayer screen is pinned to its fully reviewed postimage as well as the original protocol-selection event block), account/catalog code, Android Java entry and complete source manifest/package script.
3. Keep **all** existing Preview41 native Cargo checks including protocol-772, v26.4, visual-registry and metadata regressions. Build with the unmodified ordinary Preview entry point: `python3 packaging/android/build_apk.py --preview --abi arm64-v8a --profile fast --unsigned-only --protocol-778-dev`. A syntax-only or host-only test isn't an Android compile. Preserve separation between untrusted build code and the checked-in, checkout-free signing job; no keys, cache, or signing files in build outputs, logs, or tests. Keep all pinned actions. Do not switch to release signing/debug signing. Do not publish a Release or to main.
4. In the existing trusted signing job change both version-code matches and compiled-manifest normalization from 41 to 42, and update unsigned/download/output names. **Keep** the exact expected signer, single signer requirement, v2/v3, full normalized compiled manifest SHA, ZIP CRC, arm64-only, permissions and debuggable checks. Independently check downloaded old and new APKs outside the signing job, without any private key:
   ```sh
   python3 "$qa/verify_upgrade.py" apk starling-preview-41-arm64.apk starling-preview-42-arm64.apk --code 42 --build-tools "$ANDROID_HOME/build-tools/35.0.0"
   ```

## Device acceptance (not replaced by source or host tests)
- Use only a dedicated, authorized arm64 QA device with no personal accounts. Prepare a disposable offline profile on signed Preview41, change a harmless local setting and record both; never back up or dump real account credentials. Use `adb -s "$SERIAL" install -r candidate.apk`; do not uninstall, erase data, sign with another key, or force downgrades. Open from the app icon; check previous profile and setting remain.
- Open launcher settings overview; with MD3 initially ON, identify switch center and a nonanimated neighboring control that changes appearance (not the switch). Optional automated round-trip with Python + Pillow:
  ```sh
  python3 "$qa/test_device_toggle.py" --isolated-qa-device --serial "$SERIAL" --tap X Y --crop LEFT TOP RIGHT BOTTOM
  ```
  It toggles twice and compares a local crop, observing PID/Activity and screen dimensions; no screenshot file exported, no installation, no force-stop. An ambiguous device/activity or noisy crop fails closed; manually verify any inconclusive output. If interrupted after the first tap restore the original preference manually.
- Repeat manually from Settings → title menu → multiplayer list/version popup and account back navigation, both orientations and RU/EN. Confirm OFF restores classic controls and no MD3-only overlay, opens the same routes, text stays within bounds, scroll/taps don't collide, no account/profile/version/renderer change. Reopen the app normally with each saved selection. Confirm only explicit Play opens the game; Enter/Escape/Back and disabled items behave as before. Restore original preference. Do not connect to third-party servers to test a UI change.
- Driver/Android lifecycle, physical touch, FPS, exact classics across screens and `adb install -r` are **unverified** until observed on device. Evaluate FPS only with identical workload/scene/graphics/refresh settings; do not report an increase from structure or static tests.
