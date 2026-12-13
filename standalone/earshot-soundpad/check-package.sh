#!/usr/bin/env bash
# Проверяет готовый .hmod/.smod: это пакет Earshot + Soundpad, и в нём есть всё нужное.
#
#   bash check-package.sh out/Earshot-Soundpad.smod
#   bash check-package.sh out/*.hmod out/*.smod
#
# Код возврата: 0 — пакет полный, 1 — чего-то нет (сказано, чего), 2 — файл не читается.
set -euo pipefail

[ "$#" -ge 1 ] || { echo "usage: $0 <file.hmod|file.smod>…" >&2; exit 2; }

fail=0

check() { # <файл>
  local f=$1 kind manifest listing
  if [ ! -f "$f" ]; then echo "✗ $f: нет такого файла"; fail=1; return; fi
  listing=$(unzip -l "$f" 2>/dev/null) || { echo "✗ $(basename "$f"): не читается как zip"; fail=1; return; }

  case "$f" in
    *.hmod) kind=Horizon; manifest=horizon-mod.toml ;;
    *.smod) kind=Sunrise; manifest=sunrise-mod.toml ;;
    *) echo "✗ $(basename "$f"): не .hmod и не .smod"; fail=1; return ;;
  esac

  local missing=()
  has() { printf '%s\n' "$listing" | grep -qE "[[:space:]]$1\$"; }
  for required in \
    "$manifest" Cargo.toml Cargo.lock icon.png \
    src/lib.rs src/client.rs \
    src/core/src/soundpad.rs src/core/src/mp3.rs src/core/src/mp3_bitstream.rs \
    src/core/src/browser.rs src/core/src/menu.rs \
    COPYING-mp3dec-MIT COPYING-mp3dec-APACHE \
    site/index.html site/app.js site/serve.py \
    assets/earshot/lang/en_us.json assets/earshot/lang/ru_ru.json
  do has "$required" || missing+=("$required"); done

  # Мусор сборки внутрь попадать не должен.
  local junk
  junk=$(printf '%s\n' "$listing" | grep -cE '[[:space:]](target/|\.horizon/|\.sunrise/|work/)' || true)

  if [ "${#missing[@]}" -gt 0 ]; then
    echo "✗ $(basename "$f") ($kind): не хватает: ${missing[*]}"
    fail=1
    return
  fi

  local version id files
  version=$(unzip -p "$f" "$manifest" | sed -n 's/^version *= *"\([^"]*\)".*/\1/p')
  id=$(unzip -p "$f" "$manifest" | sed -n 's/^id *= *"\([^"]*\)".*/\1/p')
  files=$(printf '%s\n' "$listing" | tail -1 | awk '{print $2}')
  [ "$junk" -eq 0 ] || { echo "✗ $(basename "$f"): внутри мусор сборки ($junk строк target/.horizon/.sunrise)"; fail=1; return; }
  [ -n "$version" ] || { echo "✗ $(basename "$f") ($kind): в $manifest нет version"; fail=1; return; }

  local mark=✓ extra=""
  case "$version" in
    *+soundpad.*) ;;
    *) mark=✗ extra=" — версия без «+soundpad»: это обычный Earshot, а не Soundpad-сборка"; fail=1 ;;
  esac
  printf '%s %s (%s)%s\n' "$mark" "$(basename "$f")" "$kind" "$extra"
  printf '    id %s, версия %s, %s файлов, %s байт\n' "$id" "$version" "$files" "$(stat -c%s "$f")"
  printf '    sha256 %s\n' "$(sha256sum "$f" | cut -d' ' -f1)"
}

for f in "$@"; do check "$f"; done
exit "$fail"
