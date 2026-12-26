# T-0008-A22 — результат: 1.19.4 chunk section / heightmap / light

```text
agent: A22
task: T-0008-A22
message_id: T-0008-A22-result
state: review
summary: Сравнены обычные Play-пакеты chunk/light 1.19.3 и 1.19.4 по публичным данным; добавлен синтетический test-only fixture 1.19.4 и проверка тремя декодерами. Различий в схеме map_chunk/update_light не найдено; внутреннее кодирование секций/heightmap/света не подтверждено по официальным данным.
tests: unittest 11/11 OK; генератор --check OK; check_public_tree OK; crosscheck (protodef + prismarine-chunk) exit 0 на 65af189 и 9ef119ab; патч применяется к обеим базам.
blocker: официальные данные Mojang (server jar / piston-meta) недоступны из песочницы; сверка с ванилой не выполнена.
next: ждать задание диспетчера; сверка с официальными данными, если появится разрешённый источник.
```

## START

Цель этапа: по обычным публичным данным протокола описать различия section / heightmap / light между соседними релизами 1.19.3 и 1.19.4 и дать проверяемый локальный fixture (только data/test). Активные версии, ServerVersion, UI, PR, APK, main, arena-team и чужие ветки не трогались. Preview41 не откатывался.

## Базы чтения

- План: `docs/arena-team/tasks/T-0008.md` (ветка `arena-team`), прочитан.
- Публичная база `9ef119ab186bf094f4e661768e569f784aabb565`: существует на `origin` как ветка `preview-quarry-java-versions`; клон, HEAD совпал. Патч применяется к ней (см. CHECK).
- Манифест T5-R5-A11: прочитан только для чтения, начало файла `docs/arena-team/inbox/A11/T-0005-R5-A11-result.md` из ветки `arena/848a87c7-starling`. Девять его артефактов **не применялись**: fixture от них не зависит (это данные протокола, не патчи чужих цепочек).
- Рабочая ветка `arena/1881269d-starling` стоит на `65af189`; патч применяется и к ней.

## COMMANDS

1. Чтение: `git fetch` веток `arena-team`, `arena/848a87c7-starling`, `preview-quarry-java-versions` (только чтение).
2. Источник данных: `npm pack minecraft-data@3.120.0` (MIT, PrismarineJS); `protocol.json`, `blocks.json`, `biomes.json` из `data/pc/1.19.3` и `data/pc/1.19.4`.
3. Декодеры в отдельной scratch-папке (не в репозитории): `minecraft-protocol@1.41.2`, `protodef@1.19.0`, `prismarine-registry@1.12.0`, `prismarine-chunk@1.41.0`, `minecraft-data@3.120.0`.
4. Временная рабочая копия (вне `/home/user/starling`): генератор, тест, кросс-проверка, патч.

## RESULT

### 1. Разница 1.19.3 → 1.19.4 (по `protocol.json` minecraft-data 3.120.0)

| Пакет | Схема 1.19.3 → 1.19.4 | Примечание |
| --- | --- | --- |
| `map_chunk` | без изменений | x, z, heightmaps (nbt), chunkData (buffer), blockEntities, trustEdges, skyLightMask, blockLightMask, emptySkyLightMask, emptyBlockLightMask, skyLight, blockLight. Схемы совпадают программно |
| `update_light` | без изменений | то же, без heightmaps и blockEntities |
| `unload_chunk` | без изменений | |
| `map` | без изменений | |
| `chunk_biomes` | добавлен в 1.19.4 | biomes: массив (packedChunkPos + buffer) |

ID пакетов из того же источника (**не проверены по официальному jar**, в fixture не используются как факт): `map_chunk` 0x20 → 0x24; `update_light` 0x23 → 0x27; `unload_chunk` 0x1b → 0x1e; `map` 0x25 → 0x29; `chunk_biomes` 0x0d (новый).

### 2. Секции, heightmap и свет внутри chunkData

`protocol.json` описывает только обёртку: chunkData — это `buffer`. Внутренняя структура секций, ключи heightmap и биты света в нём не заданы. Реализация `prismarine-chunk` 1.41.0 относит 1.19 к тому же классу, что 1.18 (`pc/1.18`), и не различает 1.19.3 и 1.19.4. Это не доказывает совпадения с ванилой. Вывод: **различий в кодировании секций, heightmap и света между 1.19.3 и 1.19.4 в доступных данных не найдено, но и подтверждения по официальным данным нет.**

### 3. Fixture (test-only, синтетический)

- `tests/fixtures/java-1.19.4/chunk-column/map_chunk_body.bin`: 42 076 байт, sha256 `8cdc5496e9f9ea059468a105f19ed6394d727e3d1b82e4c2fccdf048ccd128a4`.
- Синтетический: строится генератором по фиксированным правилам (не захват сервера, без файлов Mojang).
- Состав: 24 секции (min Y −64, высота 384); палитры блоков — air 0, stone 1, grass_block 9, dirt 10, bedrock 79 (state ID из `blocks.json` 1.19.4); биомы — plains 38, forest 20; heightmap MOTION_BLOCKING и WORLD_SURFACE (9 бит, 37 longs); маски и массивы света неба; блочный свет пуст.

### 4. Патч

- `docs/arena-team/inbox/A22/T-0008-A22.patch`: 55 010 байт, sha256 `409fa7f113952ad1d03ddb0ecb5110267c3c1f002243f228d3c963613ea1c6e7`, только новые файлы:
  - `tests/fixtures/java-1.19.4/chunk-column/` (`map_chunk_body.bin`, `expected.json`, `README.md`);
  - `tests/test_java_1_19_4_chunk_fixture.py`;
  - `tools/java_chunk_fixture/generate_1_19_4_chunk.py`, `tools/java_chunk_fixture/crosscheck_1_19_4.js`.

## CHECK

Фактически выполнено и подтверждено выводами команд:

- `git apply --check` и `git apply` патча: на `65af189` — OK; на `9ef119ab` (через `git archive`) — OK.
- `python3 -m unittest tests.test_java_1_19_4_chunk_fixture`: **11/11 OK**, на обеих базах. Тесты: побайтовое совпадение с генератором, декодер из stdlib читает палитры, счётчики, heightmap, маски и массивы света; обрезанное тело, неверная длина массива света и лишний байт отклоняются.
- `generate_1_19_4_chunk.py --check`: OK; повторная генерация даёт тот же SHA-256.
- `tools/check_public_tree.py`: passed.
- `crosscheck_1_19_4.js` (Node 22.22.3; scratch-установка с нуля по инструкции из README): **exit 0** на обеих базах.
  - protodef компилирует `packet_map_chunk` из protocol.json 1.19.4 и 1.19.3; схемы идентичны; тело разбирается полностью обеими версиями.
  - prismarine-chunk (загрузчик 1.19): блоки 98 304 / 98 304 совпали с оракулом; биомы 98 304 / 98 304; heightmap MOTION_BLOCKING 256 / 256.
  - Свет неба «как есть»: 386 расхождений (1.19.4) и 386 (1.19.3). После перестановки байт внутри каждой 8-байтовой группы: 0 расхождений. Причина на стороне декодера: prismarine 1.18+ читает массив света как big-endian long (`BitArrayNoSpan.readBuffer`), что меняет порядок nibble внутри группы. Фикстура сохраняет порядок, принятый у того же декодера для пути 1.8 (`readUInt4LE`, младший nibble первым). Скрипт выводит оба значения.
  - 1.19.3 и 1.19.4 декодируют одинаковые значения.

**Не выполнено и не проверено:**

- Сверка с официальным серверным jar или клиентом: недоступна. Сходство с ванилой **не доказано**.
- ID пакетов — только из данных minecraft-data; в коде использованы лишь как подписи.
- Порядок nibble света относительно официального клиента — не сверен.
- Block entities, блочный свет и прямые (global) палитры — не покрыты fixture.
- Девять артефактов манифеста A11 не применялись; Rust, client, launcher, APK не собирались.

## BLOCKERS

1. Из песочницы разрешены только github, npm и pypi. Официальные данные Mojang (server jar, piston-meta) недоступны, поэтому ground truth для света и heightmap нет.
2. `minecraft-protocol` 1.41.2 и 1.47.0 не компилируют протокол 1.19.x (тип `registryEntryHolder`). Обход: компиляция только `packet_map_chunk` через protodef. Это ограничивает охват, но не меняет данные.
3. Расхождение света у prismarine-chunk (см. CHECK). Это находка о декодере, а не доказательство ошибки фикстуры: фикстура согласована с байтовым форматом массива, но без захвата ванили это не подтверждено.

## NEXT

- Ожидаю задание диспетчера. Не открываю PR, не меняю активные версии, UI, ServerVersion, main, arena-team и чужие ветки.
- Предлагаемые следующие шаги, только по отдельному заданию: (а) сверка layout и порядка nibble с официальными данными, когда появится разрешённый источник; (б) решение по порядку слов света у декодера, если его будут использовать; (в) согласовать пересечения с A23–A25 до слияния.
