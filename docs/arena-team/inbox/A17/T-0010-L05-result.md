# T-0010-L05 — A17 — isolated candidate: ordinary item/NBT, metadata, chat, inventory (Python reference, uncompiled Rust)

Задача из `docs/arena-team/tasks/T-0010.md`, запись A17 `T-0010-L05`. Выполнена одна запись. Runtime не менялся, сети и клиента нет, ничего не отправлялось, меню и активация не затронуты. Ветка `arena/9582b5a5-starling`; main, arena-team, чужие ветки, PR, APK не трогались.

## START
- Зависимости по очереди: L01-QA, T-0010-L05-P1 и T-0010-L05-P2 — все `verified`, их blob SHA совпадают с записями.
- База: публичный `9ef119ab` + 9 патчей манифеста T-0005-R5-A11 (итог `ee442952…`, 12132 файла) + A17 `T-0007-A17.patch` (sha `82a4d9a1…`) + P1 (sha `5214e1b8…`) + P2 (sha `2ead780f…`) + L01-QA (blob `5a5c51f2…`, применён на ту же базу).
- Изолированная копия: `/tmp/a17/l05/tree`. Патч L05 строится относительно состояния A17+P1+P2.

## COMMANDS
```
# цепочка: 9 патчей (sha проверены) → A17 → P1 → P2 → L01-QA; unittest 47 OK на этой цепочке (до L05)
# экстрактор L01-QA: 176/197 пакетов, missing 0; ref sha prefix c6f182d1…
# патч L05 на копии состояния A17+P1+P2:
git apply --check -p1 T-0010-L05.patch && git apply -p1 T-0010-L05.patch   # OK
cd tools/a17-item-nbt-metadata-chat
python3 -m unittest discover -s tests                                      # 66 tests, 5 skipped (нет minecraft-data)
A17_MCD_DIR=<minecraft-data 3.120.0>/data/pc python3 -m unittest discover -s tests   # 66 OK
```

## RESULT
Артефакты:
- `docs/arena-team/inbox/A17/T-0010-L05.patch` — 23439 байт, sha256 `5d5d2f91…e8ac`. Файлы: `tools/a17-item-nbt-metadata-chat/l05_candidate.py`, `tools/a17-item-nbt-metadata-chat/tests/test_l05_candidate.py`, раздел в `README.md`.
- Модуль `l05_candidate.py` (stdlib only, самостоятельный импорт проверен):
  - NBT: byte, int, string, list (int/string/compound), compound. Root 763 — пустое u16-имя (иначе `UnknownForm`), root 764 — без имени.
  - Slot: present-флаг, varint id, i8 count в диапазоне 1..127 (иначе `UnknownForm`), optional NBT.
  - Metadata: serializers byte(0), int(1), item_stack(7), compound_tag(16). Остальные — явный `UnknownForm`.
  - Пакеты: window_items, open_window, close_window (обе стороны), window_click (changedSlots с location + slot, cursor), chat-content (system/player/profileless) с проверкой JSON-компонента.
  - Таблица id по minecraft-data 3.120.0: open_window 0x30/0x31, close_window clientbound 0x11/0x12, serverbound 0x0C/0x0E, window_click serverbound 0x0B/0x0D, system_chat 0x64/0x67, player_chat 0x35/0x37, profileless_chat 0x1B/0x1C, entity_metadata 0x52/0x54, set_slot 0x14/0x15, window_items 0x12/0x13.
  - `SOURCE_ANCHORS`: sha256 protocol.json 763 `3b4fb262…65ad`, 764 `e038fd10…04fc`; git blob 763 `ded2ed27…`, 764 `e527ecd7…`; blob SHA Rust-файлов из native-цепочки (buf.rs `6c4f7743…`, item/v1_20_3.rs `8a4e1ac5…`, adapter/v1_20_2.rs `b73ac2a1…`, horizon-core nbt.rs `cb195d93…`, adapter.rs `ca08b380…`); blob P1/P2/T-0007/L01-QA. Все значения вычислены, а не скопированы: проверено `sha256sum`/`git hash-object`.
- Тесты `test_l05_candidate.py` (66): литеральные hex из A17/P1/P2 (проверено grep по исходным фикстурам — все встречаются), декодирование по версиям с канонической равностью 763 ↔ 764 (window_items, window_click A/C, metadata, system_chat, open/close), явные отказы (неизвестный serializer, unsupported NBT tag 11, count 0, не-JSON chat, не-компонент title, непустое имя 763 root, неизвестная версия), сверка id и blob SHA с minecraft-data.

Негативные контроли (на копиях):
- open_window 0x30 → 0x2E в кандидате: FAIL в `test_literal_ids` и `test_minecraft_data_cross_check`.
- sha256 protocol.json в anchors подменён на `0000`: FAIL в `test_anchor_format` и `test_minecraft_data_files_match_anchors`.

## CHECK
Фактически выполнено в этой песочнице:
- Патч L05 применяется на копии A17+P1+P2 (`git apply --check -p1` и `apply` OK).
- 66 тестов без minecraft-data: OK, 5 пропусков. С minecraft-data 3.120.0: 66 OK.
- Модуль импортируется отдельно (без каталога tests).

## ОГРАНИЧЕНИЯ (честно)
- **Rust-кандидат на native-базе не создан.** Задача просила source-кандидат на точной native-базе. В этой сессии rustc и cargo отсутствуют, crates.io недоступен. Поэтому результат — Python-референсная модель `l05_candidate.py`, а не Rust. Rust-код не написан и не компилировался; статус: **Rust uncompiled / не выполнено**. Перенос в `horizon-protocol` требует отдельной задачи.
- Декодеры собственные, независимые от Rust; они проверяют байтовую раскладку, не реальный обмен с сервером или клиентом.
- Числовые значения inventoryType, mode, mouseButton, slot -999/-1 не интерпретируются как семантика окна/клика.
- Не покрыто: data components (1.20.5+), предметы вне обычного набора, реальные серверные состояния окон, реальный вход, Android. Никаких заявлений о реальном сервере или Android нет.
- Entity metadata: subset из 4 serializer; остальные отвергаются явно.

## NEXT
1. Диспетчер: проверить `T-0010-L05.patch` (sha `5d5d2f91…e8ac`) на состоянии A17+P1+P2(+L01-QA) и запустить тесты.
2. Решить, нужен ли отдельный Rust-кандидат (uncompiled) после появления rustc; до этого L05 считается частично выполненным.
3. Жду назначения.
