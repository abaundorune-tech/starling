# T-0008-A35 — 1.12.2→1.13 flattening: architecture/data mapping proof, explicit unsupported content

- Агент: A35 (Arena). Задача T-0008. Дата: 2026-12-26.
- База чтения: публичная `9ef119ab186bf094f4e661768e569f784aabb565` (ветка `preview-quarry-java-versions`, «Preview 39: translate legacy visual registries for Java server compatibility») и манифест T-0005-R5-A11 (`docs/arena-team/inbox/A11/T-0005-R5-A11-result.md` на `arena/848a87c7-starling`).
- Артефакты этой задачи (только эти два файла, оба в этом inbox): этот отчёт и `T-0008-A35.patch` (только добавленные файлы, test-only data). PR, APK, изменения `ServerVersion`/UI, других веток — нет.

## Резюме

Граница 1.12.2→1.13 — «Flattening» (Update Aquatic): числовые id блоков/предметов заменяются строковыми идентификаторами + свойствами, глобальная палитра протокола перестаёт быть `id<<4|meta`. Я собрал и проверил публичные данные этой границы, зафиксировал их в test-only фикстуре (JSON + 21 unittest), описал, как всё это ложится на существующую архитектуру адаптеров `horizon-protocol` и существующую save-side обработку flattening в `horizon-world`, и явно перечислил, что НЕ поддерживается. Ничего не включено в рабочие версии: patch только добавляет файлы под `tools/flattening-1-13-fixture/`.

## Источники и provenance

Все данные — легитимные публичные источники, каждый зафиксирован в `flattening_1_13.json` → `provenance` (url, точные файлы/коммит, лицензия, дата обращения 2026-12-26):

| Источник | Что из него взято |
| --- | --- |
| PrismarineJS/minecraft-data, MIT, commit `0472b895985a7be903a86dfd8ce814c1edb8d8d2` (2026-12-17) | полные play-карты пакетов 340 и 393 (обе стороны), protocol/DataVersion numbers, блоки/предметы 1.12 и 1.13 (названия, variations, enum значений `axis`) |
| wiki.vg Protocol, архивный снапшот 2018-07-26 (`web.archive.org/web/20180726013012/http://wiki.vg/Protocol`) | перекрёстная проверка нумерации 340: Block Change 0x0B с формулой `type=id>>4, meta=id&15`; Tab-Complete 0x0E (старый строковый формат); Chat 0x0F; Multi Block Change 0x10; Transaction 0x11 |
| wiki.vg Protocol, архивный снапшот 2018-09-28 (`web.archive.org/web/20180928142238/https://wiki.vg/Protocol`) | перекрёстная проверка нумерации 393: Chat 0x0E, Multi Block Change 0x0F, Tab-Complete 0x10 (новый формат start/length/matches+tooltip), **Declare Commands 0x11**, NBT Query Response 0x1D, Chunk Data 0x22, Effect 0x23, Join Game 0x25, Map 0x26; Block Change 0x0B — «new block state ID … global palette» уже без формулы `id<<4\|meta`; Statistics и Block Action несут legacy числовые id |
| wiki.vg Chunk Format, снапшоты 2018-07-22 и 2019-01-14 | формат секций чанков обеих эпох: bits_per_block/palette/packed longs/light; биомы 256 байт (340-эпоха) vs 256 int (1.13.2-эпоха); глобальная палитра до 1.13 = `id<<4\|meta` с заметкой «This method will change in 1.13» |
| Minecraft Wiki: инфобоксы Java_Edition_1.13 и Java_Edition_1.12.2 | protocol 393/340, DataVersion 1519/1343, даты релизов, ссылки на официальные `piston-meta`/`piston-data` Mojang |
| Mojang `version_manifest_v2.json` (официальный) | факт существования и актуальности обеих версий (запрошен 2026-12-26) |
| Код репозитория (внутренний якорь) | `crates/horizon-world/src/datafix/mod.rs` (`pub const FLATTENING: i32 = 1519`), `datafix/fixes_flat.rs` (шапка «keys 1450 to 1624, DataVersion 1343 to 1631»), `datafix/chunk_flatten.rs` (`DYE_COLORS`), `datafix/tables.rs`, `crates/horizon-protocol/src/adapter.rs`, `docs/how-horizon-is-built.md`, `docs/version-ports.md`, `tools/generate_packet_id_adapter.py`, `tools/check_public_tree.py` |

Независимое подтверждение базы: временная копия 9ef119ab содержит ровно 12123 файлов — совпадает с «Чистая база: 12123 файла» из манифеста T5-R5-A11.

## 1. Architecture mapping proof — как flattening ложится на существующую архитектуру

### Точка подключения

`crates/horizon-protocol/src/adapter.rs`: enum `ServerVersion` сегодня — `Current` (26.3, протокол 777), `V26_2`, `V26_1`, …, `V1_20_2` (764) — **V1_20_2 младший**. Адаптер переводит «a release at a time» (комментарий модуля). Паттерн на версию — тройка:

1. `adapter/v1_20_2.rs` — таблицы номеров пакетов по состояниям, генерируются `tools/generate_packet_id_adapter.py` из datagen-отчётов обеих версий (`packets.json`, сопоставление по именам, пакеты без пары → `None`);
2. `adapter/v1_20_2_ids.rs` — таблицы remap реестров (block states, items, entity types, …), механизм `ids::Remap::Runs{(from,to,length)}` (`adapter/ids.rs`), с renumber-as-read для полиморфных полей;
3. `adapter/translate/v1_20_2.rs` — ручные перезаписи пакетов, чей layout изменился; пакет без упоминания проходит побайтово.

Плюс `adapter/legacy.rs` — имена реестров для до-component NBT-формата предметов (1.20.2/1.20.3). Граница 340/393 встроила бы в этот же каркас `V1_13`/`V1_12_2` + свои тройки — но в этой задаче **этого не делается** (см. «Явно не поддерживается», п. 1–2).

### Данные flattening: один источник истины уже есть

Канонические таблицы flattening (`BlockStateData`, `ItemStackTheFlatteningFix.MAP`, `ItemIdFix.ITEM_NAMES`, `EntityBlockStateFix.MAP`) уже живут в репозитории как данные save-side датафиксеров:

- `crates/horizon-world/src/datafix/fixes_flat.rs` (1239 строк) — порты фиксиров 1.12.2→1.13.2 (ключи 1450–1624, DataVersion 1343→1631);
- `crates/horizon-world/src/datafix/chunk_flatten.rs` (771 строка) — `ChunkPalettedStorageFix`: секции 1.12 (`Blocks`/`Data`/`Add`) → палитра + упакованные `BlockStates`;
- `crates/horizon-world/src/datafix/block_state_data.rs` — таблица `BlockStateData`;
- `crates/horizon-world/src/datafix/tables.rs` — **документирует контракт**: «They are vanilla's data, so they are not in this repository: `horizon-prepare` exports them from the player's own server jar (`VanillaDataFixTablesExporter`) into `datafix-tables.json`»;
- `docs/how-horizon-is-built.md`: «The tables that convert the block and item ids of pre-1.13 worlds are made the same way: `horizon-prepare` reads them from your jar»;
- `tools/check_public_tree.py` принудительно запрещает копии этих таблиц в Git (`RETIRED_TABLES` по старым путям `flat_tables.rs`/`block_state_data.txt` + `TABLE_FINGERPRINTS`: ≥50 записей вида `minecraft:имя.число` или табличных строк).

Следствие для protocol-side: будущий адаптер 340/393 **не создаёт вторую копию таблиц** — он потребляет тот же `datafix-tables.json` из подготовленных ресурсов (numeric `id+meta` → `name+props` для палитры и Block Change; `ItemIdFix` для предметов). Моя фикстура сознательно не содержит и 50 записей в «отпечатковых» форматах — проверено тестом `TestFingerprintSafety` и фактическим прогоном `tools/check_public_tree.py`.

### Ограничение генератора (конкретное, проверенное)

`tools/generate_packet_id_adapter.py` потребляет `datagen/reports/packets.json` обеих версий (docstring). Data generator появился «since 1.13» (Minecraft Wiki, Tutorial:Running the data generator), но в 1.13 его отчёты — block states/registries/command tree, наличие там списка пакетов с `protocol_id` не подтверждено; 1.12.2 старше data generator вообще. Поэтому для 340/393 стандартная цепочка генерации таблиц пакетов не работает без предварительной проверки/замены источника — зафиксировано как open question в фикстуре. Это архитектурная находка, а не блокер текущей задачи: моя фикстура — верифицированные данные, а не замена генератора.

### Параллель save-side

`chunk_flatten.rs` выполняет на сохранениях ту же смысловую работу, что потребовалась бы wire-кодеку 340: превращение до-flattening секций (числовые id) в палитру строковых состояний. Это подтверждает и `datafix/mod.rs::native_upgrade_block_state` (doc: «a state from before the flattening comes out with its 1.13 name and properties (the table of `BlockStateData`); … The numeric block ids of the oldest chunks are not read here») — числовые id живут только в legacy-ветке датафиксеров, не в обычном пути.

## 2. Data mapping proof — проверенные данные границы

Всё ниже — в `tools/flattening-1-13-fixture/flattening_1_13.json` с provenance; тесты в `tests/test_flattening_fixture.py` (21) перепроверяют файл против самого себя и двух якорей репозитория.

### Версия границы

| Версия | Протокол | DataVersion | Релиз |
| --- | --- | --- | --- |
| 1.12.2 | 340 | 1343 | 2017-09-18 |
| 1.13 | 393 | 1519 | 2018-07-18 |
| 1.13.1 | 401 | 1628 | (за границей задачи) |
| 1.13.2 | 404 | 1631 | (за границей задачи) |

Согласовано трижды: minecraft-data `protocolVersions.json`, инфобоксы Minecraft Wiki (393/1519, 340/1343), собственные константы репозитория (`FLATTENING = 1519`; шапка `fixes_flat.rs` 1343→1631). Тест `test_matches_the_repositorys_own_flattening_constant` сверяет фикстуру с кодом.

### Play-карты пакетов 340 → 393 (обе стороны, полные, в фикстуре)

- Состав: 340 — 80 clientbound / 33 serverbound; 393 — 86 clientbound / 43 serverbound; нумерация плотная 0..n-1 в каждой стороне (проверено тестом).
- Новые serverbound в 393 (10): `query_block_nbt` 0x01, `edit_book` 0x0B, `query_entity_nbt` 0x0C, `pick_item` 0x15, `name_item` 0x1C, `select_trade` 0x1F, `set_beacon_effect` 0x20, `update_command_block` 0x22, `update_command_block_minecart` 0x23, `update_structure_block` 0x25; `tab_complete` сдвинулся 0x01→0x05, далее сдвиг всей хвостовой части.
- Новые clientbound в 393 (6): `declare_commands` 0x11 (Brigadier, directed graph с root), `nbt_query_response` 0x1D, `face_player` 0x31, `stop_sound` 0x4C, `declare_recipes` 0x54, `tags` 0x55; `chat` 0x0F→0x0E, `multi_block_change` 0x10→0x0F, `tab_complete` 0x0E→0x10 (новый формат: start/length/matches + tooltip), Chunk Data 0x20→0x22.
- Ни одно имя пакета 340 не исчезло в 393 (проверено тестом: пустое множество разницы имён в обе стороны... в serverbound/clientbound: все 33 имени 340 присутствуют в 393).
- Двойной источник: 27 строк `wiki_cross_checks` сверены с архивными снапшотами wiki.vg (все совпали; в фикстуре каждая строка несёт URL снапшота). Отдельно подтверждено: play-карты 393/401/404 в minecraft-data идентичны (0 различий) — но 401/404 всё равно за границей задачи.

### Суть flattening на уровне данных (машинно-проверенные выдержки)

- Впредь числовая пара `(id, meta)` → строковое `name + props`. Примеры в фикстуре: шерсть — meta 0..15 → `minecraft:white_wool..black_wool` (порядок красителей совпал с константой `DYE_COLORS` самого репозитория в `chunk_flatten.rs` — тест); брёвна — 12 строк `meta → minecraft:{oak|spruce|birch|jungle}_log[axis=x|y|z]` (ось закодирована битами meta: +0=y, +4=x, +8=z; enum `axis=x,y,z` подтверждён в blocks.json 1.13); сплиты предметов — `log` (id 17) → 4 имени, `planks` (id 5) → 6, `wool` (id 35) → 16, с id предметов 1.13.
- Полная таблица без потерь (`BlockStateData`, item-flattening map) в Git **не кладётся** по дизайну репозитория (см. выше); в проде она читается из `datafix-tables.json`.

### Wire-форматы границы (для будущего кодека, каждая строка с URL снапшота)

- Секция чанка 340-эпохи: bits_per_block u8; палитра (indirect 4–8 бит / direct ≥9); data array — упакованные longs (4096 записей, LSB-first, записи могут пересекать long); block light 2048 байт; sky light (overworld). Биомы: 256 **байт** при ground-up.
- Секция 1.13-эпохи: та же форма, но палитра нумерует состояния нового глобального палитра (не `id<<4|meta`); биомы: 256 **int** (1.13.2-эпоха; точный тип на 393 — open question, честно помечено).
- Block Change 0x0B: 340 — VarInt `type=id>>4, meta=id&15`; 393 — «new block state ID … global palette» без старой формулы.
- Внутри 1.13 остаются пакеты с legacy числовыми id: **Statistics** (block/item/entity ids) и **Block Action 0x0A** (block ID, не state) — по снапшоту 2018-09-28. Это нетривиальный вывод mapping proof: даже адаптер 393 нуждается в до-flattening числовых таблицах для этих пакетов.

## 3. Explicit unsupported content — явно не поддерживается

1. **Никакой активации**: в `ServerVersion`/UI ничего не добавлено (в патче нет ни одной строки production-кода — только новые файлы `tools/flattening-1-13-fixture/`); roadmap `older-servers` остаётся «later»; частный Preview41 не трогался.
2. **Никакого живого пути**: цепочка адаптеров сегодня начинается с `V1_20_2` (764). Подключение 340/393 в реальную сессию потребовало бы сначала адаптеров для каждого промежуточного релиза 1.13→1.20.2 (1.13.1, 1.13.2, 1.14.x, 1.15.x, 1.16.x, 1.17.x, 1.18.x, 1.19.x, 1.20, 1.20.1). Это отдельные большие задачи; ни соединения, ни заявлений о работоспособности здесь нет и не подразумевается.
3. **Версии вне границы**: протоколы <340 (1.12.1 и старше, включая 1.8.9 — это область A36 по таблице T-0008), 1.13.1/1.13.2 (401/404 — соседние релизы, не эта граница), снапшоты (17w47a и др.).
4. **Полные vanilla-таблицы не в Git**: `BlockStateData`/item-flattening/`ItemIdFix` запрещены `tools/check_public_tree.py` и по дизайну читаются из jar игрока. Без подготовленных ресурсов декодирование числовых id (палитра 340, Block Change 340, Statistics/Block Action 393) невозможно — это явное ограничение, а не недоработка фикстуры.
5. **Пакеты/функции вне первого прохода** (когда он случится): Forge `RegistryData` handshake (модовые серверы), семантический мост Tab-Complete 340 (строки) ↔ Brigadier 393, entity metadata indexes 340/393 — **в этой задаче не проверялись и не утверждаются** (отдельная верифицируемая работа); login/encryption/auth — вне scope по правилам задачи (никакой античит/auth-работы).
6. **Save-side**: пути до-flattening чанков с числовыми id секций обрабатываются только существующей legacy-веткой датафиксеров; фикстура этого не меняет.
7. Bedrock/не-Java издания, внешние игровые серверы, квоты — вне scope по правилам T-0008.

## 4. Команды и фактические доказательства

Все команды выполнены в этой сессии; вывод не выдуман:

```text
# временные копии точной базы (вне ветки Arena):
git fetch origin preview-quarry-java-versions          # 9ef119ab186bf094f4e661768e569f784aabb565
git worktree add --detach /tmp/a35 9ef119ab...         # 12123 файлов (= манифест T5-R5-A11)
git worktree add --detach /tmp/a35-verify 9ef119ab...

# фикстура: генерация из локального клона minecraft-data (commit 0472b895…, MIT),
# все строки проверены ассертами генератора до записи файла

# тесты (дважды: в рабочей и в проверочной копии):
cd /tmp/a35/tools/flattening-1-13-fixture && python3 -m unittest discover -s tests
Ran 21 tests in 0.002s — OK
# то же в /tmp/a35-verify после применения патча: Ran 21 tests — OK

# публичность дерева:
python3 tools/check_public_tree.py
Public tree check passed.        # в обеих копиях (fixsture staged/untracked)

# применимость патча к чистой базе:
cd /tmp/a35-verify && git apply --check T-0008-A35.patch && git apply T-0008-A35.patch
apply --check: OK; applied
```

- Патч: `docs/arena-team/inbox/A35/T-0008-A35.patch`, только добавленные файлы:
  - `tools/flattening-1-13-fixture/README.md`
  - `tools/flattening-1-13-fixture/flattening_1_13.json` (~29.8 КБ: версии, полные play-карты 340/393, 27 wiki-перекрёстных проверок, примеры flattening, wire-заметки, 2 open question, 10 источников provenance)
  - `tools/flattening-1-13-fixture/tests/test_flattening_fixture.py` (21 тест)
  - sha256 патча: `e86f72750dfae3879cd1e6ab2761c22117f6ecdad7063fbdfae0e8de4ae60b7c`
- База патча: чистая `9ef119ab186bf094f4e661768e569f784aabb565` (apply проверен на второй чистой копии).
- Тесты не требуют сети, пакетов, компиляции или подготовленных ресурсов.

## 5. Ограничения и блокеры

- **Rust в этой песочнице отсутствует** (нет `cargo`/`rustc`), поэтому Rust-тесты не запускались и не заявляются; фикстура сознательно сделана Python/JSON — она реально выполнена здесь, по прецеденту A11 (T-0005: 29/29 Python stub-тестов на стенде).
- Отдельного снапшота wiki.vg Chunk Format ровно для 393 в Wayback не найдено (захваты 22.07.2018 = 340-эпоха и 14.01.2019 = 1.13.2-эпоха); тип биомов на 393 (байт vs int) помечен open question и не утверждается.
- Доступность `packets.json` в datagen 1.13 не проверялась (нет jar/Java в песочнице) — open question; для 340 datagen нет по определению (проверка: data generator «since 1.13», Minecraft Wiki).
- `raw.githubusercontent.com` в этой песочнице недоступен; файлы читались штатным GitHub API.

## 6. NEXT

1. Диспетчер/стенд: проверить apply патча на чистой 9ef119ab (ожидается OK, как у меня) и 21/21 тестов; опционально повторить `tools/check_public_tree.py`.
2. Если T-0008 продолжится: (а) верификация open questions против реального jar 1.13/1.12.2 на сборочном стенде (тип биомов 393; наличие packets.json в datagen 1.13); (б) registry-таблицы 340/393 из `VanillaDataFixTablesExporter` (единый источник с save-side); (в) entity metadata indexes 340/393 отдельной верифицируемой задачей.
3. Жду следующего назначения.

## Статус (формат PROTOCOL.md)

```text
agent: A35
task: T-0008-A35
state: done (в пределах объёма; активация версий не входила в объём)
summary: mapping proof 1.12.2→1.13 собран и проверен (двойные источники), test-only fixture (JSON+21 unittest, 21/21 OK), patch к чистой 9ef119ab (apply OK), явный список неподдерживаемого; ServerVersion/UI не менялись
tests: 21/21 unittest (две копии базы), tools/check_public_tree.py — passed, git apply --check — OK
blocker: нет (Rust-тесты невозможны в этой песочнице — честно не заявляются; два open question зафиксированы в фикстуре)
next: проверка open questions на стенде с jar; ожидание назначения
```
