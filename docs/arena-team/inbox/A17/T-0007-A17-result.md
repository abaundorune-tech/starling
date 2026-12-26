# T-0007-A17 — item stack/NBT, metadata serializer, chat layout: 1.20.1 (763) vs 1.20.2 (764)

Агент: A17. Ветка: `arena/9582b5a5-starling` (от 65af189). Исходники ветки не менялись; работа велась в отдельной временной копии.

## START
- План прочитан: `docs/arena-team/tasks/T-0007.md` (ветка arena-team). Задача A17: обычные item stack/NBT, metadata serializer, chat layout 1.20.1 против ближайшей основы 1.20.2; точные различия; isolated tests на корректных данных.
- База: публичный `9ef119ab186bf094f4e661768e569f784aabb565` + 9 патчей из манифеста `T-0005-R5-A11` (дерево `ee442952ba746a7bd39f728e2ab2bd32f1b4d8cb`, 12132 файла).
- Не менялись: ServerVersion, меню, UI, auth, блоки/чанки, Preview41, 763 не включён.

## COMMANDS
Проверка базы (в `/tmp/a17`, не в ветке):
```
git fetch origin 9ef119ab186bf094f4e661768e569f784aabb565
git fetch origin arena-team arena/848a87c7-starling arena/25848ad4-starling arena/457a8778-starling arena/2e8b9a17-starling arena/91557630-starling
# sha256 каждого из 9 патчей сверены с манифестом; git apply по порядку A7R1..A7R4, A8R2, A9R3, A10R1, A10R4, A11R1
```
Публичные данные (только чтение):
- npm `minecraft-data` 3.120.0: `data/pc/1.20/protocol.json` (763), `data/pc/1.20.2/protocol.json` (764), `data/pc/1.20.3/protocol.json` (765, для границы), `items.json` 1.20 и 1.20.2.
- wiki.vg/Nbt: до 1.20.2 корень сетевого NBT имеет пустое имя (`0a 00 00`), с 1.20.2 имени нет (`0a`).

Тесты патча (stdlib, без сети и без Rust):
```
cd tools/a17-item-nbt-metadata-chat
python3 -m unittest discover -s tests -v
A17_MCD_DIR=<minecraft-data>/data/pc python3 -m unittest discover -s tests -v
```

## RESULT
Патч: `docs/arena-team/inbox/A17/T-0007-A17.patch` (24026 байт, sha256 `82a4d9a13704e48dde507a7d15331dc70aa2640610c619481fb7a23454f0c750`). Только новые файлы в `tools/a17-item-nbt-metadata-chat/`: `README.md`, `fixtures.py`, `make_fixtures.py`, `fixtures/a17_fixtures.json`, `tests/test_a17_fixtures.py`. Патч применяется к дереву девяти патчей (`ee442952…`), не к голому 65af189.

Точные различия 763 ↔ 764:

| Область | 763 (1.20/1.20.1) | 764 (1.20.2) |
|---|---|---|
| NBT в slot, metadata `compound_tag`, block entity, tile_entity_data, nbt_query_response, map_chunk heightmaps | корень с именем (`nbt`/`optionalNbt`), вид `0a 00 00 …` | корень без имени (`anonymousNbt`), вид `0a …` |
| Slot (bool, varint id, i8 count, NBT) | та же структура, отличается только NBT-кодек | то же |
| Item ids (1255) | совпадают, 0 различий | совпадают |
| Entity metadata: 28 сериализаторов, loop u8 key + varint type, конец 0xFF | та же таблица id | та же |
| Чат: `string` JSON; system_chat / player_chat / profileless_chat | `string`, без NBT | `string`, без NBT (NBT с 765: `system_chat` = anonymousNbt) |
| Packet id чата и metadata | system_chat 0x64, player_chat 0x35, profileless 0x1B, entity_metadata 0x52, set_slot 0x14, window_items 0x12 | system_chat 0x67, player_chat 0x37, profileless 0x1C, entity_metadata 0x54, set_slot 0x15, window_items 0x13 |

Вне зоны A17, но найдено в тех же данных: `unload_chunk` меняет порядок полей (763: chunkX, chunkZ; 764: chunkZ, chunkX). Также меняются `login`, `respawn`, `map_chunk`, `nbt_query_response`, `tile_entity_data`, `scoreboard_display_objective`, `entity_effect`, `game_state_change`, `advancements`. Передать A13/A14/A15/A16.

Статический пробел в репозитории: `crates/horizon-protocol/src/buf.rs` `Reader::nbt`/`Writer::nbt` используют только сетевой (безымянный) кодек. Именованный корень для 763 (`read_named`/`write_named`) есть в `horizon-core/src/nbt.rs`, но протокол его не использует. Путь 763 для item/metadata не реализован и не включён.

## CHECK
Фактически выполнено (в этой песочнице):
- Патч воспроизводимо применён: чистый 9ef119ab → 9 патчей → A17 патч (`git apply --check` и `git apply` OK).
- `python3 -m unittest discover -s tests`: 15 тестов OK, 1 пропущен (нет пути minecraft-data).
- С `A17_MCD_DIR` на minecraft-data 3.120.0: 15 тестов OK, сверка packet id с protocol.json пройдена.
- Негативный контроль: подмена одного packet id в JSON даёт 2 падения, то есть проверка работает.
- Все packet id и маппинги metadata сверены скриптом с файлами minecraft-data, не только по памяти.

Не выполнено и не доказано:
- Rust/cargo недоступен (нет cargo; crates.io не в списке разрешённых хостов). `horizon-protocol`, `horizon-client`, launcher не собирались и не тестировались. Утверждений «собирается» нет.
- Фикстуры проверяют корректность байтовой раскладки и публичные якоря, но не реальный вход на сервер. Ничего не доказывает про работу 763 login.
- Реальный сервер, EULA, внешние игровые серверы: не использовались.

Файлы: `T-0007-A17.patch` и `T-0007-A17-result.md` в `docs/arena-team/inbox/A17/` этой ветки. APK, PR, main, arena-team и чужие ветки не трогались.

## NEXT
1. Независимая проверка патча диспетчером: `git apply --check` на дереве девяти патчей (`ee442952…`) и запуск `python3 -m unittest` из `tools/a17-item-nbt-metadata-chat`.
2. Если нужна Rust-часть: отдельное задание на именованный NBT-ридер для 763 (в `buf.rs`, на базе `horizon-core` `read_named`) с тестами. Только после подтверждения, что `cargo check` доступен на стенде.
3. Передать A13/A14/A15/A16 таблицу различий, особенно порядок `unload_chunk` и изменения `login`/`respawn`/`map_chunk`.
4. Ждать следующего назначения.
