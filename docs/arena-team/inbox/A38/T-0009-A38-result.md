# T-0009-A38 — 1.17.1→1.18.2: ordinary Play packet table; source provenance and isolated fixture

## START

- Задача T-0009-A38 из плана T-0009 (https://github.com/abaundorune-tech/starling/blob/arena-team/docs/arena-team/tasks/T-0009.md): «1.17.1→1.18.2: ordinary Play packet table; source provenance and isolated fixture».
- База: публичный коммит `9ef119ab186bf094f4e661768e569f784aabb565` и точный манифест A11 (T-0005-R5): https://github.com/abaundorune-tech/starling/blob/arena/848a87c7-starling/docs/arena-team/inbox/A11/T-0005-R5-A11-result.md (читал полностью; это манфакт цепочек A7/A8/A9/A10/A11, не трогал их патчи и не применял их).
- Рабочая ветка этого сеанса: `arena/2711d099-starling` (база `65af189eb16a2de92fb3e416c3fd3a0adf6b2fa7`). Все изменения — только на этой ветке.
- Ограничения, которые соблюдены: только обычные корректные данные и локальные фичуры; легитимные публичные источники с provenance/лицензией; не активировал/не верюйзил никакие версии (ServerVersion, UI и т.п. не трогали); не менял UI/auth/античит; не откатывал приватный Preview41; без внешних игровых серверов, вредоносных пакетов, эксплуатации, обхода ограничений и секретов; не создавалось PR/APK; чужие ветки и `main`/`arena-team` не менялись; исходники ветки не менялись — добавлены только doc-результат и test/data-only патч.

## COMMANDS

1. Осмотр репозитория: `git status`, `git branch -a`, `git ls-remote origin` — ветка `arena/2711d099-starling`, чистый рабочий tree.
2. Загрузка плана T-0009 и манифеста A11 (fetch страниц GitHub, чисто чтение).
3. Поиск легитимного публичного источника протокола:
   - `https://minecraft.wiki/w/Java_Edition_protocol/Packets` — текущая страница (26.3, protocol 777; лицензия CC BY-SA 3.0 на шаблоне страницы).
   - `https://minecraft.wiki/w/Minecraft_Wiki:Projects/wiki.vg_merge/Protocol_History` — протокол-номера: 1.17.1 = 756, 1.18 = 757, 1.18.1 = 757, 1.18.2 = 758.
   - Версионных страниц протокола на wiki нет; таблицы пакетов взяты из архивных ревизий страницы «Java Edition protocol/Packets» через публичный MediaWiki API:
     - 1.17.1: revision `2772712` (2021-09-29T22:35:18Z) — страница заявляет «1.17.1, protocol 756»;
     - 1.18.2: revision `2772770` (2022-03-10T17:10:47Z) — страница заявляет «1.18.2, protocol 758».
   - Ревизию 1.17.1 читал в full: как разбещённую страницу (33 chunk) и raw-wikitext (23 chunk); ревизию 1.18.2 — как разбещённую страницу (34 chunk). Каждая строка таблицы проверена по Packet-ID строкам wiki-таблиц обеих ревизий.
4. Временная копия: `git archive 65af189 | tar -x -C /tmp/a38-temp` (чистая база), затем добавлены два файла (test/data-only):
   - `tests/fixtures/arena_a38_play_packet_table_1_17_1_1_18_2.json` (data-only фичура: обе Play-таблицы + provenance);
   - `tests/test_arena_a38_play_packet_table.py` (isolated локальный unittest, сеть не использует).
5. Запуск теста в копии: `python3 -m unittest tests.test_arena_a38_play_packet_table -v` — `Ran 7 tests … OK`.
6. Генерация патча: `git diff --cached` в временной копии → `T-0009-A38.patch` (23307 байт, 454 строки, только два новых test/data-only файла).
7. Проверка патча на свежей копии базы: `git apply --check` → OK, `git apply` → OK, повторный запуск теста → `Ran 7 tests … OK` (второй независимый прогон дал тот же результат).

## RESULT

Артефакты на ветке `arena/2711d099-starling`:

- `docs/arena-team/inbox/A38/T-0009-A38-result.md` (этот файл);
- `docs/arena-team/inbox/A38/T-0009-A38.patch` (test/data-only патч; sha256 `0947fa297978e11aeccbc0e216d99b597d09f4454fe848e36803e901362834eb`, 23307 байт).

Содержимое патча (только test/data-only, из временной копии):

| Файл | sha256 |
| --- | --- |
| `tests/fixtures/arena_a38_play_packet_table_1_17_1_1_18_2.json` | `97ad6e93203d621f0bcbc68c6afef4e0b9e43212bb3ec46b5c8620602b9e24f6` |
| `tests/test_arena_a38_play_packet_table.py` | `19df4b7cc19ad302afa1725577d610f90fc1a488eae664cf76f1998ddd7b6488` |

Проверенные данные (Play, Java Edition; id → имя по документации):

- **1.17.1, protocol 756**: clientbound 103 пакета `0x00`–`0x66`; serverbound 48 пакетов `0x00`–`0x2F`.
- **1.18.2, protocol 758**: clientbound 104 пакета `0x00`–`0x67`; serverbound 48 пакетов `0x00`–`0x2F`.
- **Serverbound абсолютно идентична** в 1.17.1 и 1.18.2 (48 пакетов, `0x00` Teleport Confirm … `0x2F` Use Item) — проверено по обеим ревизиям, каждому ID.
- **Clientbound-delta (1.17.1→1.18.2) точно одна**:
  - в 1.18.2 добавлен пакет **«Update Simulation Distance» в `0x57`**;
  - все последующие clientbound-пакеты сдвигаются на +1: `0x58` Set Title SubTitle, `0x59` Time Update, `0x5A` Set Title Text, `0x5B` Set Title Times, `0x5C` Entity Sound Effect, `0x5D` Sound Effect, `0x5E` Stop Sound, `0x5F` Player List Header And Footer, `0x60` NBT Query Response, `0x61` Collect Item, `0x62` Entity Teleport, `0x63` Advancements, `0x64` Entity Properties, `0x65` Entity Effect, `0x66` Declare Recipes, `0x67` Tags (в 1.17.1 Tags был `0x66`);
  - doc-имя `0x22` в 1.18.2 — «Chunk Data And Update Light», в 1.17.1 — «Chunk Data» (имя по той же документации; ID без изменений).
  - всё остальное clientbound (`0x00`–`0x56`, кроме `0x22`) идентично.

Provenance (записано в фичуре):

- Источник: Minecraft Wiki (бывший wiki.vg), страница «Java Edition protocol/Packets»:
  - 1.17.1: **https://minecraft.wiki/w/Java_Edition_protocol/Packets?oldid=2772712** (2021-09-29).
  - 1.18.2: https://minecraft.wiki/w/Java_Edition_protocol/Packets?oldid=2772770 (2022-03-10).
- Протокол-номера: https://minecraft.wiki/w/Minecraft_Wiki:Projects/wiki.vg_merge/Protocol_History (1.17.1→756, 1.18→757, 1.18.1→757, 1.18.2→758).
- Лицензия: ревизии 2022 года прямо указывают, что существенные воспроизведения страницы должны использовать CC BY-SA 4.0; текущие страницы wiki снабжены бейджем CC BY-SA 3.0. Пакетные ID/имена — данные протокольной документации, переписаны с атрибуцией.

## CHECK

- Чистая база: временная копия из `git archive` коммита `65af189` — патч применился без ручных правок (`git apply --check` OK, `git apply` OK).
- Локальный isolated-тест (без сети, без серверов, без игры): `python3 -m unittest tests.test_arena_a38_play_packet_table` — **`Ran 7 tests`, `OK`** (два независимых прогона: в копии создания и во второй копии после `git apply`).
- Что проверили тесты: provenance-блок и протокол-номера; клиентбаунд-таблицы 1.17.1 (`0x00`–`0x66`, 103) и 1.18.2 (`0x00`–`0x67`, 104) — только линейность ID и уникальность имён; serverbound-идентичность; точная delta (вклады `0x00`–`0x56` равны, кроме документированного имени `0x22`; `0x57` в 1.18.2 = «Update Simulation Distance»; дальше сдвиг на 1; разница в кол-ве = 1).
- Что проверил я лично по wiki-ревизиям: каждая строка обеих таблиц (ID + заголовок секции) в revisiях 2772712 и 2772770; не из memory, а по строкам Packet ID таблиц.
- Не проверял (и не утверждаю): сборку Rust-кратов, запуск клиента/launcher, тестирование против реального сервера, сетевую совместимость — их не было. Не применил патчи A7–A11 из манифеста и не трогал ServerVersion/UI/auth/античит.

## NEXT

- Результат завершён и отправлен на ветку `arena/2711d099-starling` (результат-документ + патч), push в origin выполнен.
- Жду следующего задания (ожидаю проверку диспетчером/старшим агентом и дальнейшие COMMANDS).
