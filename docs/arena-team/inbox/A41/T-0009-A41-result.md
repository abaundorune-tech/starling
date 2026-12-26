# T-0009-A41 — 1.15.2 → 1.16.5: обычные Play packet ID, типизированная таблица с явными missing

```text
agent:   A41
task:    T-0009-A41
state:   review
summary: Типизированная таблица id обычных Play-пакетов 1.15.2 → 1.16.5 (96 clientbound + 49
         serverbound строк) из трёх MIT-источников с pin по git blob / sha256 / npm-integrity.
         Все id явно подтверждены источником; неподтверждённые слоты помечены missing, а не
         заполнены догадками. Патч test/data-only, ничего не активирует.
tests:   31 новых Python-теста (unittest, локальные фикстуры, без сети) — OK в трёх деревьях.
         Полная команда CI `python3 -m unittest discover -s tests`: 1878 тестов с моими файлами
         против 1847 без них, тот же набор из 4 предсуществующих проблем (список ниже).
blocker: нет для этой задачи; ограничения среды зафиксированы в разделе «Блокеры и границы».
next:    жду задания.
```

Артефакты (только эти два файла в этой ветке):

- `docs/arena-team/inbox/A41/T-0009-A41-result.md` — этот отчёт.
- `docs/arena-team/inbox/A41/T-0009-A41.patch` — 209 178 байт, sha256
  `25c81f84dd05fbcfe07cbc56571020626d0fc33fa0091f88a009ca298921d45a`, git blob `4663a2aa0d16b915b0e4ac38622f211d9b2b03ab`.
  Внутри два новых файла: `tests/fixtures/arena-team/T-0009-A41/play_packet_ids_1.15.2_to_1.16.5.json`
  (176 308 байт, sha256 `f7fff8142ecce55bab4d711abc1052ef9dd1c0b0f1cfd234d81bd4d638548624`) и
  `tests/test_play_packet_ids_1_15_2_to_1_16_5.py` (23 764 байта, sha256
  `acbd36bcbc90580a790dcdb8f1cdb56ebb363df329c7f4d58f3bedc1b1329903`). Ни одного исходника Rust, ни UI, ни auth, ни античита.

## START

[START A41 / T-0009-A41] Приступаю. Цель этапа: по планам T-0009 собрать для перехода 1.15.2 → 1.16.5
таблицу id обычных (корректных, не auth) Play-пакетов — типизированную, где каждая строка говорит,
чем именно подтверждён id, а всё неподтверждённое стоит отдельными записями `missing`. Никаких
догадок о id, никаких изменений в коде адаптеров и в списке версий. Работа только во временных
копиях, база — публичная `9ef119ab186bf094f4e661768e569f784aabb565` плюс манифест девяти патчей
`T-0005-R5-A11`.

## COMMANDS (реально выполнено)

1. `git fetch origin` только для чтения: `preview-quarry-java-versions` (это и есть публичная база
   `9ef119ab…`), ветки A7/A8/A9/A10/A11, `arena-team` (план `tasks/T-0009.md`, `PROTOCOL.md`).
2. Воспроизведение базы: `git archive 9ef119ab… | tar -x` во временную копию →
   `git init` + коммит → `git write-tree` = `50d8fce7d6fabae0e820551e216cfeb4eb2358e8`, что совпало с
   `git rev-parse 9ef119ab^{tree}`; 12 123 записи в дереве.
3. Проверка манифеста R5: девять патчей из `T-0005-R5-A11-result.md` применены по порядку во второй
   временной копии; все девять blob-ID и sha256 совпали с манифестом, итоговое дерево
   `ee442952ba746a7bd39f728e2ab2bd32f1b4d8cb` — то же, что в манифесте.
4. Сбор источников (доступна только github.com / api.github.com / codeload / npmjs / pypi):
   `api.github.com … /contents/<path>?ref=<revision>` c `Accept: application/vnd.github.raw`,
   `git hash-object` по каждому скачанному файлу сверен с blob из API.
   - **S1 MCCTeam/UMPK**, revision `a1e743b48d526f5a7645b47ec48c10b65237edf9` (2026-10-11), LICENSE = MIT:
     `data/java/578/packets.json` (в `_provenance` помечен как **1.15.2**) и
     `data/java/754/packets.json` (помечен как **1.16.5**), плюс `735/736/751/753` для шагов цепочки,
     `data/java/shared/packet-names.json`, `data/java/shared/codec-eras.json`, `LICENSE`.
     Единственный найденный источник, который даёт **числовой `protocol_id`** прямо для обеих версий.
   - **S2 barneygale/quarry**, revision `8e07eb1845f3446e528d1ae575cbebde9a882e9c`, `COPYING.txt` = MIT,
     `setup.py license='MIT'`; `quarry/data/packets/0578_1.15.2.csv`, `0751_1.16.2.csv`,
     `0753_1.16.3.csv`, `0754_1.16.4.csv` и `quarry/data/packets.py` (механика id: счётчик по строкам
     раздела, явного столбца id нет). Независимая проверка: sdist `quarry-1.9.6.tar.gz`
     (pypi, sha256 `8ea9fac650f35f2eec475d567caa5c4fadd47edecf06ee2df1453475d6d3f9ae`, 66 924 байт) —
     все четыре CSV внутри **побайтово совпали** (`cmp`) с блобами на pin-овой ревизии.
   - **S3 PrismarineJS/minecraft-data**, revision `0472b895985a7be903a86dfd8ce814c1edb8d8d2`, README
     «## License: MIT»; `data/pc/common/protocolVersions.json`
     (1.15.2 → 578, 1.16.4 → 754, 1.16.5 → 754, 1.16.3 → 753, 1.16.2 → 751),
     `data/pc/1.16.5/version.json`, `data/pc/1.16.4/version.json`; списки имён для сверки —
     из неизменяемого npm-снапшота `minecraft-data@2.100.1`
     (tarball sha1 `c545d142e397a542a40e40ef37f151371e5f0a01` и
     sha512 `sha512-MhcH2lIfCJDU8ZUO/NqLmqn8vi264b09L+B2Xgj64RPSNCPZF/Rr08KHSTddfozFGfadVTvZ2msFBGSuGPhHog==`
     **пересчитаны** по скачанному tarball и совпали с `dist.shasum` / `dist.integrity`).
5. `python3 .local/a41/build_fixture.py` (временная песочница, не коммитится) → фикстура. Два независимых
   прогона дают одинаковый sha256 (`f7fff814…`).
6. `python3 -m unittest tests.test_play_packet_ids_1_15_2_to_1_16_5` в трёх деревьях; полная
   `python3 -m unittest discover -s tests` с моими файлами и без них; `git apply --check` + `git apply`
   патча во все три дерева.
7. `git diff HEAD~1 HEAD --binary` → `T-0009-A41.patch`; публикация только в docs/arena-team/inbox/A41/.

## RESULT

### Что в таблице

Фикстура `tests/fixtures/arena-team/T-0009-A41/play_packet_ids_1.15.2_to_1.16.5.json`,
схема `starling.arena-team.play-packet-id-table/v1`. Только состояние **play**, оба направления,
только обычные корректные пакеты (никаких вредоносных, неизвестных или auth-пакетов).

Столбцы типизированы в `column_types`, и тест сверяет, что у каждой строки нет столбца вне объявления:

| столбец | тип |
|---|---|
| `ordinal` | int ≥ 0, уникален в направлении |
| `packet_1_15_2`, `packet_1_16_5` | `minecraft:<имя>` \| null (имя именно той версии, где пакет есть) |
| `id_1_15_2`, `id_1_16_5` | int 0..255 \| null |
| `change` | enum `same` \| `renumbered` \| `removed_unmapped` \| `added_unmapped` \| `missing` |
| `codec_1_15_2`, `codec_1_16_5` | строка эпохи кодека S1 (`V1_15`, `V1_16`, `V1_16_2`) \| null |
| `layout_codec_changed` | bool |
| `ids_along_chain` | `[[protocol, id\|null], …]` по цепочке 578 → 735 → 736 → 751 → 753 → 754 |
| `id_changes` | список шагов, где id S1 отличается от предыдущего шага |
| `quarry_name_at_id_1_15_2`, `quarry_name_at_id_1_16_4` | имя, которое S2 даёт этому числу (независимая сверка) |
| `cross_source` | `{state: aligned \| aligned_absent \| divergent \| single_source, basis: string}` |
| `rename_candidate`, `chain_step_lost`, `chain_step_gained`, `chain_coincidence` | только у unmapped-строк; `confirmed: false` |
| `evidence` | непустой список `<источник>:<путь внутри источника>` |

Числа (оба направления, из S1, сверено тестами):

| направление | строк | same | renumbered | removed_unmapped | added_unmapped | id 1.15.2 | id 1.16.5 | сверка S2 |
|---|---|---|---|---|---|---|---|---|
| play clientbound | 96 | 12 | 77 | 4 | 3 | 0..92 (93 пакета) | 0..91 (92 пакета) | 92/93 |
| play serverbound | 49 | 15 | 30 | 1 | 3 | 0..45 (46 пакетов) | 0..47 (48 пакетов) | 46/46 |

- Номера id в обеих версиях идут подряд 0..n−1, без дыр и без повторов — это проверено, а не принято на веру.
- Сдвиги умеренные: |Δid| = 1 или 2 (например `minecraft:keep_alive` serverbound 15 → 16,
  `minecraft:add_mob` clientbound 3 → 2).
- Строки, чей id не изменился: clientbound `add_entity` 0, `add_experience_orb` 1, `set_display_objective` 67,
  `set_entity_data` 68, `set_entity_link` 69, `set_entity_motion` 70, `set_experience` 72, `set_health` 73,
  `set_objective` 74, `set_passengers` 75, `set_player_team` 76, `set_score` 77;
  serverbound `accept_teleportation` 0 … `interact` 14 (15 строк).
- **Когда именно** всё поменялось (по цепочке шагов S1): все изменения id приходятся на 735 (1.16) и
  751 (1.16.2); на шагах 736 (1.16.1), 753 (1.16.3) и **754 (1.16.5) не сдвинулся ни один id**
  (`change_by_protocol_step` в фикстуре, шаг 754 и 753 дают `id_changes = 0`). Это отдельная,
  проверяемая опора для того, что колонка 1.16.5 = колонка 754.
- Потери/появления имён:

| строка | 1.15.2 | 1.16.5 | шаг цепочки | сверка S2 |
|---|---|---|---|---|
| `minecraft:add_global_entity` | 2 | нет | потерян в 735 | тоже unmatched |
| `minecraft:chunk_blocks_update` | 16 | нет | потерян в 751 | тоже unmatched |
| `minecraft:set_equipped_item` | 71 | нет | потерян в 735 | **расхождение** (S2 считает id 71 занятым) |
| `minecraft:set_spawn_position` | 78 | нет | потерян в 735 | тоже unmatched |
| `minecraft:set_equipment` | нет | 71 | появился в 735 | один источник |
| `minecraft:set_default_spawn_position` | нет | 66 | появился в 735 | один источник |
| `minecraft:section_blocks_update` | нет | 59 | появился в 751 | один источник |
| `minecraft:recipe_book_update` (SB) | 29 | нет | потерян в 751 | тоже unmatched |
| `minecraft:jigsaw_generate` (SB) | нет | 15 | появился в 735 | один источник |
| `minecraft:recipe_book_change_settings` (SB) | нет | 30 | появился в 751 | один источник |
| `minecraft:recipe_book_seen_recipe` (SB) | нет | 31 | появился в 751 | один источник |

  Каждой такой паре S1 сопоставил кандидата на переименование (`rename_candidate` / `chain_coincidence`) —
  но **маппинг не записан**: `packet_1_16_5` у потерянной строки остаётся `null`, а `confirmed: false`.
  Ни один из просмотренных источников не утверждает, что `set_equipped_item` = `set_equipment` или что
  `set_spawn_position` = `set_default_spawn_position`; `data/java/shared/packet-names.json` (собранная
  самим UMPK таблица алиасов) содержит только два алиаса для протокола 47 и ничего про эти пакеты.
  Это ровно тот случай, который план просит оставить пустым, а не додумать.

### Явные missing (ничего не придумано вместо данных)

В `states.play.<direction>.unconfirmed` отдельными записями со `state: "missing"`:

| версия | протокол | id | почему пусто |
|---|---|---|---|
| 1.15.2 | 578 | 93 (clientbound) / 46 (serverbound) | S3 (minecraft-data) ставит после своего списка безымянный слот `packet`; у S1 и S2 там ни имени, ни id |
| 1.16.2 | 751 | 92 (clientbound) / 48 (serverbound) | то же самое в последней таблице 1.16.x, которую публикует S3 |
| 1.16.5 | 754 | — | S3 вообще не публикует `protocol.json` для 1.16.3/1.16.4/1.16.5 (проверено и на pin-овой ревизии, и в npm-снапшоте), поэтому третьего подтверждения числовых id 1.16.5 нет |

Кроме того, в `to_version.evidence` честно указано, что файл S2 называется `0754_1.16.4.csv`, а
`1.16.5.csv` у S2 нет; равенство 1.16.4/1.16.5 опирается на S3 (`1.16.4 → 754`, `1.16.5 → 754`) и на то,
что S2 хранит один и тот же blob `15d6d11486…` для файлов 751, 753 и 754.

### Провенанс (pin; полный вид — в `sources[]` фикстуры, включая sha256 целиком)

| источник | путь | blob | sha256 | байт |
|---|---|---|---|---|
| UMPK `a1e743b4` (MIT) | `data/java/578/packets.json` | `7925e0cc2e` | `08e171aa0cbdb472…` | 18833 |
| UMPK | `data/java/735/packets.json` | `8e259833f7` | `75e505913cce2c7c…` | 18833 |
| UMPK | `data/java/736/packets.json` | `0e24213c78` | `e8ee297d09bec2a5…` | 18835 |
| UMPK | `data/java/751/packets.json` | `747188255a` | `5ce3e9769e8dacdd…` | 19282 |
| UMPK | `data/java/753/packets.json` | `b114afb748` | `5d2c3282d0e26387…` | 19282 |
| UMPK | `data/java/754/packets.json` | `271bf09eb2` | `41f8c73d42e90ee0…` | 19282 |
| UMPK | `data/java/shared/packet-names.json` | `f265bd78af` | `684db9fe4bf0ac67…` | 277 |
| UMPK | `data/java/shared/codec-eras.json` | `01bba4e06d` | `e215c3b4523d71a1…` | 914 |
| UMPK | `LICENSE` | `bc85d77ad1` | `c66fa7793b5e1993…` | 1074 |
| quarry `8e07eb18` (MIT) | `quarry/data/packets/0578_1.15.2.csv` | `ec168fd92e` | `0219f0cb33920b03…` | 4730 |
| quarry | `quarry/data/packets/0751_1.16.2.csv` | `15d6d11486` | `8d55b1ed3a94e312…` | 4765 |
| quarry | `quarry/data/packets/0753_1.16.3.csv` | `15d6d11486` | `8d55b1ed3a94e312…` | 4765 |
| quarry | `quarry/data/packets/0754_1.16.4.csv` | `15d6d11486` | `8d55b1ed3a94e312…` | 4765 |
| quarry | `quarry/data/packets.py` | `c07016a152` | `78652452d8a987cc…` | 1952 |
| quarry | `COPYING.txt` | `e170a4507b` | `caf219368cb5648a…` | 1138 |
| minecraft-data `0472b895` (MIT) | `data/pc/common/protocolVersions.json` | `80ea3d3199` | `d140d92be9b9f0d7…` | 128752 |
| minecraft-data | `data/pc/1.16.5/version.json` | `8f9c3964aa` | `3311551aae791eb9…` | 79 |
| minecraft-data | `data/pc/1.16.4/version.json` | `acfa760f83` | `3ba97de47a2c7f6f…` | 79 |
| minecraft-data npm 2.100.1 | `data/pc/1.15.2/protocol.json` | — | `d15c07cd02c7970e…` | 136915 |
| minecraft-data npm 2.100.1 | `data/pc/1.16.2/protocol.json` | — | `4e1eefb43e5055ba…` | 137939 |

Все 19 файлов с GitHub: `git hash-object` по скачанным байтам совпал с blob из Contents API (19/19).

Оговорка по цепочке: сам UMPK в `_provenance` пишет `mapping_source: mojang-proguard`,
`sources: ["decompiled ConnectionProtocol.java (registration order == wire id)"]`. В репозиторий
попадают только числа и имена (факты о проводе) с указанием лицензии MIT и pin; ни одного файла
Mojang, ни `.jar`, ни декомпилированного исходника здесь нет — пути и расширения, которые
`tools/check_public_tree.py` отвергает, патч не трогает (новый файл — `.json`, второй — `.py`, оба в `tests/`).

## CHECK (что реально проверено и прошло)

- 31 тест `tests/test_play_packet_ids_1_15_2_to_1_16_5.py`: `Ran 31 tests … OK` в трёх деревьях:
  чистая база `9ef119ab`, дерево девяти патчей `ee442952…`, база `65af189e…` (текущая ветка).
  Тесты **оффлайн**: читают только фикстуру; сеть, игра, сервер, Mojang-файлы не используются.
  Что они держат: типы и enum-ы каждой строки; непрерывность 0..n−1 и уникальность id;
  соответствие `change` двум числам; совпадение `ids_along_chain`/`id_changes`; пересчёт сверки S2
  (LCS по собственному списку имён S2 и по списку S1, без словаря имён) и совпадение результата с
  записанным; «unmapped остаётся unmapped» (никаких заполненных переименований); «missing-слоты
  нигде не использованы как id»; полнота провенанса (MIT, 40-символьный revision, sha256, байты,
  `evidence` → реальный путь в реальном источнике); отсутствие токенов/паролей/ключей в данных.
- Два неудачных прогона на этапе отладки были реальными и исправлены: неверная реализация LCS в тесте
  (59 вместо 90 совпадений) и незаполненный `rename_candidate` в `column_types`. После этого — стабильный зелёный.
- Воспроизводимость фикстуры: два прогона генератора → один и тот же sha256 `f7fff814…`.
- Целостность источников: npm `dist.shasum` (sha1) и `dist.integrity` (sha512) пересчитаны по tarball;
  pypi sdist quarry сверен по sha256 и `cmp` четырёх CSV с git-блобами; `git hash-object` 19 файлов совпал с API.
- Манифест R5 воспроизведён независимо: 9/9 blob и sha256 совпали, дерево `ee442952…` совпало.
- Патч: `git apply --check` и `git apply` OK на `9ef119ab`, на дереве девяти патчей и на `65af189e`.
- Полная CI-команда Python-тестов: **с** моими файлами `Ran 1878 tests … FAILED (failures=1, errors=3, skipped=62)`;
  **без** них в том же дереве `Ran 1847 tests … FAILED (failures=1, errors=3, skipped=62)`.
  Разница — ровно +31 пройденных теста, набор проблем тот же и он предсуществующий (не мой):
  `test_rust_pin.RustPinTests.test_active_workflows_use_the_pin` (FAIL),
  `setUpClass (test_network_guard.NetworkGuard)` (ERROR),
  `test_prebuilt_game.SdkAssetTests.test_gather_takes_every_legs_archives_once_and_one_build_data_that_all_copies_match` (ERROR),
  `test_wire_enum_goldens.WireEnumDiscoveryTests.test_hook_id_guard_uses_same_source_reference_not_captured_constant` (ERROR).
- Границы соблюдены (проверено по составу патча): изменены только два новых файла под `tests/`;
  `crates/horizon-protocol/src/adapter/` не тронут (там по-прежнему только 1.20.2+, 1.15.2/1.16.5 не
  добавлены ни в какой список версий, ни в UI, ни в auth/античит); `main`, `arena-team` и чужие ветки
  не менялись; ни PR, ни APK, ни релизных тегов; секретов нет.

## Не проверено и не заявляется

- **Ничего не компилировалось**: в песочнице нет `cargo`/`rustc` (`which` пуст), поэтому нет ни сборки,
  ни `cargo test`. Rust-тестов я не добавлял и не запускал.
- **Нет живого протокола**: нет Java, нет server.jar, нет EULA-подтверждения, внешних игровых серверов
  не касались; таблица — документация и данные, а не подтверждение входа. Никаких утверждений, что
  1.15.2 или 1.16.5 «подключается».
- **payload/поля пакетов не проверялись**: таблица только про числа id и эпоху кодека из S1.
- Поля `codec_*` — метки эпохи из S1, а не посимвольная проверка разводки.
- Сверка S2 позиционная: численного столбца id у S2 нет, id там возникают из порядка строк
  (`quarry/data/packets.py`); построчное совпадение имён S1↔S2 не утверждается — сравнивается только
  структура сдвига (см. метод в `cross_source_structure.method`).

## Блокеры и ограничения

1. Сетевая политика песочницы: разрешены github.com, api.github.com, codeload.github.com,
   registry.npmjs.org, pypi.org, files.pythonhosted.org. Значит **недоступны** ни wiki.vg /
   minecraft.wiki, ни `piston-data.mojang.com`, ни запуск
   `tools/version_port.py prepare 1.15.2 --download` → canonical `datagen/reports/packets.json`
   (тот самый формат, из которого `tools/generate_packet_id_adapter.py` строит адаптеры) получить нельзя.
   Именно поэтому таблица опирается на MIT-зеркала с provenance, а не на родной репозиторию отчёт.
   Для сборки настоящего адаптера диспетчеру/владельцу нужно прогнать data-gen на легальной копии
   клиента — это отдельная операция вне этой задачи.
2. Ни в одном из просмотренных разрешённых источников нет отдельно опубликованного
   `protocol.json` именно для 1.16.5 (minecraft-data не публикует его ни на pin-овой ревизии, ни в
   старом npm-снапшоте) — это отмечено как `missing` и не закрыто догадкой.
3. Запись в «собственной новой Arena-ветке»: платформа фиксирует сессию за одной веткой, и создать
   вторую из этой сессии нельзя (ветка переименовывается/создаётся только вне сессии). Публикация
   выполнена в собственной ветке сессии `arena/1881464b-starling` — той же схемы именования, что у
   A7–A12 (`arena/<hash>-starling`). Если диспетчеру нужно отдельное ответвление, его можно создать
   из этого коммита без изменений содержимого; скажите — сделаю, но сам переключать ветку сессии не стал.

## NEXT

Жду задания. Полезные продолжения, которые я не делаю без назначения: (1) прогон data-gen на легальной
копии 1.15.2/1.16.5 и сверка с этой таблицей; (2) тот же формат для пар A42/A43 (block/biome id и
представление инвентаря), если владелец подтвердит; (3) перевод строки `rename_candidate` в
подтверждённый маппинг только после источника, который его утверждает.
