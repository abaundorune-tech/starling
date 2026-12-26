# T-0010-L05-RUST — A17 — uncompiled Rust port of the L05 Python reference

Задача: запись A17 `T-0010-L05-RUST` из QUEUE.json (состояние `assigned`, depends_on T-0010-L05). Критерии приёмки в `T-0010.md` для этой записи отсутствуют (раздела нет в коммите arena-team 8ad6348a). По ответу пользователя выбран вариант **uncompiled Rust-порт**: самодостаточный модуль, без правок runtime, с явной маркировкой uncompiled и с Python↔Rust parity-фикстурами.

## START
- Очередь прочитана. Зависимость L05 в очереди `received`, в отчёте L05 указано «Partial, Python reference». Порт опирается на этот Python-референс (`l05_candidate.py`, патч L05 sha `5d5d2f91…e8ac`).
- Среда: rustc и cargo отсутствуют (`~/.cargo/bin` нет, crates.io недоступен). Компиляция невозможна.

## COMMANDS
```
# база: A17 + P1 + P2 + L05 (цепочка проверена ранее)
git apply --check -p1 T-0010-L05-RUST.patch && git apply -p1 T-0010-L05-RUST.patch   # OK на чистой копии
python3 parity_expected.py | cmp - rust/l05_rust/parity_expected.txt                   # OK (эталон воспроизводится)
python3 -m unittest discover -s tests                                                 # OK (skipped=5)
A17_MCD_DIR=<minecraft-data 3.120.0>/data/pc python3 -m unittest discover -s tests    # OK
# разбор Rust (tree-sitter-rust, venv, только синтаксис)
python rs_parse.py rust/l05_rust/src/lib.rs                                           # parse errors: 0
```

## RESULT
Артефакты (в patch):
- `tools/a17-item-nbt-metadata-chat/rust/l05_rust/src/lib.rs` (~920 строк, std only, без зависимостей). Содержит: byte reader (varint ≤ 5 байт), NBT (byte/int/string/list/compound, root 763 с пустым u16-именем, 764 без имени, дубликаты и неизвестные теги отвергаются), slot (count 1..127), window_click / window_items / open_window / close_window / chat (с собственным строгим JSON-валидатором для текстового компонента), metadata (serializers 0, 1, 7, 16), таблица packet id 763/764, source anchors, canonical JSON (сериализация, совпадающая с Python `json.dumps` sort_keys/ensure_ascii=False).
- `tools/a17-item-nbt-metadata-chat/rust/l05_rust/Cargo.toml` — отдельный crate с пустым `[workspace]`, не член workspace Starling.
- `tools/a17-item-nbt-metadata-chat/rust/l05_rust/parity_expected.txt` + `parity_expected.py` — эталон из Python для 12 литеральных кейсов (window_items, window_click A/C, open_window, close_window, metadata, system_chat; 763 и 764).
- Тест `parity_with_python_reference` в lib.rs требует побайтного совпадения канонического вывода Rust с эталоном; также 4 теста (metadata 763↔764 canonical equality, точные поля click, отказы, таблица packet id) — 5 тестов всего.
- README — раздел T-0010-L05-RUST.
- Размеры: патч 40810 байт, sha256 `bcdcb4bfb67a5d37…`; lib.rs sha256 `6c13e7ea0b6fee9c…`.

## CHECK
Фактически выполнено:
- Патч применён на чистую копию A17+P1+P2+L05 (`--check` и apply OK).
- Python-эталон регенерируется побайтно; 66 Python-тестов OK (с minecraft-data и без).
- tree-sitter-rust разбирает lib.rs без ошибок.
- Ручная вычитка на типы и заимствования (borrow на `take`, match-ветки, `loop` без break, `collect` в BTreeMap, `include_str!` пути).

**Не выполнено:**
- **Компиляция не выполнялась** (нет rustc/cargo). `cargo test` не запускался; ни один Rust-тест не проходил.
- Parity-тест не запущен; совпадение с эталоном доказано только ручным разбором, не исполнением.
- Parse-проверка не проверяет типы и заимствования; компиляция может выявить ошибки.

## ОГРАНИЧЕНИЯ
- Uncompiled: статус явно указан в шапке lib.rs, в README и в патче.
- Отличие от Python: JSON-валидатор строгий (нет NaN/Infinity, нет проверки больших чисел), как и оговорено в коде.
- Не покрыто: data components (1.20.5+), реальные серверные окна, live packets, клиент, Android. Никаких заявлений о реальном сервере или Android нет.
- Runtime (horizon-protocol и другие crates) не менялся; порт не подключён ни к одному модулю.

## NEXT
1. Проверить `cargo test` в среде с rustc (crate `l05_rust`, 5 тестов) и сверить parity.
2. Если компиляция выявит ошибки, исправить отдельной записью.
3. Жду назначения.
