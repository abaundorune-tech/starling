# T-0005 — этап A7: переносимый модуль выбора/согласования версии (база Preview39 `9ef119a`)

Проверяемая база: `preview-quarry-java-versions` @
`9ef119ab186bf094f4e661768e569f784aabb565` (клон `--depth 1` с github.com). Дизайн-база ветки
`starling` (`65af189`) — только для контекста; патч этого этапа к ней **не** применим (см. цикл 4).

Артефакты здесь: `T-0005-result.md` (этот файл) и изолированный патч `T-0005-A7.patch`
(5 файлов, 7 хунков, +841/−4, 43 518 байт, 906 строк,
sha256 `a0e7fd0d43912c6e5a3adee7036c81ece14ec1526b8a556bf3446db6c4dc1a34`).

Реальные исходники ветки не менялись: работа велась во временном клоне
(`/tmp/a7-t0005/base` + worktree `work`/`check`). Здесь опубликованы только эти два файла.
Ни lang-строк, ни UI-разметки в патче нет (0 файлов с `lang`/`assets` в пути) — их делает A10.
Preview41 не откатывалась, PR/APK не делались.

---

## Цикл 1 — архив: целостность и что в нём

```
[START A7 / T-0005] Приступаю! Цель: восстановить из публичного архива переносимую часть выбора
согласования версии и сверить её с новой структурой horizon-*, не применив вслепую ни одного хунка.
[COMMANDS] git clone --depth 1 --branch preview-quarry-java-versions → /tmp/a7-t0005/base
(git rev-parse HEAD = 9ef119a…); sha256sum -c tools/starling-092/preview-java-versions/patches.sha256
и …/preview-java-264/patches.sha256; git apply --check -p1 на 11-java-versions.patch; чтение
README.md, fetch.py, run_local.py и всех 63 хунков патча 11 (плюс 12-visual и 10-26.4).
[RESULT] Целостность подтверждена: 11-java-versions.patch = 54d9df26…f5770 (163 408 Б),
12-visual-registry-compat.patch = 2da5cf6d…3d83a (20 261 Б), 10-java-26-4.patch =
da139918…70779 (138 045 Б) — все OK. Слепо применить нельзя, и не нужно: патч 11 говорит с
crates/sunrise-* (25 файлов, 63 хунка), которых в базе нет — `git apply --check` падает на первом
же файле (THIRD_PARTY_NOTICES.md:1184, sunrise-client/…: No such file or directory).
Восстанавливается смысл, а не строки: java_versions()/selected_java_version()/set_java_version()
(список из 6 релизов + файл предпочтений `serverJavaProtocol`), Screen::JavaVersion с 3 lang-ключами,
joinable-гейт в ping_all, и трансляция (java_older::Version::from_protocol → incoming(...) →
QueuedWriter::new_older).
[CHECK] Хеш-листы совпадают с файлами; список файлов патча сверен с деревом базы: `crates/sunrise-*` в нём отсутствуют,
их эквиваленты в `horizon-*` есть — цикл 2.
[NEXT] Покфайловая сверка архива с новой структурой и решение, что именно additive-патч обязан вернуть.
```

## Цикл 2 — сверка архивных патчей с новой структурой

База знает **14** протоколов: 777 (Current, 26.3) … 764 (1.20.2), один протокол на вариант,
в порядке `ALL` (newest-first) — `ServerVersion::ALL` (`crates/horizon-protocol/src/adapter.rs:83-115`,
`adapter/v*_*.rs:6`). Архивное меню предлагало **6**: `778 "26.4"`, `777 "26.3"`, `776 "26.2"`,
`775 "26.1–26.1.2"`, `774 "1.21.11"`, `773 "1.21.9–1.21.10"` — то есть расход в обе стороны:
1 релиз предлагается без перевода (778) и 9 переводимых протоколов (764…772) архив не показывал.
Эти числа считаются скриптом из файлов, не по памяти (цикл 4).

| Архив | Что делал | Состояние на 9ef119a | Решение этапа |
| --- | --- | --- | --- |
| `sunrise-client/src/net.rs`: `java_versions()` | список релизов для выбора (6, хардкод) | нет ничего: выбор только авто-пинг (`net.rs:1035 older_server`) | **восстановлено**: `version_select::known()`/`advertised()`, выводятся из `ServerVersion::ALL`, второй таблицы нет |
| `sunrise-client/src/net.rs`: `selected_java_version()` / `set_java_version()` | чтение/запись выбора в файл предпочтений (`serverJavaProtocol`, бета-флаг `serverJava26_4Beta`) | аналога `ui_theme::preference` для этого на базе нет; Android-канал — строки `NAME=value` в `horizon-args.txt` | **восстановлено выборочно**: чтение через `HORIZON_SERVER_VERSION`; запись из меню = A10/лаунчер (отдельный шаг) |
| `sunrise-client/src/multiplayer.rs`: `Screen::JavaVersion`, `JAVA_VERSION_BUTTON`, `java_label`, пагинация | UI-меню выбора | отсутствует | **не восстанавливается здесь** (UI и строки — A10); модуль отдаёт ему `advertised()` |
| `sunrise-client/src/multiplayer.rs`: `joinable` в `ping_all` | показ «можно войти» | `older_servers_enabled() && from_protocol(...)` (`multiplayer.rs:318-325`) | **восстановлено**: то же выражение + `Decision::covers(protocol)`, список и вход читают одно правило |
| `sunrise-protocol/src/java_older/*` (11 новых файлов: `java_older.rs`, `v26_2.rs`, `v26_2_ids.rs`, `layout.rs`, …) | таблицы перевода 773…776 | в базе есть `adapter/{v26_2,v26_1_2,v1_21_*_ids,…}.rs` — 33 файла на 764…777, сверх архивного диапазона | **не переносится**: новая структура замещает; вопрос только в доказательствах на реальных серверах |
| `net.rs`: `older.incoming(state, id, payload, auth)` в login/configure/play | перенумерация входящих | `adapter::Session::clientbound/serverbound` (`adapter/session.rs`) + `Connection::adapt` (`net.rs:1125`) | **уже есть** в другой форме |
| `sunrise-sim/src/raw_payloads/queued_writer.rs` (8 хунков), `QueuedWriter::new_older` | перевод исходящих, stateful-режим | `net/queued_writer.rs:7,91,207,482` — `version: ServerVersion`, отдельная ветка не-Current, `server_version()` | **уже есть** |
| `net.rs`: `v.synthetic_registry()` на FinishConfiguration | синтетические реестры для старых серверов | нет аналога (`adapter/legacy.rs` — другое: имена реестров в pre-component NBT) | **остаток архива**: требуется решение, см. «Дальнейшая работа» |
| `net.rs`: `SelectKnownPacks(p.packs.clear())` для older | не выбирать паки у старого сервера | `net/known_packs.rs:11-14` фильтрует к `CORE_PACK` с точной версией → для старого сервера выбор пуст | **эквивалент достигнут другим путём** (строже), изменений не требует |
| `net.rs`: гейт TRANSFER при `older`/`java_26_4` | не следовать перенаправлению | `net.rs:1435,1692` обрабатывают Transfer без учёта версии (переподключение снова согласуется) | **открытый вопрос** — нужен реальный сервер, гадать не стал |
| `sunrise-protocol/examples/local_older_login.rs` | стенд локального логина | есть `crates/horizon-protocol/examples/probe.rs` с `--server-protocol 772` (target `protocol_probe`) и поддержкой `adapt()` | **не дублируется**: harness = `probe` + `run_local.py` |
| `lang/en_us.json`, `lang/ru_ru.json`, `THIRD_PARTY_NOTICES.md`, `packaging/android/build_apk.py` | 3 строки меню, лицензии, сборка APK | пути этой генерации другие; APK на этапе не публикуем | **вне этапа** (A10 / владелец) |
| патч 12: `visual_registry_compat.rs` + `examples/local_visual_session.rs` | legacy visual registries | это и есть сам коммит базы: `9ef119a "Preview 39: translate legacy visual registries for Java server compatibility"` + `adapter/legacy.rs` | **подтверждено: уже в базе** |
| патч 26.4: `java_26_4/*`, `chunk/v26_4/*`, feature `protocol-778-dev`, `tools/generate_26_4_*.py` | бета 26.4 (778) | в `crates/` **0** упоминаний `java_26_4`/`v26_4`/`protocol-778`; `from_protocol(778) → None` | **26.4 не поддерживается**; модуль отказывает явно, обещание архивного README не повторяем |

## Цикл 3 — что именно восстановлено (additive, 1 новый модуль + 3 строки wiring)

Новый файл `crates/horizon-client/src/net/version_select.rs` (482 строки, из них 9 `#[test]`):

* `Decision { Auto, Native, Pin(ServerVersion), Refused(Refusal) }` + `pinned()` + `covers(protocol)`
  — единственное место, где «выбранный релиз» превращается в действие;
* `classify(text)` — чистая функция: имя релиза или номер протокола, `native|current|off|none`,
  `auto`, регистр и пробелы не значимы, пояснение в скобках (`26.4 (beta)`) не мешает;
* `known()`/`advertised()` — оба выведены из `ServerVersion::ALL`, ничего не хардкодится;
* реестры данных: `RELEASES` (13 групп релизов ↔ 13 протоколов, включая братьев одного протокола:
  `26.1/26.1.1/26.1.2`, `1.21.9/1.21.10`, `1.20.5/1.20.6`, `1.20.3/1.20.4`, `1.21.2/1.21.3`,
  `1.21/1.21.1`, `1.21.7/1.21.8`), `UNSUPPORTED = [("26.4", 778)]`, `TESTED = []`;
* `selection()` — без логов (для списка серверов, вызывается на каждую запись),
  `selected()` — с логом (для входа), `report()` — отдельно, чтобы формулировку отказа можно было
  проверить без окружения.

Правила, которые в архиве были, а в базе их не стало:

1. **Явный выбор ≠ авто-согласование.** `HORIZON_SERVER_VERSION=26.2` (`net.rs:1040-1045`) включает
   перевод без `HORIZON_OLDER_SERVERS=1` и **без второго ping-соединения** — это закрывает гонку и
   лишние ~5 с из T-0004 G3 для случая, когда пользователь сказал правду. `HORIZON_OLDER_SERVERS`
   сохраняет смысл гейта авто-режима; при отказе (`Refused`) поведение остаётся сегодняшним.
2. **Список и вход согласованы.** `multiplayer.rs:326-331` добавляет `…covers(number)` в то же
   `joinable`-выражение, поэтому пин не может сделать сервер «joinable» в списке и-refused на входе
   (симметрия, которую T-0004 G6 нашёл верной, сохранена).
3. **26.4 не рекламируется.** Имя и число (`26.4`, `778`, `java 26.4`) дают
   `Refusal::Unsupported { name: "26.4", protocol: 778 }` → `log::error!` «this build has no Java 26.4
   translation (protocol 778), so it cannot be selected», а не молчаливый fallback и не «не распознано».
   `TESTED = []` означает, что `advertised()` пуст: меню (A10) не должно показывать ни один старый
   релиз, пока доказательства (login, чанки, подтверждённое движение) на ванильном сервере не
   пересняты на этой базе. Архивное доказательство 773…777
   относится к старому дереву — я его за своё не выдаю.
4. **Никаких новых обещаний в доках.** `docs/native-client.md` получает абзац про
   `HORIZON_SERVER_VERSION` с явной формулировкой «Java 26.4 (protocol 778) — this build does not
   support» и «recognizing a protocol is not a proof».

Инварианты, закреплённые тестами в модуле (9): таблица целиком выбирается и по имени, и по числу;
братья одного протокола дают один и тот же перевод; `RELEASES` покрывает ровно таблицу без Current и
содержит `name()` каждого варианта; 26.4/778 refused и не входит ни в `advertised()`, ни в таблицу;
`763/779/1.7.10/26.2.0/latest/26` refused как unknown; `native|auto|26.3|777` ничего не пинят;
`covers` истинно только для выбранного протокола; `advertised() == TESTED` и не содержит 778;
формулировки лога.

## Цикл 4 — проверки без Rust-тулчейна

Новый файл `tools/starling-092/preview-java-versions/reconcile_version_select.py` (324 строки) —
воспроизводимый сверщик, который идёт в патче вместе с модулем:

```
[COMMANDS] python3 tools/starling-092/preview-java-versions/reconcile_version_select.py   # в worktree с патчем
[RESULT] table: 14 вариантов, Current = (777, "26.3"), протоколы ровно 764..777, ALL newest-first,
778 не имеет варианта · archive: 3 checksum OK, список архива найден (6), «без перевода
предлагался только 778» OK, «архив уже таблицы» OK (омитает 764..772), README про 26.4 найден ·
module: ENV, 4 NATIVE_WORDS, UNSUPPORTED=[('26.4', 778)], 13 групп RELEASES, TESTED=0; все 9 имён
тестов на месте; «нет номеров протоколов в логике»; зеркало classify совпадает со всеми
57 ожиданиями; 26.4 refused по имени и по числу · harness: java/jar/manifest/cargo — absent →
BLOCKED. **46 проверок ok, 0 FAIL, RESULT: ok**
```

Мутации (проверка, что сверщик не «зелёный всегда») — каждая в отдельной копии, затем откат:

| Мутация | Реакция |
| --- | --- |
| `TESTED = [778]` | FAIL «nothing is claimed proven by mistake» |
| убрать `1.21.9` из группы | FAIL «the mirror agrees with all 57 expectations» |
| убрать группу `V1_20_2` | FAIL «RELEASES holds what it declares» + «the release list covers…» |
| вписать `778` прямо в `classify` | FAIL «no protocol number in the decision logic» |
| переименовать Rust-тест | FAIL «test a_release_with_no_translation_is_refused» |
| в архивном патче `778`→`779` | FAIL checksum + «only 26.4 was offered without a translation» |

После отката — снова `RESULT: ok` (6/6 поймано).

Прочее:

* `git apply --check -p1 T-0005-A7.patch` на чистом worktree `9ef119a` — ok; после применения все
  5 файлов побайтово совпадают с рабочим деревом (`cmp`), а сверщик внутри применённого дерева даёт
  `RESULT: ok` — то есть патч приносит и модуль, и его проверку;
* tree-sitter-rust: 0 ERROR-узлов в `version_select.rs`, `net.rs`, `multiplayer.rs`; строк > 100
  колонок в добавленном коде нет;
* к дизайн-базе `65af189` патч **не** применяется (`crates/horizon-client/src/net.rs:17` — другой
  контекст), что и ожидалось: цель — база совместимости Preview39;
* трогать не стал: `adapter.rs` (патч T-0004 живёт отдельно), `layout_26_2::set_enabled`,
  серверную половину (`accept_older_clients`, `lan/conn.rs`), lang-файлы, packaging.

## Чего я не делал и почему (блоке́ры)

* `cargo test -p horizon-client` / `clippy` / `fmt` **не запускались**: нет `rustc`/`cargo`,
  `static.rust-lang.org` и `index.crates.io` закрыты политикой egress песочницы. Обход не делал.
  Следовательно: компиляция, borrow-check и прогон 9 тестов — на A8/стенде; `cargo fmt` может
  сдвинуть переносы строк (ручные переносы сделаны ≤100 колонок, но это не гарантированно
  канонический rustfmt).
* Реального сервера нет: `fetch.py` качает с `piston-meta/piston-data.mojang.com` (вне egress),
  `run_local.py` требует `jdk25/bin/java` и `<версия>/server.jar` — ни того, ни другого в песочнице.
  Поэтому `TESTED` пуст и ни один релиз не объявлен совместным: это честный блок proof-этапа, а не
  решение «не нужно».
* Персистентный выбор (файл предпочтений/Android `horizon-args.txt`) не добавлял: это лаунчер/UI,
  а архивный механизм (`ui_theme::preference`) в этой базе не имеет аналога — нужное решение
  владельца, а не моя догадка.

## Дальнейшая работа (конкретно, по порядку)

Для обычной совместимости (764…776):

1. A8 применяет патч и гоняет `cargo test -p horizon-client version_select` + `clippy` + `fmt`.
2. Стенд с JDK 25 и ванильными jar: `python3 …/fetch.py 1.20.2 1.20.6 1.21.1 1.21.3 1.21.4 1.21.5
   1.21.6 1.21.8 1.21.11 26.1.2 26.2`, затем на каждый релиз
   `python3 …/run_local.py <версия> cargo run -p horizon-protocol --example protocol_probe --
   127.0.0.1:@PORT@ 6` с `--server-protocol`/`HORIZON_SERVER_VERSION`; только после этого релиз
   получает право быть в `TESTED` (и, соответственно, в `advertised()` для меню A10).
3. Два открытых вопроса из архива, где у новой базы нет аналога: синтетические реестры для серверов,
   которые их не присылают (архивный `v.synthetic_registry()`), и поведение при TRANSFER на
   не-родном протоколе. Нужен прогон, а не правка на глаз.
4. Если владелец хочет запись выбора, а не только чтение: решение «файл предпочтений vs
   `horizon-args.txt`» → A10 делает меню поверх `advertised()` (3 строки: title/selected/beta —
   его зона).

Для 26.4 (778) — только после того, как пункты 1–2 закроют обычную совместимость:

1. Данные: отчёты пакетов/реестров 26.4 → прогнать `tools/generate_packet_id_adapter.py` и
   `tools/generate_registry_id_adapter.py` (архив для этого нёс `tools/generate_26_4_block_states.py`
   и `generate_26_4_registry_ids.py`, ~245 КБ диффа таблиц в `10-java-26-4.patch`).
2. Код: `ServerVersion::V26_4` + `adapter/v26_4.rs`/`v26_4_ids.rs`, чанк-перевод
   (`chunk/v26_4/*`), layout-гейт по образцу `layout_26_2`, handshake-протокол 778. Порядок `at_most`
   для нового варианта уже безопасен после патча T-0004 (он сравнивает номера протоколов, а не
   позиции массива) — вставка 778 переставляет шаги перевода корректно.
3. Гейт: держать за явным opt-in (archived `protocol-778-dev` / env) и **не** показывать в
   `advertised()`; в `UNSUPPORTED` запись удаляется только тем же коммитом, который добавляет
   вариант, иначе падает тест `a_release_with_no_translation_is_refused`.
4. Proof: тот же loopback-контур `run_local.py 26.4 …` + `TESTED.push(778)` только после зелёного
   прогона; после этого — правки README/build-notes (архивный README обещал 26.4 в меню; на этой
   базе этого нет).

## Итог

```
agent: A7
task: T-0005 (переносимый модуль выбора/согласования версии, база Preview39 9ef119a)
state: review
summary: из публичного архива (11-java-versions.patch, 10-java-26-4.patch, 12-visual-registry-compat.patch —
  sha256 сверены) восстановлена переносимая часть выбора релиза: новый модуль
  crates/horizon-client/src/net/version_select.rs (482 строк, 9 тестов) с единственной таблицей
  источника (ServerVersion::ALL), реестром братьев одного протокола (13 групп), явным отказом для
  26.4/778 и списком advertised, пустым пока релизы не перепроверены на ванильном сервере этой
  базой; аддитивный wiring на 2 места (net.rs:1040-1045 — пин вместо второго ping,
  multiplayer.rs:326-331 — joinable через тот же Decision::covers) плюс абзац в
  docs/native-client.md и воспроизводимый сверщик
  tools/starling-092/preview-java-versions/reconcile_version_select.py (46 проверок, зеркало
  classify на 57 ожиданиях, 6 мутаций пойманы)
patch: T-0005-A7.patch — 5 файлов, 7 хунков, +841/−4, 43 518 Б, sha256
  a0e7fd0d43912c6e5a3adee7036c81ece14ec1526b8a556bf3446db6c4dc1a34; git apply --check и побайтовый
  roundtrip на чистом 9ef119ab186bf094f4e661768e569f784aabb565; к дизайн-базе 65af189 не применим;
  lang/UI/assets не тронуты (0 файлов)
tests: cargo test/clippy/fmt НЕ запускались — rustc/cargo нет, static.rust-lang.org и index.crates.io
  закрыты политикой egress (обход не делал); локальные ванильные сервера не поднимались — fetch.py
  требует piston-meta/piston-data.mojang.com (вне egress), run_local.py требует jdk25/bin/java и
  server.jar (оба отсутствуют). Доказательства этапа: 46 ok-проверок сверщика, 57/57 совпадений
  зеркала, 6/6 пойманных мутаций, 0 ERROR-узлов tree-sitter-rust, apply --check + cmp roundtrip
blocker: только запуск cargo и наличие ванильных jar/JDK на стенде; содержательного блокера этапа нет
  — обычная совместность восстановлена механизмом, а не обещанием: advertised() пуст до proofs
next: A8 — применить T-0005-A7.patch, cargo test -p horizon-client version_select + clippy + fmt;
  владелец — подтвердить, что явный пин имеет силу без HORIZON_OLDER_SERVERS и что имя переменной
  HORIZON_SERVER_VERSION остаётся (архив писал в файл предпочтений); A11/A12 — прогнать
  run_local.py+protocol_probe по релизам 764…776 и наполнить TESTED; 26.4 — отдельным этапом по
  списку выше, до этого в меню и README не упоминается
```
