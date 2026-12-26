# T-0008-A29 — 1.18.2: высота мира, биомы, валидные chunk/light fixtures

Статус: **частичный результат**. Данные и тесты готовы и проверены. Реальный захваченный пакет 1.18.2 не получен, поэтому chunk синтетический. Версия не активирована.

## START

- Задача: A29, 1.18.2, world height, biome, valid chunk/light fixtures (план `docs/arena-team/tasks/T-0008.md`, ветка `arena-team`, коммит 5835618).
- База чтения: публичная `9ef119ab186bf094f4e661768e569f784aabb565` (ветка `preview-quarry-java-versions`). Манифест T5-R5-A11 прочитан (`arena/848a87c7-starling`, `docs/arena-team/inbox/A11/T-0005-R5-A11-result.md`).
- T6 и T7 не использовались (по плану они не закончены).
- Ветка: работа ведётся на текущей сессионной ветке `arena/f3beb540-starling`, а не на новой. Системное правило сессии: только текущая ветка. Если нужна другая ветка, решает владелец.
- Ни `main`, ни `arena-team`, ни чужие ветки не менялись. PR и APK не создавались. Private Preview41 не трогался.

## COMMANDS (что реально выполнено)

1. `git fetch origin 9ef119ab…` (только чтение). Коммит доступен.
2. `git fetch origin arena-team` и `git fetch origin arena/848a87c7-starling` в локальные ref-ы `origin/arena-team-ro` и `origin/a11-ro` (только чтение).
3. `npm pack`-подобная загрузка `registry.npmjs.org/minecraft-data/-/minecraft-data-3.120.0.tgz`. Распаковано во временную папку `/tmp/a29-src/`, в репозиторий не копировалось.
4. `registry.npmjs.org/prismarine-chunk/-/prismarine-chunk-1.41.0.tgz`, `npm install --omit=dev --ignore-scripts` во временной папке.
5. Извлечение dimension_type и biomes из `data/pc/1.18.2/loginPacket.json`, сверка биомов с `data/pc/1.18/biomes.json`.
6. Генерация синтетического chunk-пакета (генератор во временной папке, в ветку не коммитился).
7. Независимая проверка декодером PrismarineJS (`verify_prismarine_chunk.js`).
8. Сборка временной копии базы через `git archive 9ef119ab…` (12123 файла, совпадает с числом файлов в манифесте), наложение файлов, `git diff --cached --binary` → патч.
9. Применение патча к свежему архиву 9ef119ab (`git apply --check`, затем `git apply`) и запуск тестов.
10. Контрольные мутации (порча байта chunk, переименование биома, порча байта света).

## RESULT

| Артефакт | Что внутри | sha256 |
| --- | --- | --- |
| `tools/fixtures/world_1_18_2/dimension_types.json` | 4 типа измерения 1.18.2 (overworld, overworld_caves, nether, end) с сырыми полями кодека | `1c8d53dcf9b08bc340d629744478f4e9e5d5136d18c1f76d8fc80e2a1844ac70` |
| `tools/fixtures/world_1_18_2/biomes.json` | 61 биом, id 0..60 | `755b10dcc96da6e212ca682da6166ad722f3a3822694cc7d94e7b69600a51c8d` |
| `tools/fixtures/world_1_18_2/overworld_chunk_packet.bin` | тело `packet_map_chunk` 1.18.2 (без packet id), 52144 байт, 24 секции, 26 световых | `4561d9b68679e6b0d9a994fe2bdaadcd82a3a6609e12170b9d5fa0663b19ced7` |
| `tools/fixtures/world_1_18_2/overworld_chunk_expected.json`, `README.md`, `verify_prismarine_chunk.js` | ожидаемые маски и счётчики, provenance, описание, опциональная проверка | — |
| `tests/test_world_1_18_2_fixtures.py` | 13 тестов, stdlib | — |
| `T-0008-A29.patch` (в этой папке) | патч относительно `9ef119ab` (7 новых файлов, без изменений существующих) | `ba84a7ea665dacad54a416034292e34de28360a7b1151d663a4c96c8cb3fa512` |

Данные и их происхождение:
- Высоты (проверено по источнику): overworld `min_y -64, height 384, logical 384`; overworld_caves то же; nether `0 / 256 / logical 128`; end `0 / 256 / logical 256`. Совпадает с `docs/world-height.md` (vanilla Overworld -64..320, 24 секции) и с правилами того же документа (кратность 16, height ≥ 16, min_y + height ≤ 2032).
- Биомы: 61 запись, id 0..60. Имена в login-кодеке 1.18.2 и в `pc/1.18/biomes.json` совпадают полностью. Примеры: plains=1, desert=5, the_end=56.
- Протокол: структура `packet_map_chunk` (x, z, heightmaps NBT, chunkData, blockEntities, trustEdges, маски и массивы света) взята из `data/pc/1.18.2/protocol.json`. Packet id не использовался.
- Источники, все MIT (PrismarineJS): `minecraft-data` 3.120.0, sha256 tgz `d10b24e3b66e71470f52f4c427c9936a6007dc1467007ba1ace0142832e0c85c`; `prismarine-chunk` 1.41.0, sha256 tgz `48f11f2361009e7c16870485f14539ae32fa35c343ddf13b68ad6533a285213b`.

Дизайн chunk (синтетический, описан в README): секция 0 с bedrock и шашечным слоем, секция 3 с dirt сверху и air, desert в cell row 0 секции 3, sky light 0 под землёй, 15 в открытом небе, x-зависимый sky light в y -8..-1 (проверка порядка нибблов), блочный свет пустой.

## CHECK (реальные проверки и их результаты)

- `python3 -m unittest discover -s tests -p 'test_world_1_18_2_fixtures.py'` → **Ran 13 tests, OK** (во временной копии базы и после `git apply` на чистом архиве 9ef119ab).
- Порча одного байта блока в chunk → **2 теста FAIL** (`test_packet_body_hash_and_size`, `test_section_structure`). После восстановления снова OK.
- Переименование биома `desert` → **ERROR в `test_biomes`**. После восстановления OK.
- Порча байта света (первый байт L25) → значение выборки меняется с 15 на 0 (`test_checker_detects_a_flipped_light_byte`).
- Независимый декодер PrismarineJS (`prismarine-chunk` 1.41.0, `pc/1.18`): **96 из 96** проверок блоков, биомов и света пройдены, загружено 24 секции, разобрано 22 массива sky light.
- `git apply --check` на чистом архиве 9ef119ab → OK. Пути патча не пересекаются с 20 путями, перечисленными в манифесте R5 (дерево 1), и с его патчами; сам манифест не применялся.
- Репозиторий: `git diff` в рабочем дереве пуст до создания этих двух файлов. Исходники Rust не менялись. Сборка Rust не запускалась, т. к. патч не трогает Rust.

## Найденное расхождение (важно)

prismarine-chunk 1.41.0 читает нибблы света в другом порядке внутри 4-байтовых групп. Проверка: нибл с индексом 0 читается как x=14, индекс 1 как x=15, индекс 2047 как (x=1, y=7, z=15). Такой порядок не совпадает с DataLayer ванили, который задокументирован в `crates/horizon-client-render/src/light.rs` (`nibble(layer, i)`: байт `i>>1`, младший нибл первым). Поэтому:
- fixture следует правилу DataLayer, и его проверяет собственный Python-тест;
- точки, чувствительные к порядку нибблов, в PrismarineJS-проверке выведены отдельно и не засчитываются;
- однородные массивы (0x00/0xFF) и половинки не выявляют эту разницу, поэтому прежняя версия проверки света была слабой. Исправлено x-зависимым слоем.

## Блокеры и ограничения (честно)

1. Реальный захваченный пакет 1.18.2 не получен: в разрешённых хостах (github, npm, pypi) его нет. Chunk синтетический.
2. Семантика значений heightmap не проверена независимым источником (нужен vanilla-оракул, Java-сервер недоступен). Проверяется только формат.
3. Нижний мир и Энд: проверены только значения dimension_type, chunk не строился.
4. Глобальные палитры (блоки > 8 бит, биомы > 3 бит) не покрыты. Используются только палитры.
5. Ветка: вы просили «собственную новую Arena-ветку», но системное правило сессии допускает только текущую `arena/f3beb540-starling`. Работа сделана там.
6. Данные не загружаются в игру или сервер. Это data/test-only, версия не активирована.

## NEXT

- Нужна проверка владельцем или диспетчером: применить `T-0008-A29.patch` на `9ef119ab` (или на ветку, где собирается очередь R5) и запустить `python -m unittest discover -s tests -p 'test_world_1_18_2_fixtures.py'`.
- Для полного закрытия A29: захваченный пакет 1.18.2 из официального сервера в локальном стенде (нет доступа из этой среды) и vanilla-оракул для heightmap; отдельно нижний мир/Энд.
- Не запускать PR, APK и активацию версии по этому отчёту.
