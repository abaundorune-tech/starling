agent: A20
task: T-0008-A20
message_id: T-0008-A20-result
state: review
summary: Тестовые (test-only) данные маппинга block states и биомов 1.19.4 -> 1.20.1 с точным provenance: генератор, фикстуры и unittest в патче T-0008-A20.patch. Версий не добавлял, UI не трогал, активные версии не подключал, Preview41 не откатывал.
tests: 9/9 целевых тестов tests/test_version_block_biome_mapping.py; генератор воспроизводим (--check: "the fixtures match the sources"); полный python -m unittest discover -s tests: 1855 тестов, 3 ошибки — все доэти и не связаны с патчем (tarfile filter= нужен python 3.12, нет rustfmt в песочнице)
blocker: нет
next: диспетчеру — применить T-0008-A20.patch к рабочей копии (Preview41 не трогать); при наличии доступа к piston-meta пересобрать фикстуры из официальных отчётов data generator Mojang и сверить с моделью; подтвердить id биомов обычным захватом 1.19.4 и 1.20.1 сервера

---

# T-0008-A20 — 1.19.4 -> 1.20.1: mapping block states и биомов, test-only data

## START

Цель этапа: подготовить проверяемый, обычный (не эксплуатационный) маппинг block states и
биомов между 1.19.4 и 1.20.1 как данные для тестов, с точным provenance, не активируя
версию и не меняя UI.

Ограничения, которые я держал: только публичные лицензированные данные; никаких packet ID
без проверки; никаких внешних игровых серверов, авторизации, античита, квот и секретов;
исходники — только в отдельной временной копии; в ветку — только этот отчёт и патч.

## COMMANDS

Рабочая копия (источники, не моя ветка): `/tmp/starling-a20` — полная копия checkout.

```
cp -a /home/user/starling /tmp/starling-a20

# публичные источники (api.github.com, registry.npmjs.org — разрешённые хосты)
curl -s "https://api.github.com/repos/misode/mcmeta/contents/blocks/data.json?ref=1.19.4-summary"
curl -s "https://api.github.com/repos/misode/mcmeta/contents/blocks/data.json?ref=1.20.1-summary"
curl -s "https://api.github.com/repos/misode/mcmeta/contents/block/data.json?ref=1.19.4-registries"
curl -s "https://api.github.com/repos/misode/mcmeta/contents/worldgen/biome/data.json?ref=1.20.1-registries"
curl -s "https://registry.npmjs.org/minecraft-data/-/minecraft-data-3.120.0.tgz"

# сборка фикстур и проверка
cd /tmp/starling-a20
python3 tools/arena_t0008_a20/build_1194_to_1201_mapping.py
python3 tools/arena_t0008_a20/build_1194_to_1201_mapping.py --check
python3 -m unittest tests.test_version_block_biome_mapping -v
python3 -m unittest discover -s tests -v

# патч (из временной копии, в мою ветку — только отчёт и патч)
cd /tmp/starling-a20 && git add -A && git diff --cached > T-0008-A20.patch
```

## RESULT

### Что сделано

1. **Источники данных (публичные, лицензированные, закреплены по sha256).**

   | Источник | Файл | Что даёт | sha256 (начало) | Коммит/версия |
   | --- | --- | --- | --- | --- |
   | misode/mcmeta (MIT) | `1.19.4-summary` `blocks/data.json` | схемы свойств и default-состояния блоков 1.19.4 | `7c99f975d0222fdc` | `6713c9e96646380b9af6580bb81af2ca1319d5a9` |
   | misode/mcmeta (MIT) | `1.20.1-summary` `blocks/data.json` | то же для 1.20.1 | `06e99cc190051e09` | `15f05b54846b0cc5adebe63b245c7045ba105709` |
   | misode/mcmeta (MIT) | `1.19.4-registries` `block/data.json` | реестр `minecraft:block` 1.19.4 (998) | `8fe7af7d692e86b2` | `3cda09890f7bf25fed9968b20539f152ff688932` |
   | misode/mcmeta (MIT) | `1.20.1-registries` `block/data.json` | реестр `minecraft:block` 1.20.1 (1003) | `d50107c462b64aeb` | `ad677da645054d09b09c031ae73be033474824ba` |
   | misode/mcmeta (MIT) | `1.19.4-registries` `worldgen/biome/data.json` | порядок реестра биомов 1.19.4 | `d33597351c792242` | `3cda09890f7bf25fed9968b20539f152ff688932` |
   | misode/mcmeta (MIT) | `1.20.1-registries` `worldgen/biome/data.json` | порядок реестра биомов 1.20.1 | `ce95b0991c5d952a` | `ad677da645054d09b09c031ae73be033474824ba` |
   | misode/mcmeta (MIT) | `1.19.4-registries` / `1.20.1-registries` `version.json` | data version 3337 / 3465, protocol 762 / 763 | `39d15003d0a067f0` / `bbba0d7c67c80cc` | как выше |
   | PrismarineJS/minecraft-data (MIT, npm) | `data/pc/1.19.4/blocks.json` | id реестра блока, диапазон state id, id default-состояния 1.19.4 | `e761ca070ad67cb6` | minecraft-data@3.120.0 |
   | PrismarineJS/minecraft-data (MIT, npm) | `data/pc/1.20/blocks.json` | то же для 1.20.1 (`dataPaths.json` отображает версию 1.20.1 в `pc/1.20`) | `e86adbae3d399046` | minecraft-data@3.120.0 |
   | PrismarineJS/minecraft-data (MIT, npm) | `data/pc/1.19.4/biomes.json`, `data/pc/1.20/biomes.json` | id биомов | `bdfd5ea4248f870f`, `ff5c83d782c6fa83` | minecraft-data@3.120.0 |

   mcmeta — это данные, которые DataExtractor вынимает из серверного jar Mojang, опубликованные
   по тегу на версию; npm-пакет — независимая публичная копия тех же чисел. Оба источника
   лицензированы (MIT), никаких закрытых URL и никаких «своих» данных.

2. **Артефакты патча `T-0008-A20.patch`** (временная копия -> моя Arena-ветка, файлы:

   ```
   tools/arena_t0008_a20/build_1194_to_1201_mapping.py   генератор (скачивает, сверяет хеши, считает, пишет фикстуры)
   tools/fixtures/versions/1.19.4_to_1.20.1/README.md     описание данных, модель, источники, ограничения
   tools/fixtures/versions/1.19.4_to_1.20.1/block_properties_1.19.4.json   схемы свойств и default-состояния 1.19.4
   tools/fixtures/versions/1.19.4_to_1.20.1/block_properties_1.20.1.json   то же для 1.20.1
   tools/fixtures/versions/1.19.4_to_1.20.1/block_state_mapping.json      маппинг state id: диапазоны блоков, runs, правила, источники
   tools/fixtures/versions/1.19.4_to_1.20.1/biome_mapping.json             маппинг id биомов, источники
   tests/test_version_block_biome_mapping.py                9 тестов на эти данные
   ```

   Это test-only данные: их читает только тест, код игры и UI — нет, версия не активируется.

3. **Само отображение (кратко).**

   * Состояния: 1.19.4 — 998 блоков, 23725 state id; 1.20.1 — 1003 блока, 24135 state id.
   * 996 блоков мапятся постоянным сдвигом (по одному `run` на блок в обе стороны).
   * 5 блоков появились в 1.20.1 и не имеют соответствия в 1.19.4: `calibrated_sculk_sensor`
     (21040..21423), `pitcher_crop` (12356..12365), `pitcher_plant` (12366..12367),
     `sniffer_egg` (12659..12661), `suspicious_gravel` (119..122).
   * Ни один блок не удалён.
   * Свойства изменились у двух блоков, они расписаны состояние-в-состояние:
     - `decorated_pot`: в 1.20.0 появилось свойство `cracked`; горшок 1.19.4 — это горшок
       1.20.1 с `cracked=false` (8 состояний 1.19.4 -> 8 из 16 состояний 1.20.1; восемь
       `cracked=true` без соответствия);
     - `torchflower_crop`: в 1.20.0 у культуры осталось две стадии роста вместо трёх;
       зрелое растение 1.19.4 (`age=2`) — это растение 1.20.1 с `age=1`, `age=0`/`age=1`
       мапятся на себя; обратно берётся первое 1.19.4-состояние, дающее 1.20.1-состояние.
   * Биомы: 63 -> 64. `cherry_grove` — новый в 1.20.1, индекс 5; 5 биомов (`badlands` ..
     `birch_forest`) сохраняют индекс, 58 остальных сдвигаются на +1, удалённых нет.

4. **Модель state id.** Состояния блока — комбинации его свойств, свойства в порядке имён,
   последнее меняется быстрее всех; id состояния = первый id блока + индекс комбинации.
   Модель проверена по каждому опубликованному default-состоянию обеих версий: 637/637
   блоков с свойствами в 1.19.4 и 642/642 в 1.20.1, расхождений нет; счётчик состояний
   каждого блока совпал с источником во всех 998/1003 блоках.

## CHECK

Что проверено и чем:

1. **Два независимых источника совпали.** Наборы имён блоков `minecraft-data` и реестра
   `minecraft:block` из mcmeta равны как множества: 998 и 1003, без расхождений. Списки
   биомов (порядок) совпали побайтно в обеих версиях. Число state id непрерывно:
   0..23724 в 1.19.4 и 0..24134 в 1.20.1, без дыр и пересечений.
2. **Модель state id** воспроизводит каждый опубликованный default state id (1279 проверок)
   и каждый счётчик состояний блока. Дополнительно, вне патча, та же модель сошлась на
   1.20.2: 643/643 default-состояния, 24276 состояний — это совпадает с константой
   `OLD_STATES: u32 = 24276` в уже существующем `crates/horizon-protocol/src/adapter/v1_20_2_ids.rs`,
   то есть с таблицей, которую репозиторий раньше собрал из отчётов Mojang.
3. **Целевые тесты:** `python3 -m unittest tests.test_version_block_biome_mapping -v` —
   9/9 OK. Тесты проверяют: непрерывное покрытие пространства state id в обеих версиях;
   что default state id каждого блока совпадает с моделью; что `runs` покрывают ровно
   блоки с неизменной схемой, не пересекаются и обратимы (`reverse_runs` — точная
   инверсия); что внутри `run` свойства состояния совпадают; что у двух изменённых блоков
   каждое состояние 1.19.4 maps ровно в одно состояние 1.20.1 и наоборот; что у добавленных
   блоков нет соответствия; что id биомов совпадают с индексами реестра и что добавлен
   только `cherry_grove`; что у всех источников закреплён sha256 и что файлы свойств
   совпадают с записанными хешами.
4. **Воспроизводимость:** `build_1194_to_1201_mapping.py --check` пересобирает фикстуры в
   временный каталог из скачанных источников и печатает `the fixtures match the sources`.
   Скрипт падает, если любой источник не совпал с закреплённым sha256 или если тег mcmeta
   сдвинулся на другой коммит.
5. **Полный прогон репозитория:** `python3 -m unittest discover -s tests -v` — 1855 тестов,
   3 ошибки, 62 пропуска. Все 3 ошибки доэти и не связаны с патчем:
   `test_prebuilt_game` требует `tarfile.extractall(filter=...)` (python 3.12; здесь 3.11),
   два теста `test_wire_enum_goldens` требуют `rustfmt`, которого нет в песочнице.
   Мой тест в прогоне присутствует и проходит.
6. **Что не делал:** не добавлял версии в `ServerVersion`/UI, не трогал исходники игрового
   кода (в ветку попали только отчёт и патч), не откатывал частный Preview41, не открывал
   PR, не собирал APK, не обращался к внешним игровым серверам, не трогал auth/античит,
   квоты, пароли и токены. Чужие ветки и `main`/`arena-team` не менялись.

## Артефакты

* `docs/arena-team/inbox/A20/T-0008-A20-result.md` — этот отчёт.
* `docs/arena-team/inbox/A20/T-0008-A20.patch` — патч (генератор + фикстуры + тест),
  снят `git diff --cached` из `/tmp/starling-a20` поверх `65af189`.

Применение: `git apply --check T-0008-A20.patch` (или `git am`), затем
`python3 -m unittest tests.test_version_block_biome_mapping -v`.

## Ограничения и что дальше

* Данные тестовые. 1.19.4 не становится поддерживаемой версией; ни один игровой код их
  не читает.
* id биомов — это индексы встроенного списка `worldgen/biome` (по resource id, по алфавиту),
  ровно так же считает и сам репозиторий (`crates/horizon-client-render/src/biome.rs`
  сортирует файлы по имени). Мир с датапаком, который добавляет биомы, имеет свой порядок:
  там id — из реестра мира.
* Per-state id получены из опубликованных диапазонов и default id источников и проверены
  моделью (1279 default id + счётчики всех блоков), но не из живой переписки с сервером.
  Последнее слово — обычный захват 1.19.4 и 1.20.1 сервера (без внешних серверов и без
  обхода авторизации), либо пересборка фикстур из официальных отчётов data generator Mojang
  там, где доступен `piston-meta` (в этой песочнице Mojang-хосты недоступны: HTTP 000).
* Смежные агенты: A19 (packet IDs), A21 (реестры items/entities) могут переиспользовать
  те же источники и тот же генератор; A22/A29 (чанки/свет) могут взять отсюда диапазоны
  state id по версиям.

## NEXT

1. Диспетчеру: применить `T-0008-A20.patch` к рабочей копии и прогнать целевой тест.
2. При доступе к `piston-meta` — пересобрать `build_1194_to_1201_mapping.py` на официальных
   отчётах (`tools/version_port.py prepare 1.19.4 --download` даёт тот же формат отчётов)
   и сверить с текущими фикстурами; расхождений быть не должно.
3. Отдельно подтвердить id биомов обычным захватом: это единственный пункт, который
   сейчас опирается на порядок встроенного списка, а не на переписку с сервером.

Жду дальнейших заданий.
