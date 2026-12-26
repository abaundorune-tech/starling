# T-0008-A21 — результат: 1.19.4 → 1.20.1, registry items/entities/block entities, test-only data и проверки инверсий

Агент: A21. Задача: «1.19.4→1.20.1: registry items/entities/block entities, test-only data» (план `docs/arena-team/tasks/T-0008.md`, ветка arena-team).
Статус: **выполнено как data/test-only fixture + проверки инверсий; без активации версий, без изменения ServerVersion/UI, без PR/APK, без изменения исходников публичной базы.**

## START
- Прочитан план T-0008 (raw.githubusercontent.com, ветка arena-team) и BOARD/PROTOCOL/T-0005..T-0007 ветки arena-team (fetch → `5835618046fb13a1978ebe80cff74b95ad414b2f`).
- Моя область не пересекается с A19 (packet IDs), A20 (block states/biomes), A26 (1.19.2→1.19.3): только реестры `minecraft:item`, `minecraft:entity_type`, `minecraft:block_entity_type` между 1.19.4 (762) и 1.20.1 (763).
- База чтения `9ef119ab186bf094f4e661768e569f784aabb565` получена (`git fetch origin <sha>`, существует: «Preview 39: translate legacy visual registries…»). Манифест T5-R5-A11 прочитан (`docs/arena-team/inbox/A11/T-0005-R5-A11-result.md`, ветка `arena/848a87c7-starling`): 9 патчей совместимости, итоговое дерево `ee442952…`, T6/T7 не завершены.
- Рабочая ветка сессии: `arena/cc6504ba-starling` (платформа привязывает сессию к этой ветке; PR не открывался, main/arena-team/чужие ветки не затронуты).

## COMMANDS (фактически выполненные)
- Изучение базы: `git worktree add /tmp/a21base 9ef119ab…`; `crates/horizon-protocol/src/adapter/{ids.rs,v1_20_2_ids.rs,pinned_ids.rs}`, `tools/generate_registry_id_adapter.py` — формат таблиц `(from, to, length)`, NONE=65535, семантика `lookup()`, отчёты официального data-генератора как первоисточник.
- Данные: `git clone --filter=blob:none --branch registries https://github.com/misode/mcmeta` (github.com, в рамках allowlist); коммиты релизов найдены через api.github.com по `path=version.json`; извлечены `item|entity_type|block_entity_type/data.json` на коммитах 1.19.4 / 1.20 / 1.20.1 / 1.20.2 и `version.json` каждого.
- `curl https://registry.npmjs.org/minecraft-data` → tarball `minecraft-data-3.120.0.tgz` (registry.npmjs.org, allowlist) в /tmp (вне репозитория).
- Вся сверка и генерация — Python-скрипты в /tmp (вне репозитория); алгоритм таблиц 1:1 повторяет `tools/generate_registry_id_adapter.py` (`table()`/`reverse_table()`/`runs()`), семантика `lookup()` — из `adapter/ids.rs`.
- Патч собран во временной копии точной базы 9ef119ab (git worktree), проверен `git apply --check` + `git apply` на второй чистой копии.

## RESULT (реальные цифры и источники)

Протокол/данные: 1.19.4 = **762 / 3337**, 1.20 = **763 / 3463**, 1.20.1 = **763 / 3465** (mcmeta `version.json` = зеркало официального manifest; сверено с инфобоксами minecraft.wiki; официальные URL зафиксированы в provenance fixture: `piston-meta…/84b7afa1…/1.19.4.json`, `piston-meta…/715ccf33…/1.20.1.json` — хосты piston в песочнице недоступны, указаны для проверки на стенде).

| Реестр | 1.19.4 | 1.20.1 | Δ |
|---|---|---|---|
| `minecraft:item` | 1228 | 1255 | **+31 / −4**: 27 новых + 4 переименования `pottery_shard_* → *_pottery_sherd`; сдвиги id только вставками |
| `minecraft:entity_type` | 124 | 124 | **Δ = 0** — реестр идентичен (имена, порядок, id): `Remap::Same`, трансляция не нужна |
| `minecraft:block_entity_type` | 40 | 41 | **+2 / −1**: `suspicious_sand → brushable_block` (переименование), `+ calibrated_sculk_sensor` |

Ключевые факты:
- `minecraft:entity_type` идентичен на всём диапазоне 1.19.4→1.20.2 (sets 1.19.4 == 1.20.2; порядок mcdata 1.19.4 == 1.20 == 1.20.2 == официальный порядок `v1_20_2_ids.rs::ENTITY_TYPE_NAMES`, 124 записи). Примеры id: `camel=10`, `sniffer=90`, `player=122`, `fishing_bobber=123`.
- 1.20 и 1.20.1 имеют одинаковые реестры (sets ==, counts ==) — данные fixture покрывают оба; 1.20.1 — hotfix без изменений реестров.
- 1.19.4 официально содержал контент 1.20 «under an Experimental toggle» (minecraft.wiki) — поэтому `sniffer`, `cherry_log`, `netherite_upgrade_smithing_template`, `decorated_pot` и 12 из 17 armor-trim шаблонов уже есть в реестрах 1.19.4 (это объясняет маленькую дельту; в стабильном наборе без experimental-datapack их нет).
- Числовые id: `minecraft-data@3.120.0` (MIT, tarball sha256 `d10b24e3b66e71470f52f4c427c9936a6007dc1467007ba1ace0142832e0c85c` — совпадает с указанным A26). **6 якорей сверены с таблицами базы, построенными из официальных отчётов Mojang** (`v1_20_2_ids.rs` + `pinned_ids.rs`): `stone=1`, `diamond=764` (через ITEM_UP + pinned 1012), `crafting_table=278`, `furnace=280`, `saddle=727`, `blast_furnace=1156` — все совпали; порядок entity совпал полностью (124/124). `misode/mcmeta` использован только для множеств имён/counts (его списки отсортированы по алфавиту и НЕ являются wire-id порядком — проверено расхождением с официальным порядком: mcmeta ставит `fireball` на 37, официальный отчёт — на 57).
- Имена множеств mcmeta == mcdata для обоих версий по всем трём реестрам (1228/1255/124/41); ids непрерывны 0..n−1.

Таблицы инверсий (items): `ITEM_UP` = 11 runs, `ITEM_DOWN` = 11 runs (формат `tools/generate_registry_id_adapter.py`).

Артефакты (патч `T-0008-A21.patch`, только НОВЫЕ файлы, 96 071 байт, sha256 `14c356bba272d23dfa301aad32eac0eb95e7139e6d3eef7b783f85433d1dcaff`, база 9ef119ab, 3581 вставка):
1. `docs/arena-team/fixtures/T-0008-A21/registry-1.19.4-to-1.20.1.json` (69 749 байт, sha256 `462605249e64cb4c439eeb06c7b1981c4a49542950745c2afd39ddf2a7b87d97`) — полные списки имён по id для обоих версий, added/removed/renames, runs UP/DOWN, BE-таблицы, якоря, полный provenance (commit SHA mcmeta, sha256 tarball, пути файлов Starling, wiki-инфобоксы, официальный план регенерации).
2. `crates/horizon-protocol/tests/t0008_a21_registry_1194_1201.rs` — 7 Rust-тестов (serde_json уже в зависимостях; include_str! через CARGO_MANIFEST_DIR, путь компилируется независимо от cwd — учтён урок R1-A11 про cwd/относительные пути): runs в границах/отсортированы/непересекаются; UP покрывает все 1228 старых id и инъективен; `down(up(x)) == x` для всех старых id; DOWN-непокрытые id == ровно 27 новых; дельта согласована со списками имён (включая 4 переименования); entity-реестр идентичен; BE-таблицы и якоря (`furnace=0`, `calibrated_sculk_sensor=35`, `brushable_block=39`, `decorated_pot=40`); якоря items (`stone=1`, `diamond 760→764`, `brush 1211→1217`, `netherite_upgrade… 1212→1218`).
3. `tools/registry_check/check_t0008_a21.py` — автономная проверка fixture (только stdlib; те же проверки, запускается без Rust-тулчейна; `parents[2]`-дефолт пути и явный аргумент — оба проверены).

## CHECK
- `git apply --check` на чистой копии 9ef119ab: **OK**; `git apply`: **OK** (3 файла, untracked-статус в копии; база не менялась).
- sha256 fixture в патче == sha256 исходного файла: **совпадают**.
- Python-чекер на применённом дереве: `python3 tools/registry_check/check_t0008_a21.py [fixture]` → **exit 0** (и по явному пути, и по умолчанию): «item: 1228 → 1255, 31 added, 4 removed (renames), 11 UP / 11 DOWN runs, UP/DOWN perfect inverses; entity_type: 124 → 124 identical; block_entity_type: 40 → 41».
- Инверсии (реально прогнаны в Python): UP инъективен и покрывает все 1228 старых id; `down(up(old)) == old` для каждого; 27 новых id — ровно непокрытые DOWN; относительный порядок общих записей сохранён (insertion-only); runs отсортированы, в границах u16.
- Сверка источников: mcmeta sets == mcdata sets по всем реестрам/версиям; ids непрерывны; 6 числовых якорей против официальных таблиц базы; порядок entity против официальной таблицы — полное совпадение.
- Rust-тест: **не компилировался и не запускался локально** — в песочнице нет cargo/rustc (см. BLOCKERS). Выполнены только статические проверки (баланс скобок/строк, отсутствие не-ASCII, ревью кода, все 7 тестов присутствуют) и логическая верификация того же алгоритма в Python.

## BLOCKERS / ОГРАНИЧЕНИЯ
1. **Нет Rust-тулчейна в песочнице** — `cargo test -p horizon-protocol --test t0008_a21_registry_1194_1201` должен прогнать компиляционный стенд диспетчера; риск ошибок компиляции минимизирован (только serde_json + std, код повторяет семантику `ids.rs`), но честно не проверен.
2. **Хосты piston-meta/piston-data недоступны** (allowlist песочницы) — официальные отчёты data-генератора 1.19.4/1.20.1 не регенерированы; числовые id взяты из minecraft-data с 6 якорями против официальных таблиц 1.20.2 в базе. Документированный план для стенда: `tools/version_port.py prepare 1.19.4 --download` (и 1.20.1) → `registries.json` → `tools/generate_registry_id_adapter.py` даст авторитетные `v1_19_4_ids.rs`/`v1_20_1_ids.rs` и закроет последний пробел.
3. **BE 1.19.4 числовой порядок — гипотеза** (fixture помечен `old_numeric_verified: false`): точное множество имён (40) верифицировано, позиция `suspicious_sand` выведена из слота переименования `brushable_block` (39) в официальном порядке 1.20.2; числовой порядок 1.20.1 получен из официальной таблицы 1.20.2 через проверенное равенство множеств 1.20.1 == 1.20.2 == 1.20 (регистрация не менялась) — это вывод, а не прямой отчёт.
4. Ветка публикации — текущая ветка сессии `arena/cc6504ba-starling` (сессия привязана к ней платформой); PR/APK нет; main/arena-team/Preview41 не затронуты; исходники менялись только во временных копиях /tmp.
5. Ничего из этого не включено в адаптеры/ServerVersion/UI — это test-only данные к моменту штатной верификации (T6/T7 незавершены, 763 не активирован).

## NEXT
- Жду задания диспетчера. При назначении ревизии (например, T-0008-R1-A21): прогон Rust-тестов на стенде, регенерация официальных отчётов 1.19.4/1.20.1 на стенде и сверка с fixture (ожидаемое расхождение: только BE-гипотеза 1.19.4), при совпадении — данные готовы как основа для будущих `v1_19_4_ids.rs`/`v1_20_1_ids.rs` (генератором, «do not edit by hand») в рамках отдельной задачи по 1.19.x.
- Мои результаты не дублируют A19/A20/A26; расширение на другие реестры (sound_event, particle_type и т.д.) — только по отдельному заданию.
