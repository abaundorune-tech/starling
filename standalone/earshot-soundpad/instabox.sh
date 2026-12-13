#!/usr/bin/env bash
# Earshot + Soundpad: сборка мода в чистой Linux-песочнице (Instant Box, Ubuntu 22.04/24.04,
# любая Debian/Ubuntu-машина, Codespaces). Нужен интернет; всё остальное ставится само.
#
#   curl -fsSL "https://github.com/abaundorune-tech/starling/raw/arena/e5132275-starling/standalone/earshot-soundpad/instabox.sh" -o build.sh
#   bash build.sh            # оба пакета: .smod (Sunrise) и .hmod (Horizon)
#   bash build.sh smod       # только .smod
#   bash build.sh hmod       # только .hmod
#
# Результат: ./out/Earshot-Soundpad.smod и ./out/Earshot-Soundpad.hmod, журналы — ./out/logs/.
#
# Как это работает: репозиторий хранит мод архивами-исходниками (.hmod и .smod — это zip с
# Rust-исходниками мода). Скрипт делает sparse-клон, распаковывает архивы, ставит официальные
# инструменты (cargo-sunrise-mod от Sunrise; cargo-horizon-mod из Horizon на пине мода) и
# собирает пакеты заново — тем же кодом, которым это делает лаунчер.
#
# .smod собирается по-настоящему: инструмент компилирует мод против SDK (настоящий rustc).
# .hmod — пакет-исходник: Horizon компилирует мод при установке в лаунчере, поэтому здесь
# сборка = проверка манифеста, скачивание SDK, скан uses.json и упаковка.
#
# Переменные: BRANCH, REPO, OUT, WORK, INSTALL_DEPS=0 (не звать apt), SMOD_TOOL=source
# (сразу собрать cargo-sunrise-mod из тега v0.9.2, без готового бинарника).
set -euo pipefail
umask 022

WHAT=${1:-both}
case "$WHAT" in
  smod|hmod|both) ;;
  -h|--help|help) sed -n '2,22p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
  *) echo "аргумент: smod | hmod | both" >&2; exit 2 ;;
esac

BRANCH=${BRANCH:-arena/e5132275-starling}
REPO=${REPO:-https://github.com/abaundorune-tech/starling.git}
OUT=${OUT:-$PWD/out}
WORK=${WORK:-$PWD/work}
SRC=$WORK/src
INSTALL_DEPS=${INSTALL_DEPS:-1}
SMOD_TOOL=${SMOD_TOOL:-prebuilt}
TOOLS=$OUT/tools
HORIZON_REV_DEFAULT=f1bb66f353cf67f2aa4665293fc75c8d91186fc7

# Всё, что не является полезным выводом, идёт в stderr: функции, чей stdout ловят через $( ),
# печатают туда только путь к инструменту.
log()  { printf '\n=== %s\n' "$*" >&2; }
note() { printf '    %s\n' "$*" >&2; }
die()  { printf '\nerror: %s\n' "$*" >&2; exit 1; }

mkdir -p "$OUT/logs" "$WORK"

# ---------------------------------------------------------------- 1. зависимости
log "1/5 Зависимости"
need=""
for t in git curl tar xz unzip; do command -v "$t" >/dev/null 2>&1 || need="$need $t"; done
if [ -n "$need" ] && [ "$INSTALL_DEPS" = 1 ]; then
  command -v apt-get >/dev/null 2>&1 || die "нет apt-get, поставьте вручную:$need"
  SUDO=""; [ "$(id -u)" -ne 0 ] && SUDO="sudo"
  $SUDO apt-get update -qq >>"$OUT/logs/apt.log" 2>&1 || true
  # build-essential/pkg-config/libasound2-dev: сборка earshot-core (cpal -> ALSA) на Linux.
  $SUDO apt-get install -y -qq git curl tar xz-utils unzip ca-certificates \
    build-essential pkg-config libasound2-dev >>"$OUT/logs/apt.log" 2>&1 \
    || { tail -20 "$OUT/logs/apt.log" >&2; die "apt-get install не удался (лог: $OUT/logs/apt.log)"; }
elif [ -n "$need" ]; then
  die "нет:$need (INSTALL_DEPS=0)"
fi
note "git $(git --version | awk '{print $3}'), tar, unzip — на месте"

# ---------------------------------------------------------------- 2. исходники
log "2/5 Исходники ($BRANCH)"
if [ ! -d "$SRC/.git" ]; then
  rm -rf "$SRC"
  # Ветка сессии может исчезнуть после слияния: тогда берём основную.
  for branch in "$BRANCH" starling main; do
    if git clone --depth 1 --filter=blob:none --sparse --branch "$branch" "$REPO" "$SRC" \
         >>"$OUT/logs/clone.log" 2>&1; then
      BRANCH=$branch
      break
    fi
    rm -rf "$SRC"
  done
  [ -d "$SRC/.git" ] || {
    tail -15 "$OUT/logs/clone.log" >&2
    die "git clone не удался. Какие ветки есть:
    git ls-remote --heads $REPO"; }
  git -C "$SRC" sparse-checkout set standalone/earshot-soundpad >>"$OUT/logs/clone.log" 2>&1
else
  git -C "$SRC" fetch --depth 1 origin "$BRANCH" >>"$OUT/logs/clone.log" 2>&1 || true
  git -C "$SRC" reset -q --hard FETCH_HEAD 2>/dev/null || true
fi
MOD=$SRC/standalone/earshot-soundpad
{ [ -f "$MOD/Earshot-Soundpad.hmod" ] && [ -f "$MOD/Earshot-Soundpad.smod" ]; } \
  || die "в $MOD нет архивов .hmod/.smod (ветка $BRANCH?)"
note "$(du -sh "$MOD" | cut -f1), коммит $(git -C "$SRC" rev-parse --short HEAD)"

# Распаковка: .hmod/.smod — zip с исходниками мода.
unpack() { # <архив> <папка>
  local zip=$1 dir=$2
  rm -rf "$dir"; mkdir -p "$dir"
  unzip -q "$zip" -d "$dir" || die "не распаковался $zip"
  [ -f "$dir/src/lib.rs" ] || die "в $zip нет src/lib.rs — это не тот архив?"
}

HZ_REV=$(unzip -p "$MOD/Earshot-Soundpad.hmod" horizon-mod.toml | sed -n 's/^horizon *= *"\([^"]*\)".*/\1/p')
SR_REV=$(unzip -p "$MOD/Earshot-Soundpad.smod" sunrise-mod.toml | sed -n 's/^sunrise *= *"\([^"]*\)".*/\1/p')
HZ_REV=${HZ_REV:-$HORIZON_REV_DEFAULT}
note "пин Horizon: ${HZ_REV:0:12}…  пин Sunrise: ${SR_REV:0:12}…"

# ---------------------------------------------------------------- 3. Rust
log "3/5 Rust (rustup)"
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v cargo >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o "$WORK/rustup.sh" \
    || die "не скачался rustup.sh — нет выхода на sh.rustup.rs?"
  sh "$WORK/rustup.sh" -y --profile minimal --default-toolchain stable >>"$OUT/logs/rustup.log" 2>&1 \
    || { tail -20 "$OUT/logs/rustup.log" >&2; die "rustup не установился"; }
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
fi
command -v cargo >/dev/null || die "cargo не найден после rustup"

# Инструментам нужен Rust не старше 1.95; если системный старше — обновляю stable
# (у SDK свой toolchain, его rustup поставит сам).
rust_ok=$(awk -v v="$(rustc --version | awk '{print $2}')" 'BEGIN{
  split(v,a,"."); got=a[1]*1000+a[2];
  print (got >= 1095) ? "yes" : "no" }')
if [ "$rust_ok" != yes ] && command -v rustup >/dev/null 2>&1; then
  note "rustc $(rustc --version | awk '{print $2}') старее нужного — обновляю stable"
  rustup toolchain install stable --profile minimal >>"$OUT/logs/rustup.log" 2>&1 || true
  rustup default stable >>"$OUT/logs/rustup.log" 2>&1 || true
fi
note "$(cargo --version); $(rustc --version)"

# ---------------------------------------------------------------- 4. инструменты
mkdir -p "$TOOLS"

# Путь к готовому бинарнику Sunrise; качает его один раз.
sunrise_prebuilt() {
  local bin=$TOOLS/sunrise/cargo-sunrise-mod
  [ -x "$bin" ] && { echo "$bin"; return; }
  mkdir -p "$TOOLS/sunrise"
  local base=https://github.com/sunrise-org/sunrise/releases/download/mod-tool
  if curl -fsSL -m 600 "$base/tool-x86_64-unknown-linux-gnu.tar.xz" \
       -o "$TOOLS/sunrise/tool.tar.xz" >>"$OUT/logs/sunrise-tool.log" 2>&1 \
     && tar -tJf "$TOOLS/sunrise/tool.tar.xz" >/dev/null 2>&1; then
    tar -xJf "$TOOLS/sunrise/tool.tar.xz" -C "$TOOLS/sunrise" >>"$OUT/logs/sunrise-tool.log" 2>&1
    # В архиве инструмент лежит в корне (так его и публикует Sunrise).
    local found=$TOOLS/sunrise/cargo-sunrise-mod
    [ -f "$found" ] || found=$(find "$TOOLS/sunrise" -maxdepth 2 -type f \
      -name 'cargo-sunrise-mod*' ! -name '*.tar.xz' | head -1)
    if [ -n "$found" ] && [ -f "$found" ]; then
      chmod +x "$found"
      [ "$found" = "$bin" ] || cp -f "$found" "$bin"
      echo "$bin"; return
    fi
  fi
  return 1
}

# Путь к cargo-sunrise-mod, собранному из исходников starling v0.9.2 (версия, которой
# собран этот мод).
sunrise_from_source() {
  local bin=$TOOLS/sunrise-src/cargo-sunrise-mod
  [ -x "$bin" ] && { echo "$bin"; return; }
  mkdir -p "$TOOLS/sunrise-src"
  curl -fsSL -m 900 "https://codeload.github.com/starling-client/starling/tar.gz/refs/tags/v0.9.2" \
    -o "$TOOLS/sunrise-src/src.tar.gz" >>"$OUT/logs/sunrise-tool.log" 2>&1 \
    || die "не скачался исходник starling v0.9.2"
  mkdir -p "$TOOLS/sunrise-src/src"
  tar -xzf "$TOOLS/sunrise-src/src.tar.gz" -C "$TOOLS/sunrise-src/src" --strip-components=1
  # --locked держит версии из их Cargo.lock; если он рассинхронизирован (так бывает в тегах),
  # повторяю без него — иначе сборка инструмента падает на ровном месте.
  cargo install --locked --path "$TOOLS/sunrise-src/src/crates/cargo-sunrise-mod" \
    --root "$TOOLS/sunrise-src" >>"$OUT/logs/sunrise-tool.log" 2>&1 \
    || cargo install --path "$TOOLS/sunrise-src/src/crates/cargo-sunrise-mod" \
      --root "$TOOLS/sunrise-src" >>"$OUT/logs/sunrise-tool.log" 2>&1 || {
      tail -25 "$OUT/logs/sunrise-tool.log" >&2
      die "cargo-sunrise-mod не собрался (лог: $OUT/logs/sunrise-tool.log)"; }
  # `cargo install --root` кладёт бинарник в <root>/bin: переношу его к ожидаемому пути.
  local made=$TOOLS/sunrise-src/bin/cargo-sunrise-mod
  [ -x "$made" ] || made=$(find "$TOOLS/sunrise-src/bin" -maxdepth 1 -type f -name 'cargo-sunrise-mod*' | head -1)
  [ -n "$made" ] && [ -f "$made" ] || die "cargo install не оставил cargo-sunrise-mod в $TOOLS/sunrise-src/bin"
  cp -f "$made" "$bin"; chmod +x "$bin"
  echo "$bin"
}

horizon_tool() {
  local bin=$TOOLS/horizon/bin/cargo-horizon-mod
  [ -x "$bin" ] && { echo "$bin"; return; }
  log "cargo-horizon-mod: из исходников Horizon @ ${HZ_REV:0:12}… (несколько минут)"
  mkdir -p "$TOOLS/horizon"

  # Тарбол одного коммита быстрее и надёжнее полного git-клона (репозиторий большой).
  mkdir -p "$TOOLS/horizon/src"
  if curl -fsSL -m 900 "https://codeload.github.com/horizon-rust/horizon/tar.gz/$HZ_REV" \
       -o "$TOOLS/horizon/src.tar.gz" >>"$OUT/logs/horizon-tool.log" 2>&1 \
     && tar -xzf "$TOOLS/horizon/src.tar.gz" -C "$TOOLS/horizon/src" --strip-components=1 >>"$OUT/logs/horizon-tool.log" 2>&1; then
    cargo install --locked --path "$TOOLS/horizon/src/crates/cargo-horizon-mod" \
      --root "$TOOLS/horizon" >>"$OUT/logs/horizon-tool.log" 2>&1 \
      || cargo install --path "$TOOLS/horizon/src/crates/cargo-horizon-mod" \
        --root "$TOOLS/horizon" >>"$OUT/logs/horizon-tool.log" 2>&1 || true
  fi
  # Тарбол не подошёл — полный клон на том же коммите.
  if [ ! -x "$bin" ]; then
    cargo install --locked --git https://github.com/horizon-rust/horizon \
      --rev "$HZ_REV" --root "$TOOLS/horizon" cargo-horizon-mod \
      >>"$OUT/logs/horizon-tool.log" 2>&1 \
      || cargo install --git https://github.com/horizon-rust/horizon \
        --rev "$HZ_REV" --root "$TOOLS/horizon" cargo-horizon-mod \
        >>"$OUT/logs/horizon-tool.log" 2>&1 || {
        tail -25 "$OUT/logs/horizon-tool.log" >&2
        die "cargo-horizon-mod не собрался (лог: $OUT/logs/horizon-tool.log)"; }
  fi
  echo "$bin"
}

tool_version() { "$1" --version 2>/dev/null | head -1 || basename "$1"; }

# ---------------------------------------------------------------- 5. сборка
verify_package() { # <файл> <манифест внутри>
  local f=$1 m=$2 n listing
  # Список читается один раз: `unzip -l | grep -q` при pipefail иногда падает от SIGPIPE.
  listing=$(unzip -l "$f") || die "$(basename "$f"): не читается как zip"
  printf '%s\n' "$listing" | grep -q " $m\$" || die "$(basename "$f"): внутри нет $m"
  printf '%s\n' "$listing" | grep -q ' src/lib.rs$' || die "$(basename "$f"): внутри нет src/lib.rs"
  # Полнота пакета: без этих файлов мод не соберётся или не найдёт клипы и сайт.
  local missing=() required
  for required in Cargo.toml Cargo.lock src/lib.rs src/client.rs src/core/src/soundpad.rs \
                  src/core/src/mp3.rs src/core/src/browser.rs site/index.html; do
    printf '%s\n' "$listing" | grep -q "[[:space:]]$required\$" || missing+=("$required")
  done
  [ "${#missing[@]}" -eq 0 ] \
    || die "$(basename "$f"): пакет неполный, нет: ${missing[*]}"
  n=$(printf '%s\n' "$listing" | tail -1 | awk '{print $2}')
  printf '    %-24s %8s байт  %s файлов  sha256 %s\n' "$(basename "$f")" \
    "$(stat -c%s "$f")" "$n" "$(sha256sum "$f" | cut -c1-16)…" >&2
}

# Запускает сборку и возвращает имя готового пакета (в stdout), если он появился.
run_build() { # <инструмент> <папка> <журнал> <расширение>
  local tool=$1 dir=$2 logfile=$3 ext=$4 status=0 made
  ( cd "$dir" && "$tool" build ) >"$logfile" 2>&1 || status=$?
  made=$(find "$dir/target" -maxdepth 2 -name "*.$ext" 2>/dev/null | head -1)
  if [ -n "$made" ]; then echo "$made"; return 0; fi

  # Частая причина отказа — Cargo.lock из архива не сходится с только что скачанным SDK.
  # Повторяю сборку с пересчитанным lock-файлом (в копии, оригинал не трогается).
  if grep -q 'Cargo.lock' "$logfile" 2>/dev/null && [ -f "$dir/Cargo.lock" ] \
     && grep -qi 'lock file\|--locked\|would have changed\|needs to be updated' "$logfile" 2>/dev/null; then
    note "Cargo.lock не сошёлся с SDK — пересчитываю его и повторяю сборку"
    ( cd "$dir" && cargo update --workspace ) >>"$logfile" 2>&1 || true
    status=0
    ( cd "$dir" && "$tool" build ) >>"$logfile" 2>&1 || status=$?
    made=$(find "$dir/target" -maxdepth 2 -name "*.$ext" 2>/dev/null | head -1)
    if [ -n "$made" ]; then echo "$made"; return 0; fi
  fi

  tail -25 "$logfile" >&2 || true
  note "$(basename "$tool") build: код $status, пакета .$ext нет (журнал: $logfile)"
  return 1
}

build_smod() {
  local dir=$WORK/smod tool made
  unpack "$MOD/Earshot-Soundpad.smod" "$dir"
  log "4/5 .smod (Sunrise)"
  made=""
  if [ "$SMOD_TOOL" = prebuilt ]; then
    tool=$(sunrise_prebuilt) || {
      note "готового бинарника нет — собираю инструмент из исходников"; SMOD_TOOL=source; }
  fi
  if [ "$SMOD_TOOL" = prebuilt ]; then
    note "инструмент: $(tool_version "$tool")"
    made=$(run_build "$tool" "$dir" "$OUT/logs/smod.log" smod) || true
    if [ -z "$made" ]; then
      note "готовый инструмент не собрал мод — пробую инструмент из исходников (v0.9.2)"
      SMOD_TOOL=source
    fi
  fi
  if [ -z "$made" ]; then
    tool=$(sunrise_from_source)
    note "инструмент: $(tool_version "$tool")"
    made=$(run_build "$tool" "$dir" "$OUT/logs/smod-source.log" smod) \
      || die "cargo-sunrise-mod не собрал .smod — смотрите $OUT/logs/smod-source.log"
  fi
  cp -f "$made" "$OUT/Earshot-Soundpad.smod"
  verify_package "$OUT/Earshot-Soundpad.smod" sunrise-mod.toml
}

build_hmod() {
  local dir=$WORK/hmod tool made
  unpack "$MOD/Earshot-Soundpad.hmod" "$dir"
  log "5/5 .hmod (Horizon)"
  tool=$(horizon_tool)
  note "инструмент: $(tool_version "$tool")"
  made=$(run_build "$tool" "$dir" "$OUT/logs/hmod.log" hmod) \
    || die "cargo-horizon-mod не упаковал .hmod — смотрите $OUT/logs/hmod.log"
  cp -f "$made" "$OUT/Earshot-Soundpad.hmod"
  verify_package "$OUT/Earshot-Soundpad.hmod" horizon-mod.toml
  note ".hmod — пакет-исходник: код компилируется лаунчером при установке, здесь проверены"
  note "манифест, SDK $HZ_REV и таблица uses.json."
}

case "$WHAT" in
  smod) build_smod ;;
  hmod) build_hmod ;;
  both) build_smod; build_hmod ;;
esac

log "Готово"
find "$OUT" -maxdepth 1 \( -name '*.hmod' -o -name '*.smod' \) -printf '    %f: %s байт\n' >&2 2>/dev/null || true
cat <<'EOF'

Как поставить:
  .smod — Sunrise Launcher: Mods -> Import, выбрать Earshot-Soundpad.smod.
  .hmod — положить в папку модпака Horizon вместо обычного Earshot: id тот же ("earshot"),
          настройки и клавиши сохраняются.

Оба пакета — исходники: лаунчер компилирует их под вашу игру при установке (Rust он поставит
сам). Здесь .smod уже прошёл настоящую компиляцию против SDK, так что если сборка дошла до
конца — мод компилируется; .hmod компилируется лаунчером, потому что Horizon-моды так устроены.
EOF
