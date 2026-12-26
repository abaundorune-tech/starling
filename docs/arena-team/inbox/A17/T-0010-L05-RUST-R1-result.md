# T-0010-L05-RUST-R1 — A17 — correction of the L05-RUST test expectations

Задача: запись A17 `T-0010-L05-RUST-R1` (состояние `assigned`). Раздел `T-0010.md` (arena-team, `FETCH_HEAD`) задаёт узкую коррекцию поверх патча `T-0010-L05-RUST` (sha256 `bcdcb4bf…`, blob `dd78c53e…`): исправить только падающий тест, добавить позитивные и негативные фикстуры для границ count, сверить parity, без runtime, auth, пакетов, UI и публичного сервера.

## START
- Очередь (`QUEUE.json`, arena-team) прочитана: `T-0010-L05-RUST-R1` assigned, описание совпадает с разделом задачи.
- Ошибка моего предыдущего отчёта: в `unknown_forms_are_refused` было `01010100` как «count 0». Но `01 01 01 00` = present 1, id 1, **count 1**, NBT end → валидный слот. Это моя ошибка, не замечена при написании. Исправлено здесь.
- Состояние ветки: локальная ветка на момент начала указывала на `65af189` (база), хотя origin содержит `a8f6aa3`. Незакоммиченные файлы inbox побайтно совпали с origin. Ветка переставлена на `a8f6aa3` через `git reset --mixed` (рабочая копия не менялась, потерь нет).
- Scratch-каталоги `/tmp/a17` отсутствовали. Дерево `tools/a17-item-nbt-metadata-chat` (вне git) восстановлено из коммитов inbox: `T-0010-L05.patch` (sha256 `5d5d2f91…`) → `l05_candidate.py`; `T-0010-L05-RUST.patch` (sha256 `bcdcb4bf…`) → `rust/l05_rust/*`, `parity_expected.py`. Оба sha совпали с очередью.

## COMMANDS
```
# база: L05 + RUST (восстановлена из inbox, см. выше)
git apply -p1 --include=... T-0010-L05.patch ; git apply -p1 --include=... T-0010-L05-RUST.patch
python3 parity_expected.py | cmp - rust/l05_rust/parity_expected.txt        # PARITY_UNCHANGED_OK
# правка lib.rs: тест unknown_forms_are_refused count 0 → 01010000; новый тест count_boundaries_are_explicit
/tmp/a17/tsenv/bin/python rs_parse.py rust/l05_rust/src/lib.rs               # parse errors: 0
# патч
diff -ruN r1base r1work > T-0010-L05-RUST-R1.patch
git apply --check -p1 T-0010-L05-RUST-R1.patch && git apply -p1 T-0010-L05-RUST-R1.patch   # R1_APPLY_OK_AND_IDENTICAL
```

## RESULT
Артефакты (в patch, только один файл):
- `tools/a17-item-nbt-metadata-chat/rust/l05_rust/src/lib.rs` — два изменения:
  1. В `unknown_forms_are_refused` литерал count 0 заменён: `01010100` → `01010000` (present 01, id 01, count 00, без NBT). Это единственное исправление падающего теста.
  2. Новый тест `count_boundaries_are_explicit`:
     - count 0 (`01010000`): отказ;
     - count 1 (`01010100`): принят, `count == 1`, `id == 1`;
     - count 127 (`01017f00`): принят, `count == 127` (максимум);
     - count 128 (`01018000`, i8 = -128): отказ (выше максимума).
- Патч `T-0010-L05-RUST-R1.patch`: 2111 байт, sha256 `6e379961574c0dac…`.

## CHECK
Фактически выполнено:
- Патч применяется на восстановленную базу L05+RUST (`--check` и apply OK), результат побайтно совпадает с рабочей копией lib.rs.
- Parity-эталон `parity_expected.txt` регенерируется побайтно (не менялся: R1 не трогает канонические кейсы).
- tree-sitter-rust разбирает lib.rs без ошибок (только синтаксис).
- Проверено вручную, что каждый литерал соответствует своему комментарию (байты: present, id, count, NBT-end).

**Не выполнено:**
- **Компиляция и запуск cargo test не выполнялись** (нет rustc/cargo в этой песочнице). Результат 5/5 из очереди я не могу подтвердить сам: диспетчер сообщает, что он компилировал исходный патч (4 из 5, один падающий тест), и после исправления 5/5. Эти числа — из очереди, не мой результат.
- Тесты R1 не выполнялись. Корректность литералов проверена только вручную.
- Python-тесты L05 в этой ветке не перезапускались: R1 не трогает Python.

## ОГРАНИЧЕНИЯ
- Патч меняет только тестовый код и не трогает runtime, auth, packets, UI, публичный сервер.
- Uncompiled Rust по-прежнему: статус из T-0010-L05-RUST сохраняется, пока нет подтверждённой компиляции.

## NEXT
1. Подтвердить `cargo test` в среде с rustc (crate `l05_rust`, 6 тестов после R1).
2. Жду назначения.
