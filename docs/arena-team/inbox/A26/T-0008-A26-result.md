# T-0008-A26 — результат: 1.19.2 → 1.19.3, registry diffs (blocks / items / entity), data-only

Агент: A26. Задача: 1.19.2→1.19.3, registry diffs blocks/items/entity, data-only.
Статус: **выполнено как data/test-only fixture + сводка diff; без активации версий, без изменения ServerVersion/UI, без PR/APK.**

## START
- Прочитан публичный план T-0008 (`docs/arena-team/tasks/T-0008.md`, ветка arena-team): задача A26 = «1.19.2→1.19.3: registry diffs, blocks/items/entity, data-only».
- База чтения: `9ef119ab186bf094f4e661768e569f784aabb565` — коммит получен через `git fetch origin <sha>` (существует).
- Текущая ветка: `arena/de1be1a4-starling`, стартовый HEAD `65af189eb16a2de92fb3e416c3fd3a0adf6b2fa7`.

## COMMANDS (фактически выполненные)
- `git fetch origin 9ef119ab186bf094f4e661768e569f784aabb565` → OK.
- `git grep` по базе на `1.19.2|1.19.3|T5-R5|T-0008` → найдены только `tools/datafix_worlds.py` (список версий, протокол 760/761) и `tools/datafix_scene.py` (комментарий про 1.19.3); файлов манифеста `T5-R5-A11` и `T-0008*` в базе нет.
- `curl https://registry.npmjs.org/minecraft-data` → метаданные; `npm` в песочнице отсутствует, поэтому пакет скачан через curl (tarball `minecraft-data-3.120.0.tgz`) в `/tmp/a26` (вне репозитория).
- Python-скрипты сравнения в `/tmp/a26/` (вне репозитория): raw diff по именам, нормализованный diff (ID → имена для `drops`/`harvestTools`, без `id/internalId/minStateId/maxStateId/defaultState`).

## RESULT (реальные цифры)
Источник: `minecraft-data@3.120.0` (npm, MIT), каталог `data/pc/1.19.2` (protocol 760) и `data/pc/1.19.3` (protocol 761).

| Файл | 1.19.2 | 1.19.3 | Добавлено | Удалено | Нормализованные изменения |
|---|---|---|---|---|---|
| blocks.json | 933 | 972 | 39 | 0 | 8 записей |
| items.json | 1152 | 1186 | 34 | 0 | 1 запись (`spawner`: displayName) |
| entities.json | 118 | 119 | 1 (`camel`) | 0 | 1 запись (`spawner_minecart`: displayName) |

Ключевые факты:
- Почти все «изменившиеся ID» (blocks ~913, items ~1122, entities ~107) — это **сдвиг числовых ID** из-за вставки новых записей, а не изменение содержимого. После нормализации остаются только 10 записей с содержательными отличиями (см. fixture).
- Добавленные блоки (39): bamboo_* (блоки/двери/сундуки/плиты и т.д.), hanging_sign’ы всех типов, `chiseled_bookshelf`, `piglin_head`/`piglin_wall_head`, `stripped_bamboo_block`.
- Добавленные items (34): bamboo_*, hanging_sign’ы, `bamboo_raft`, `bamboo_chest_raft`, spawn-egg’ы `camel`, `ender_dragon`, `iron_golem`, `snow_golem`, `wither`, `chiseled_bookshelf`, `piglin_head`.
- Entity: добавлен `camel`.
- `note_block`: enum `instrument` расширен с 16 до 23 значений; добавлены `zombie, skeleton, creeper, dragon, wither_skeleton, piglin, custom_head`. Это единственное изменение состояний блоков.
- `spawner` / `spawner_minecart`: displayName изменён: «Spawner» → «Monster Spawner», «Minecart with Spawner» → «Minecart with Monster Spawner» (отражено как данные минимально, без проверки по официальному клиенту).
- Блоки `attached_pumpkin_stem`, `brown_mushroom_block`, `flowering_azalea_leaves`, `spruce_leaves`, `twisting_vines`, `weeping_vines_plant`: в `drops` различаются (например, `air → pumpkin_seeds`, `[] → spruce_sapling`). **Это, вероятно, представление таблиц дропа в minecraft-data, а не подтверждённое изменение игры; требует сверки с официальными loot tables.**

Фактически созданный артефакт (в репозитории):
- `docs/arena-team/fixtures/T-0008-A26/registry-1.19.2-to-1.19.3.json` — сводка: counts, raw added/removed, нормализованные изменения, provenance (SHA-256 tarball и исходных файлов), protocol 760/761, список добавленных instrument-значений.

## CHECK
- JSON fixture загружен и проверен Python (`json.load`), формат корректен, размер ~7 КБ.
- SHA-256 tarball: `d10b24e3b66e71470f52f4c427c9936a6007dc1467007ba1ace0142832e0c85c` (совпадает с вычисленным локально); integrity sha512 из реестра записан в fixture.
- Исходный код, конфиги, ServerVersion/UI не менялись. Ничего не запускалось из чужого кода (только чтение JSON).
- Проверка по официальному Mojang (piston-meta) **не выполнена**: хост не входит в разрешённый список песочницы. Это слабая точка provenance — данные через minecraft-data, а не из первоисточника.

## BLOCKERS / ОГРАНИЧЕНИЯ
1. Манифест **T5-R5-A11** (упомянут в плане как база) в публичном репозитории / базе `9ef119ab` не найден; использовано только то, что доступно по плану и по базе.
2. Файлы ветки `arena-team` не получены как git-объекты (через `git fetch` локально не видны); план прочитан по публичной странице GitHub.
3. Официальный Mojang-источник недоступен (sandbox allowlist); использован сторонний MIT-пакет `minecraft-data` — указан с SHA-256.
4. Работа вела себя на **текущей ветке** `arena/de1be1a4-starling` (как требует сессия), а не на новой ветке; PR не открывался, APK не собирался, main/arena-team/чужие ветки не трогались.
5. Патч `T-0008-A26.patch` создаётся вместе с этим коммитом (см. ниже).

## NEXT
- Ждём задания от диспетчера: при необходимости — сверка drops/loot tables и displayName с официальным клиентским `1.19.3` jar (при доступе к разрешённому источнику).
- Автономного включения версии 1.19.3 не выполнено и не планируется (по плану запрещено).
