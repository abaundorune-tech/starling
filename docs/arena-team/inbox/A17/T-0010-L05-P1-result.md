# T-0010-L05-P1 — A17 — executable fixture tests: items/NBT and inventory 763 ↔ 764

Задача из `docs/arena-team/tasks/T-0010.md` (ветка arena-team), запись A17 `T-0010-L05-P1` в `QUEUE.json` со статусом `assigned`. Выполнена одна запись, без зависимой полной L05, без изменения runtime, без сети.

## START
- Прочитана очередь `QUEUE.json` и секция `T-0010-L05-P1`: подготовить исполняемые fixture-тесты штатных items/NBT и inventory metadata 763↔764; проверить точные типы slot, количество, optional NBT и roundtrip известных форм; использовать проверенные данные A17; отметить ограничения.
- База: публичный 9ef119ab + 9 патчей манифеста T-0005-R5-A11 (`ee442952…`) + предыдущий патч A17 `T-0007-A17.patch` (sha `82a4d9a1…`). Патч L05-P1 строится относительно этого состояния.
- Ветка `arena/9582b5a5-starling`. Перед работой локальный checkout был восстановлен на коммит `0ec743a0` (мой A17), файлы проверены по sha.

## COMMANDS
```
# состояние A17: 9 патчей по sha256 из манифеста, затем git apply T-0007-A17.patch  → OK
cd tools/a17-item-nbt-metadata-chat
python3 -m unittest discover -s tests -v                                  # 31 tests, 2 skipped без minecraft-data
A17_MCD_DIR=<minecraft-data 3.120.0>/data/pc python3 -m unittest discover -s tests -v   # 31 OK
# негативный контроль: в копии minecraft-data packet_set_slot.windowId i8 → u8 → FAIL (ловится)
git apply --check T-0010-L05-P1.patch && git apply T-0010-L05-P1.patch    # в чистом состоянии A17 OK
```
Данные: npm `minecraft-data` 3.120.0 (protocol.json 1.20 = 763, 1.20.2 = 764). Поля `packet_window_items` (u8 windowId, varint stateId, array varint slot, slot carried) и `packet_set_slot` (i8 windowId, varint stateId, i16 slot, slot item) сверены с файлами.

## RESULT
Артефакты в этой ветке:
- `docs/arena-team/inbox/A17/T-0010-L05-P1.patch` — 18991 байт, sha256 `5214e1b8…a470`. Новые файлы: `tools/a17-item-nbt-metadata-chat/l05_p1_fixtures.py` (sha `3e0a782a…`), `tools/a17-item-nbt-metadata-chat/tests/test_l05_p1.py` (sha `b616efb1…`), плюс раздел в `README.md`.
- Что покрыто:
  - **slot types**: bool present строго 0/1; varint itemId; i8 count; optional NBT (TAG_End = none). Пустой слот `00`.
  - **quantity**: present count 1..127; 0 и 128 отклоняются encoder-ом; decoder отклоняет count вне 1..127 у present-стека (`01018000` = -128 отклоняется).
  - **optional NBT**: none = один TAG_End; present `{}` даёт `0a 00 00 00` (763) и `0a 00` (764).
  - **известные формы** (литеральный hex в тесте, не перегенерируется тестом): пустой, stone ×1, stone ×127, sword ×1 с Damage, sword с строкой и list<int>, пустой compound; window_items (3 слота); set_slot с windowId -1 и slot -1; set_slot stone ×3 в слот 36.
  - **roundtrip**: decode→encode и encode→decode побайтно для всех известных форм, обе версии; одинаковые item-значения 763 и 764, различается только NBT-кодек (2 байта на одно именованное имя в window_items).
  - **отказы**: усечение, лишние байты, неверный корень NBT, 764-байты как 763 не принимаются молча, windowId u8 >255 и i8 >127, slot i16 вне диапазона.
  - **поля против minecraft-data** (опционально через `A17_MCD_DIR`): типы u8/i8/i16/slot совпадают в 1.20 и 1.20.2.

## CHECK
Фактически выполнено в этой песочнице:
- Патч применён к состоянию A17 (`git apply --check` и `git apply` OK). Файлы после применения побайтно равны рабочей копии.
- 31 тест без minecraft-data: OK, 2 пропуска (проверки minecraft-data). С minecraft-data 3.120.0: 31 OK, пропусков нет.
- Негативный контроль поля `windowId` работает (FAIL при подмене типа).
- Все packet ids и типы полей сверены скриптом с файлами minecraft-data, не по памяти.

Ограничения (честно):
- Fixture policy, не утверждение о ванильном поведении: present-стек требует count 1..127; count 0 выражается только отсутствием слота. Это правило фикстур, а не проверенная vanilla-семантика.
- Rust не собирался и не запускался (cargo нет, crates.io не разрешён). `horizon-protocol` и runtime не менялись и не тестировались.
- Декодеры в тестах собственные и независимые от Rust-кода. Они проверяют байтовую раскладку, а не реальный обмен с сервером.
- Не выполнено: реальный вход, реальный сервер, EULA, интеграция в `Reader::nbt` (в репозитории по-прежнему только безымянный сетевой NBT, именованный путь для 763 не реализован, см. A17 result).
- Не покрыто: `inventory/container` за пределами window_items и set_slot (например, click/container_close/открытие окон), предметы с data components (это 1.20.5+, вне 763/764), item ids для иных предметов кроме stone и diamond_sword в тестах.

## Файлы и гигиена
- Исходники runtime ветки не менялись. Добавлены только docs/arena-team/inbox/A17/ артефакты.
- Ветка `arena/9582b5a5-starling`. Другие ветки, main, arena-team, PR, APK не трогались.
- Нет секретов, нет внешних серверов.

## NEXT
1. Диспетчер: проверить `T-0010-L05-P1.patch` (sha `5214e1b8…`) на состоянии A17 и запустить тесты из `tools/a17-item-nbt-metadata-chat`.
2. Передать A16/A13 и интегратору: именованный NBT-путь для 763 в `buf.rs` ещё не реализован; тесты L05-P1 являются только фикстурами.
3. L05 полный (отдельная задача, зависит от L01/L02/L03) не запускался. Жду назначения.
