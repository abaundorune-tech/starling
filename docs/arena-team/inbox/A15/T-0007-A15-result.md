# T-0007-A15 — результат (1.20.1 / протокол 763, чанки)

Статус: только анализ и изолированные тестовые данные. Исходники Starling не менялись. 763 не включён в `ServerVersion`, меню или активный путь. Preview41 не трогали.

## START
- Прочитан публичный план T-0007 (ветка `arena-team`). Задача A15: обычные валидные чанки 1.20.1, палитра и различия section/heightmap по точному формату, test-only фикстуры, сравнение штатного decode/repack.
- Локальная ветка `arena/f1fa0d5d-starling` на `65af189eb16a2de92fb3e416c3fd3a0adf6b2fa7`. Базы `9ef119ab186bf094f4e661768e569f784aabb565` локально нет, 9 патчей T-0005-R5-A11 не применены. Фикстуры от них не зависят, поэтому применять их не стал.

## COMMANDS
- Чтение спецификаций протокола 1.20 (763) и 1.20.2 (764) из PrismarineJS/minecraft-data через GitHub API: `protocol.json`, `blocks.json`, `biomes.json`.
- Проверка типов NBT по исходникам npm: `minecraft-protocol@1.68.0` (`src/datatypes/minecraft.js`, `test/packetTest.js`), `prismarine-nbt` (`nbt.json`), `prismarine-chunk` (`src/pc/common/constants.js`, `PaletteContainer.js`, `PaletteChunkSection.js`, `1.18/ChunkColumn.js`).
- Чтение кода Starling: `crates/horizon-protocol/src/adapter/translate.rs` (`clientbound`, `chunk`, `heightmaps_up`), `chunk.rs` (`Heightmaps`), `buf.rs` (`Reader::nbt`), `horizon-core/src/nbt.rs` (`read_network`), `client_session/world.rs`.
- Тестовая фикстура вне репозитория: `/tmp/a15/fixture763.py` и `/tmp/a15/walk.py` (Python, синтетический валидный по формату 1.20.1 чанк, 1 секция, 1 block entity).

## RESULT
Проверено по публичным источникам:
1. Глобальная палитра блоков: 763 имеет 24135 состояний (сумма диапазонов `blocks.json`), 764 имеет 24276, что совпадает с `OLD_STATES` в Starling. Глобальные биты = ceil(log2) = **15 в обоих случаях**. Pinned использует 16 бит, перепаковка нужна та же, что и для 764.
2. Биомы: 64 в 763 и 764. Глобальные биты = **6**.
3. Заголовок секции: `i16` block count, затем блоковый контейнер, затем биомный контейнер. **Fluid count в 763 нет** (в prismarine-chunk он включается только с 26.1).
4. Блоковая палитра: bits 0 = single value (VarInt значение, VarInt 0 long), 4–8 = indirect (VarInt размер палитры + записи), >8 = direct. Биомы: 1–3 indirect, иначе direct. Длина long-массива в pre-1.21.5 — VarInt.
5. **Различие heightmaps и NBT (главное):**
   - 763: поле `heightmaps` и `nbtData` block entity — тип `nbt` с **именем корня** (тип + u16 имя + payload).
   - 764+: `anonymousNbt` — тип + payload, без имени.
   - Starling `Reader::nbt()` использует `read_network` (анонимный вариант). Для 763 это неверно.
   - Starling `translate::chunk()` читает heightmaps как pinned **VarInt-форму** (`Heightmaps::read`: VarInt count, затем VarInt kind + long array). Это верно только для NBT-free форм (≥1.21.5). По чтению кода этот путь применяется ко всем версиям с `ids`, включая **764**.
6. Python-воспроизведение (тестовая фикстура, не Starling):
   - Спецификационный разбор 763: буфер секции 2059 байт, 1 block entity.
   - Логика Starling: 10 heightmaps, буфер 0 байт, 1782 байта «хвоста». Разбор расходится уже на heightmaps.
   - Тот же результат для 764 с анонимным NBT.

## CHECK
- Подтверждено: цифры палитры (15/6 бит), отсутствие fluid count в 763, `nbt` = named и `anonymousNbt` = anonymous (по исходникам `prismarine-nbt`/`minecraft-protocol`), расхождение Starling с этим форматом (по чтению кода + воспроизведение в Python).
- **Не подтверждено** (это важно):
  - Rust-сборка и тесты Starling не запускались. В песочнице нет `cargo`, а crates.io не входит в разрешённые хосты.
  - Расхождение для 764 — вывод из чтения кода и Python-воспроизведения, не из выполнения `horizon-protocol`. Если 764 реально проходит через `translate::chunk` на живом сервере, это потенциальный баг в активной версии. Требуется локальная проверка.
  - Пакет 1.20.1 не декодировался реальным сервером; фикстура синтетическая (нулевые long-массивы, один блок).
  - Не проверены repack/renumber для 763 (`ids.state_bits()` для 763 не добавлен; сейчас 763 не в enum).
- Ничего не включено в `ServerVersion`, меню или GitHub PR. Из неизвестных источников ничего не запускалось.

## NEXT
- Для 763 нужен отдельный путь, а не переиспользование `translate::chunk`: heightmaps и block entity NBT читать как **named** (тип + u16 имя + payload) и переводить в pinned VarInt-форму.
- Для 764 (уже в enum) стоит проверить тем же способом, что `translate::chunk` не ломается на анонимном NBT. Это отдельная задача, не делать её без подтверждения.
- Перед любыми правками исходников: применить базу `9ef119ab` + 9 патчей T-0005-R5-A11 во временной копии, запустить `cargo test` там (нужен доступ к crates.io или vendored deps).
- Жду следующего задания.
