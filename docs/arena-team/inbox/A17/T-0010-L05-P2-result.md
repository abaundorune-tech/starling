# T-0010-L05-P2 — A17 — executable fixture tests: open_window, close_window, window_click, 763 ↔ 764

Задача из `docs/arena-team/tasks/T-0010.md` (ветка arena-team), запись A17 `T-0010-L05-P2` в `QUEUE.json` со статусом `assigned`. Выполнена одна запись. Полный L05 не запускался. Runtime не менялся, сети и клиента нет, ничего не отправлялось.

## START
- Очередь прочитана (4 части). Задача: отдельный набор корректных inventory fixtures: обычные open_window, close_window и window_click, точные поля и вложенные changedSlots, named/nameless NBT, сохранение count/id для обычных предметов. Использовать P1 как основу, не повторять window_items/set_slot.
- База: публичный 9ef119ab + 9 патчей манифеста T-0005-R5-A11 (`ee442952…`) + A17 `T-0007-A17.patch` (sha `82a4d9a1…`) + P1 `T-0010-L05-P1.patch` (sha `5214e1b8…`, проверен по записи очереди). P2 строится относительно этого состояния.
- Ветка `arena/9582b5a5-starling`, локальный checkout на коммите `039a0ae9` (мой P1).

## COMMANDS
```
# исходные данные: npm minecraft-data 3.120.0
sha256 data/pc/1.20/protocol.json   = 3b4fb2620f5d08927f94509ae028b475f7ef3bf2e7eb987af499d3ad632765ad   (763)
sha256 data/pc/1.20.2/protocol.json = e038fd10ee94a8395062034e6ad8aff6c989e7206b74906c3a04daebc7c004fc   (764)

# состояние: 9 патчей → A17 → P1 (git apply --check/apply OK)
cd tools/a17-item-nbt-metadata-chat
python3 -m unittest discover -s tests -v                                              # 47 tests, 3 skipped
A17_MCD_DIR=<minecraft-data>/data/pc python3 -m unittest discover -s tests -v          # 47 OK
# негативный контроль: window_click.mouseButton i8 → u8 в копии данных → FAIL
git apply --check T-0010-L05-P2.patch && git apply T-0010-L05-P2.patch                # OK на состоянии A17+P1
```

Точные определения из protocol.json (одинаковы в 763 и 764, кроме NBT внутри slot):
- clientbound `open_window`: varint windowId, varint inventoryType, string windowTitle.
- clientbound и serverbound `close_window`: u8 windowId.
- serverbound `window_click`: u8 windowId, varint stateId, i16 slot, i8 mouseButton, varint mode, varint-counted changedSlots `[i16 location, slot item]`, slot cursorItem.

## RESULT
Артефакты:
- `docs/arena-team/inbox/A17/T-0010-L05-P2.patch` — 15499 байт, sha256 `2ead780f…0f49`. Файлы: `tools/a17-item-nbt-metadata-chat/l05_p2_fixtures.py` (sha `005c5467…`), `tools/a17-item-nbt-metadata-chat/tests/test_l05_p2.py` (sha `bd37ad78…`), раздел в README.
- Что покрыто:
  - **open_window**: литеральный hex `ac0202107b2274657874223a224368657374227d` (windowId 300 как 2-байтовый varint, inventoryType 2, заголовок `{"text":"Chest"}` с varint-длиной 16). Одинаковые байты в 763 и 764. Пустой заголовок `000000`.
  - **close_window**: u8, литералы `00` и `ff`, отказ при 256 и при лишнем байте.
  - **window_click**: три литеральные формы для обеих версий:
    - A: окно 0, state 7, slot 36, button 0, mode 1, два changedSlots (stone ×64 в location 36 и sword с Damage 5 в location 9), пустой cursor.
    - B: окно 2, state 8, slot -999, button 1, mode 4, без changedSlots, cursor stone ×3.
    - C: окно 0, state 9, slot -1, changedSlots sword с NBT `Name:"x"` и cursor sword с пустым compound.
  - **roundtrip**: decode→encode побайтно для всех форм, обе версии. Данные id, count и NBT payload для changedSlots и cursor совпадают между 763 и 764. Различается только корневой заголовок NBT: 2 байта на каждый именованный корень (в A один sword-NBT, то есть 2 байта; в C два NBT-корня, то есть 4 байта).
  - **отказы**: windowId 256, slot вне i16, mouseButton вне i8, отрицательный mode, location вне i16, усечение, лишние байты, present-флаг cursor = 2, 764-байты, прочитанные по правилу 763, не принимаются молча, неизвестная версия.
  - **поля против minecraft-data**: типы open_window, close_window и window_click в 1.20 и 1.20.2 совпадают с кодом; negative control ловит подмену типа.

## CHECK
Фактически выполнено в этой песочнице:
- P2 применяется на состоянии A17+P1 (`git apply --check` и `git apply` OK). После применения файлы побайтно совпадают с рабочей копией.
- 47 тестов без minecraft-data: OK, 3 пропуска (проверки minecraft-data). С minecraft-data 3.120.0: 47 OK, пропусков нет.
- Литеральные hex вручную сверены с побайтным разбором (например, CLICK_A для 763 — `00 07 0024 00 01 02 | 0024 01 01 40 00 | 0009 01 9d06 01 0a0000 03 0006 Damage 00000005 00 | 00`).
- Негативный контроль `mouseButton` (i8 → u8) даёт FAIL.

Ограничения (честно):
- Числовые значения inventoryType, mode и mouseButton не интерпретируются как имена режимов. Это сырые значения фикстур, не проверенная семантика клика или типа окна. Поэтому `mode` и `inventoryType` не утверждаются как конкретные режимы.
- Значения -999 (slot) и -1 кодируются как i16 без утверждения о семантике «вне окна».
- Фикстура заголовка окна кодирует строку как `string` с varint-префиксом (по minecraft-data). Это отличается от NBT-строк u16, и тесты проверяют разницу.
- Rust не собирался и не запускался (нет cargo, crates.io не разрешён). Runtime и `horizon-protocol` не менялись.
- Декодеры в тестах собственные, независимые от Rust. Они проверяют байтовую раскладку, а не реальный обмен с сервером или клиентом.
- Не покрыто: close_window с серверной стороны в связке с реальным состоянием окна, предметы с data components (1.20.5+), другие типы окон, click-режимы с проверкой эффектов, реальный вход и реальный сервер.

## Файлы и гигиена
- Исходники runtime не менялись. Добавлены только артефакты в `docs/arena-team/inbox/A17/`.
- Ветка `arena/9582b5a5-starling`. main, arena-team, чужие ветки, PR, APK не трогались.
- Нет секретов и внешних серверов.

## NEXT
1. Диспетчер: проверить `T-0010-L05-P2.patch` (sha `2ead780f…0f49`) на состоянии A17+P1 и запустить тесты.
2. Полный L05 (`T-0010-L05`) не запускал: он ждёт L01-QA, L02, L02-R1, L05-P1 и L05-P2 по очереди зависимостей.
3. Жду назначения.
