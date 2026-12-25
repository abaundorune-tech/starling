# T-0005-R2 — архив 26.4 и таблицы адаптеров horizon: переносимый путь и тесты данных (отчёт A8)

```text
agent: A8
task: T-0005-R2 (этап A8)
message_id: T-0005-R2-A8-result
```

## START

- Вход: R1 прошёл на стенде 6/6 (`cargo test -p horizon-protocol negotiation_tests --lib`); client-тест стендом не проверялся (нет ALSA). Новый этап: проверить архив `tools/starling-092/preview-java-264` и реальные таблицы адаптеров horizon-протокола на точной базе `9ef119ab186bf094f4e661768e569f784aabb565`; определить переносимый путь добавления обычной совместимости 26.4 отдельным будущим адаптером; при наличии корректных таблиц — изолированный проверяемый модуль/тесты сопоставления данных без включения адаптера в список/вход.
- Границы: временные копии (`git worktree` на точной базе); production API и списки версий не меняются; main/arena-team/чужие ветки не тронуты; PR/APK нет; секретов нет; внешние серверы не трогались (репозиторий Ghast из архива не загружался — сторонние данные не используются).

## COMMANDS

```text
git worktree add --detach /tmp/t0005/r2 9ef119ab186bf094f4e661768e569f784aabb565
sha256sum -c tools/starling-092/preview-java-264/patches.sha256        # 10-java-26-4.patch: OK
# разбор патча архива (3675 строк, 31 файл, все пути sunrise-*/tools/LICENSES)
# изучение horizon-таблиц: adapter/{adapter,ids}.rs, v*_ids.rs, pinned_ids.rs,
#   tools/generate_packet_id_adapter.py, tools/generate_registry_id_adapter.py, tools/version_port.py
python-генератор: извлечение констант данных из патча архива в v26_4_data.rs (verbatim)
python-скрипт: побайтовая сверка всех констант модуля с "+"-строками патча архива
python-симуляция: 22 проверки всей логики тестов на извлечённых данных
tree-sitter-rust: parse 6 файлов
git worktree add /tmp/t0005/r2v (чистая база); git apply T-0005-R1-A8.patch; добавление R2; git diff
git apply --check/apply на свежих копиях: R2 один; co-apply с A7 (T-0004, hash 611def82…) в обоих порядках
```

## RESULT

### Что есть в архиве (проверено по содержанию, hash патча `da1399187a3e107d022b75c3d40cdbb900d76797d0348c30ed5f4968b5a70779` = `patches.sha256`)

- **Официальные сгенерированные данные** (заголовки "Generated … Do not edit", источники — отчёты data-генератора Mojang двух релизов):
  - block-state runs 26.4↔26.3: `SOURCE_STATES = 37840`, `TARGET_STATES = 35723`, `TO_26_3`/`TO_26_4` (9 runs, строгая карта «имя+свойства»), тест-маркеры `MOVED = (9010, 8599)`, `UNMAPPED = 8599`;
  - registry runs: `ITEM` (10 runs), `BLOCK_ENTITY` (49, тождественный), `ENTITY` (3 runs), `COMPONENT` (2 runs), `FALLING_BLOCK = 52`;
  - номер протокола `778` (`v26_4_connection.rs`).
- **Реализация** (login/play/chunks на протоколе 778) опирается на внешний сторонний crate `ghast-protocol 0.8` / `ghast-auth 0.8` (GitHub Crefax/Ghast, rev `5b31e1f…`, feature `protocol-778-dev`, optional) — wire-таблицы пакетов 26.4 находятся там, **не в архиве**; biomes переводятся по именам из реестра сервера, не статически.

### Переносимый путь для 26.4 в horizon (карта: есть / нет)

Horizon-адаптер версии = `v26_4.rs` (таблицы id пакетов по 5 состояниям × 2 направлениям) + `v26_4_ids.rs` (~30 реестров, quirks, substitutes) + вариант `ServerVersion` (последним шагом). Официальные данные для обоих генераторов horizon — отчёты data-генератора Mojang через штатный `tools/version_port.py prepare 26.4 --download` (источник в коде: `piston-meta.mojang.com/mc/game/version_manifest_v2.json`).

Есть сейчас (архив): протокол 778; block-state runs и counts (совпадают с pinned-таблицами horizon: `TARGET_STATES 35723 == v26_2_ids::PINNED_STATES == v1_21_11_ids::PINNED_STATES`); item/block_entity/entity/component runs; falling block 52 == pinned `pinned_ids::entity_type::FALLING_BLOCK`.

Нет (конкретные пропуски, значения не угадываются):
1. таблицы id пакетов 26.4 по состояниям/направлениям — `tools/generate_packet_id_adapter.py` требует `datagen/reports/packets.json` обоих релизов (в архиве их нет — они внутри стороннего ghast);
2. runs остальных ~26 реестров структуры `ids::Ids` (particle_type, sound_event, command_argument_type, custom_stat, map_decoration_type, block, menu, mob_effect, attribute, stat_type, fluid, game_event, recipe_serializer, slot_display, recipe_display, recipe_book_category, villager_type, villager_profession, position_source_type, consume_effect_type, enchantment_effect_component_type и substitutes) — `tools/generate_registry_id_adapter.py` требует `registries.json` + `blocks.json` обоих релизов;
3. порядок регистрации EntityDataSerializers в 26.4 — в horizon задаётся вручную на релиз (`ids()`), в архиве эквивалента нет;
4. quirks 26.4 (отличия раскладок от 26.3) — нужен layout-дифф по пакетам;
5. substitutes (pinned-записи, которых нет в 26.4) — из сравнения реестров;
6. общее число предметов 26.4 (из runs видно только 1658 совпадающих) и полные counts остальных реестров — придут с `registries.json`.

### Патч

`docs/arena-team/inbox/A8/T-0005-R2-A8.patch` — **полный заменяющий** (включает R1 целиком; `T-0005-R1-A8.patch` и тем более `T-0005-A8.patch` больше не применять): hash `c33af05790af2681566f1383dc6a94ed2b505872`, база `9ef119ab186bf094f4e661768e569f784aabb565`, **+587/−0, только добавления**, 6 файлов. Композиция патча следует прецеденту R1→R0: у R1 и R2 общий хвост `adapter.rs`, последовательное применение двух EOF-hunks с 3-строчным контекстом неоднозначно, поэтому каноническое состояние дерева — один заменяющий патч.

Новое в R2 (сверх R1):
1. `crates/horizon-protocol/src/adapter/v26_4_data.rs` (новый, +67, `#[cfg(test)]`) — данные архива, извлечённые из патча программно (не вручную); созвездие констант: `PROTOCOL`, `SOURCE_STATES`, `TARGET_STATES`, `BLOCK_TO_26_3`/`BLOCK_TO_26_4`, `ITEM`, `BLOCK_ENTITY`, `ENTITY`, `COMPONENT`, `FALLING_BLOCK`, `MOVED`, `UNMAPPED`; единственные преобразования порта — `pub(super)`→`pub(crate)` и префикс `BLOCK_` (один плоский модуль); провенанс в док-комментарии.
2. `crates/horizon-protocol/src/adapter/v26_4_data_tests.rs` (новый, +195, `#[cfg(test)]`) — 4 теста: (а) block-runs корректны, взаимно обратимы, `TO_26_4` — точная инверсия `TO_26_3`, runs заканчиваются ровно на `SOURCE/TARGET_STATES`, покрытие 35721 < обеих величин (в 26.4 нет 2 pinned-состояний, в pinned нет 2119 состояний 26.4), независимая линейная `lookup` совпадает с production `Remap::up` на всех 37840 id, маркеры `MOVED`/`UNMAPPED` подтверждаются; (б) registry-runs корректны и взаимно обратимы (обратное направление выводится и проверяется), falling block 52 ↔ 52 по обоим направлениям; (в) согласие с pinned-таблицами horizon (35723 в обеих таблицах, falling block 52); (г) обещание «не включено»: `from_protocol(778) == None`, ни одна версия не называется "26.4", `PROTOCOL > PROTOCOL_VERSION`.
3. `adapter.rs` (+7 к R1): две `#[cfg(test)]`-декларации модулей перед `mod tests` (стабильный якорь, не пересекающийся с hunks A7/R1).

## CHECK

- Rust-тесты в песочнице не запускались (toolchain отсутствует — как зафиксировано ранее; не обходилось). Результаты тестов верифицированы независимо: python-симуляция всей логики (22/22 OK) на данных, извлечённых из архива; побайтовая сверка констант модуля с патчем архива (OK; `MAX_LOGIN_PACKETS` — внутренняя константа login архива, не данные, корректно не портирована).
- `sha256sum -c patches.sha256` патча архива — OK; производство данных архива из отчётов Mojang следует из кода его генераторов.
- tree-sitter-rust: parse всех 6 файлов патча — без синтаксических ошибок.
- Применение: R2 на чистой базе — `apply --check`+`apply` OK; co-apply с A7 (T-0004) — OK в обоих порядках; в дереве после R2 ровно 11 `#[test]` (6 negotiation + 4 data + 1 client-window); в production-файлах только `#[cfg(test)]`-декларации и 1 строка `include!` внутри `mod tests`.
- Ожидания тестов согласованы с кодом базы: `pinned_ids::entity_type::FALLING_BLOCK = 52` (pinned_ids.rs:43), `v26_2_ids::PINNED_STATES = v1_21_11_ids::PINNED_STATES = 35723`, `from_protocol` ищет только по `ALL`, `older_client`/`older_server` не увидят 778 (нет в таблице).
- Не утверждается: работоспособность входа/чанков 26.4; соответствие ghast-таблиц официальным; пригодность данных архива за пределами проверенного.

## NEXT

- Диспетчеру: применить `T-0005-R2-A8.patch` (вместо R1) на чистой базе и прогнать `cargo test -p horizon-protocol negotiation_tests --lib` (6 тестов, как в R1) и `cargo test -p horizon-protocol v26_4_data_tests --lib` (4 новых); клиентский тест — по Availability ALSA.
- Для полного адаптера 26.4 (владелец решает): подготовить отчёты Mojang для 26.3 и 26.4 штатным `version_port.py prepare` и прогнать оба генератора horizon; пункт 3 (serializers) и 4 (quirks) — ручная сверка по parity-процессу; вариант `ServerVersion::V26_4` добавлять последним шагом, тесты `v26_4_data_tests` тогда переворачиваются в позитивные контракты.
- A7: block-state runs архива согласуются с его переносом таблицы версий (35723 pinned везде).

## Итог

```text
agent: A8
task: T-0005-R2 (этап A8)
state: done
tests: не запускались (toolchain отсутствует); верификация: симуляция логики 22/22, побайтовая сверка данных с архивом, parse 6/6, apply OK (одиночно и с A7 в обоих порядках), 11 тестов в дереве
blocker: cargo-этап: rustc/cargo недоступны в песочнице — не обходились; полный адаптер 26.4 требует официальных отчётов Mojang (карта пропусков в RESULT)
next: wait
```
