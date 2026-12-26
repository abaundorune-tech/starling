# T-0006-A7 — ядро: resolver / state / persistence, безопасный tempfile и чистые state-invariants

Задача: `docs/arena-team/tasks/T-0006.md` (план, строка A7), ветка `arena-team`.
Патч: `docs/arena-team/inbox/A7/T-0006-A7.patch` — один, полностью заменяющий R5.
Формат: `START` / `COMMANDS` / `RESULT` / `CHECK` / `NEXT`.

## START

Что было принято по T-0005-R5-A7 и что нет.

- **Принято:** находка про кресло. `VersionSelect::is_default` отвечал «файл не нужен» по одному лишь
  `CHOSEN`, поэтому на ходе гостя (`first_player() == false`, а `CHOSEN` при этом помнит выбор P1)
  `Extras::save` записывал чужой `horizon-extras.txt` с чужой строкой `serverVersion:`. Теперь
  `chosen().is_none() || !first_player()` — по образцу `horizon-discord/src/lib.rs:148`.
- **Не принято (исправлено в этом патче):** сам тест холодного старта. В R5 было
  `let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(&dir);` на имени
  `horizon-version-select-cold-{pid}`. Это «занять путь», а не «создать свой»: имя предсказуемо,
  оставшаяся от прошлого запуска директория присваивается, а `remove_dir_all` выносит всё, что в ней
  лежит, включая написанное не тестом.
- **Главное:** R5 не требовался. T-0006-A7 строится поверх согласованной базы и содержит всё нужное из
  R5 (сид-правило, холодный тест, гейты в reconciler) заново; применять R5 перед ним не нужно, а
  вместе два патча не накладываются (проверено: конфликты в `version_select.rs:329` и
  `reconcile_version_select.py:368`) — T-0006-A7 их заменяет.

База (не «моя ветка», а согласованный интеграционный срез): `9ef119ab186bf094f4e661768e569f784aabb565`
+ девять артефактов из манифеста A11 в его порядке — A7 R1 `12b6bd50…`, A7 R2 `930755f2…`,
A7 R3 `6b2d2752…`, A7 R4 `10118dd9…`, A8 R2 `57e120a9…`, A9 R3 `58538f22…`, A10 R1 `9c516034…`,
A10 R4 `8bfb00c6…`, A11 R1 `a6363963…` (sha256 сверены по манифесту, все девять легли без
конфликтов). Дерево этой базы — `ee442952ba746a7bd39f728e2ab2bd32f1b4d8cb`, ровно то значение,
которое называет манифест A11; затронутых путей — 20. Приватный интеграционный патч Preview41 не
откатывался (в базе его нет, и мой патч к нему не прикасается); статус APK/26.4 нигде не утверждается.

## COMMANDS

```bash
# работа велась в отдельном дереве, чтобы не трогать опубликованную ветку
git worktree add --detach /tmp/a7-t0006/tree 9ef119a
for p in T-0005-R1-A7 T-0005-R2-A7 T-0005-R3-A7 T-0005-R4-A7 \
         T-0005-R2-A8 T-0005-R3-A9 T-0005-R1-A10 T-0005-R4-A10 T-0005-R1-A11; do
  git apply /tmp/a7-t0006/in/$p.patch; done      # сверены по sha256, все девять легли
git rev-parse HEAD^{tree}                        # ee442952ba74… == дерево из манифеста A11

python3 tools/starling-092/preview-java-versions/reconcile_version_select.py
#   states: 22 гейта, restart: 36; всего 296 ok, 0 failures, RESULT: ok

python3 /tmp/a7-t0006/t0006.py restart           # 6 сессий = отдельных OS-процессов
python3 /tmp/a7-t0006/t0006.py tempfile          # R5-форма папки против новой формы
python3 /tmp/a7-t0006/mutate.py                  # 15 мутантов на новые гейты, 0 выжили

# доказательство, что опубликованный патч = то, на чём всё проверялось
git worktree add --detach /tmp/a7-t0006/proof 9ef119a
… те же девять патчей …; git apply docs/arena-team/inbox/A7/T-0006-A7.patch
git -C /tmp/a7-t0006/proof add -A && git -C /tmp/a7-t0006/proof commit -qm proof
git -C /tmp/a7-t0006/proof rev-parse HEAD^{tree}   # 0b73f79d6ea8… == дерево тестового дерева

# независимость от соседних артефактов
git worktree add --detach /tmp/a7-t0006/a7only 9ef119a
… только мои R1–R4 …; git apply docs/arena-team/inbox/A7/T-0006-A7.patch
python3 tools/starling-092/preview-java-versions/reconcile_version_select.py   # 6 absent, 0 fail
```
`cargo`, `rustc`, `clippy`, `fmt` здесь не запускались: в песочнице их нет, и crates.io недоступен.
Компиляцию и `cargo test` прогоняет стойка диспетчера; ниже написано ровно то, что проверено здесь.

## RESULT

Изменено два файла — только те, что разрешает слот:

| файл | было | стало |
| --- | --- | --- |
| `crates/horizon-client/src/net/version_select.rs` | 1656 строк, 30 `#[test]` | 1892 строки, 35 `#[test]` |
| `tools/starling-092/preview-java-versions/reconcile_version_select.py` | 1151 строка | 1491 строка |

`git diff` патча: 10 хунков, +583/−7, других файлов нет; sha256 `497066a02d6b3b19…`.

Пять добавленных тестов, все в `mod tests` этого же модуля:

- `the_line_in_the_file_outlives_the_process` — холодный старт, переписан из R5 на самосозданную папку;
- `an_unusable_request_is_refused_and_destroys_nothing` — инвариант 2;
- `the_states_walk_in_order_and_reset_is_the_only_way_out` — инвариант 4;
- `a_negotiation_refused_leaves_the_intention_standing` — инвариант 3;
- `a_guests_turn_keeps_no_line_and_needs_no_file` — сид-правило.

Публичный API модуля не изменился ни на имя
(список `pub fn / pub const / pub static / pub enum / pub struct` и варианты перечислений совпадают с
базой), ни на сигнатуру; `multiplayer.rs`, `entry.rs`, id заголовков, `Outcome`, API страницы — не
тронуты, как и требует план. 26.4 осталась там же, где была: в `UNSUPPORTED = [("26.4", 778)]`, не в
`RELEASES` и не в `TESTED: [i32; 0]`.

**1. Безопасный tempfile (то, из-за чего вернули R5).** Тест сам создаёт свою папку и сам её убирает:

```rust
let mut made = None;
for attempt in 0..64 {
    let name = format!("horizon-version-select-cold-{}-{attempt}", std::process::id());
    let candidate = std::env::temp_dir().join(name);
    if std::fs::create_dir(&candidate).is_ok() { made = Some(candidate); break; }
}
let dir = made.expect("a temp folder that this test made, not found");
…
let _ = std::fs::remove_file(&path);   // единственный файл, написанный здесь
let _ = std::fs::remove_dir(&dir);     // папка пуста; чужое внутри — это ошибка, а не мусор
```

`create_dir` отвечает `Err` на существующий путь, поэтому оставшаяся директория (прошлый запуск, сама
игра, другой пользователь машины) не присваивается, не читается и не удаляется; совпадение имени — редкий
случай, оно просто пропускается. В модуле больше нет ни `create_dir_all`, ни `remove_dir_all` — и это
теперь статический гейт, а не договорённость.

**2. Четыре инварианта состояния, записанные там, где состояние живёт** (док-блок над `static CHOSEN`),
каждый с тестом:

1. *Намерение создают три вещи, чтение — никогда.* Страница (`set_chosen` ← `Outcome::Action`),
   `ENV`, строка настроек (`SETTING.load` → `remember`). `selection()`, `selected_with_origin()`,
   `menu()`, `selected_row()`, `verdict(decision, …)` ничего не пишут; записывать в переменные
   процесса модулю не разрешено вовсе (`std::env::set_var` в Rust 2024 ещё и unsafe: он переписывает
   то, что читают все потоки (в edition 2024 `std::env::set_var` — unsafe). Это уже
   тестировалось в R2 (`a_press_remembers_the_choice_without_the_environment`), а теперь стоит и
   гейтами: «reading the state never changes it» (обход читателей) и «no test of this module writes the
   process environment either».
2. *Непроизносимое — отказ вслух, и ничего не уничтожено.* Одна линия `parse → classify → remember` из
   R1 работает и как ошибка: `set_chosen`/`remember` отвечают `Result<(), Refusal>`, а `Outcome`
   страницы остаётся `Outcome::None`, когда refusal не пуст. `Invalid` не может отменить `Manual`,
   даже когда приходит из файла: путь настроек идёт через тот же `remember`. Тест
   `an_unusable_request_is_refused_and_destroys_nothing`: каждое годное состояние (auto, native,
   26.2) против шести негодных текстов (`26.4`, `778`, junk, пустая строка, пробел, 1.21.99) и с
   обеих ручек — намерение, его решение и сохраняемая строка остаются прежними.
3. *Намерение ≠ переговоры.* `Decision` — что попросили; `Verdict` — что может сделать соединение с
   сервером, сообщившим протокол. `verdict(&Decision, seen, older_allowed)` принимает намерение по
   ссылке и никогда не трогает `CHOSEN`; `Mismatch` и `VersionSelect::stop(seen)` прерывают вход, не
   меняя ничего. Тест `a_negotiation_refused_leaves_the_intention_standing` (три состояния ×
   `seen ∈ {нет, 777, 776, 778}` × два режима `older_allowed`, двойной вызов на стабильность, плюс
   проверка, что причина винит тот рычаг, который дёрнули: `Menu` для строки `menu`, `Settings` для
   `horizon-extras.txt`). Строка `advertised` остаётся мостом только для теста.
4. *Состояний четыре, не три.* Пусто (решает `HORIZON_SERVER_VERSION`, файл не пишется), `auto`,
   `native`, имя релиза. Нажатый Automatic — отдельное намерение: он старше переменной и он
   сохраняется, тогда как «ничего не выбрано» не сохраняет ничего — отсюда `auto pressed != no choice`
   и `with no intention nothing is saved`. Обратный путь один: `clear_chosen` (кнопка Reset).
   Тест `the_states_walk_in_order_and_reset_is_the_only_way_out` проходит цикл
   Auto → Native → Manual → Auto → Reset и проверяет, что отмеченная строка всегда равна
   `selected_row(выбор)`, независимо от переменной процесса.

**3. Gates в reconciler.** Новая секция `states` — 22 гейта: публичная форма инвариантов (сигнатуры
`set_chosen`/`remember`/`clear_chosen`/`selection`/`selected_with_origin`/`verdict`), что ни один
читатель (`selection`, `selected_with_origin`, `menu`, `selected_row`, `known`, `advertised`,
`classify`, `reason`, `reason_for`) не пишет состояние и что `verdict` не читает `CHOSEN`, что
нажатый Automatic — состояние, а не отсутствие состояния, что тесты не пишут в `ENV`, что страница
по-прежнему находит все имена модуля, и 16 ключей `horizon.multiplayer.version.*` против
`en_us.json`/`ru_ru.json`. Четыре новых имени стоят в реестре тестов секции `module`. Секция `restart` дополнена
до 36 гейтов: сид-охраны во всех трёх направлениях магазина (`load`, `save`, `is_default`), что
гостевой ход действительно меняётся тестом, и дисциплина temp-папки (`create_dir`, ни `create_dir_all`,
ни `remove_dir_all`, ровно один `remove_file` + один `remove_dir`). Всего в прогоне: **296 гейтов
`ok`, 0 падений, `RESULT: ok`**.

**4. Отдельно смоделированный cold start** (то, чего в песочнице нет — ни `cargo`, ни `java`):
шесть сессий как отдельных процессов `python3`, носитель — только реальные байты
`horizon-extras.txt`, движок пишет свои строки первым, порядок «движок → хранилища» и `is_default`
взяты из `crates/horizon-client-render/src/extras.rs`, роутинг строк — из `load_into` в
`crates/horizon-hooks/src/settings.rs`, `set_seat` гостя — из `split/players.rs`. Результат:

```
1 press ok=True held=26.2 file=made      pid=2456
2 cold  held=26.2 origin=Settings decision=('Pin', 776) marked=2  pid=2457
3 reset held=None file=made              pid=2458
4 cold  held=None origin=Env     decision=('Auto',)     marked=0  pid=2459
5 guest seat=1 file=none                  pid=2460
6 guest seat=1 held=26.2 kept=yes         (файл гостя читается, но не перебивает P1)
```

Сохранение ровно одной строки после строк движка; новый процесс поднимает выбор из байтов и отвечает
`Origin::Settings`, помечая вторую строку; Reset оставляет `discordPresence:` и строки движка и
никакой своей; четвёртая сессия снова на автоматическом правиле; ход гостя не создаёт файл и не
съедает выбор P1 — то самое поведение, из-за которого R5 нашёл баг кресла.

**5. Сид-правило — теперь тестом модуля, а не только моделью.** В
`a_guests_turn_keeps_no_line_and_needs_no_file` P1 нажимает релиз, `horizon_hooks::engine::set_seat(1)`
пересаживает поток на гостя,
и проверяются все три ответа магазина движку: чужая строка `serverVersion:1.21.8` не сдвигает выбор
(`load`), `save` не отдаёт ни одной строки, `is_default` говорит «файл не нужен»; после возврата на
seat 0 строка появляется снова и файл опять требуется. Прецедент в репозитории есть:
`game/interface/cosmetics/mod.rs` вызывает `engine::set_seat` из `#[cfg(test)]`; `SEAT` —
`thread_local`, так что тест меняет сид только своего потока и возвращает его обратно.

**6. Tempfile-проверка** сравнивает обе формы на настоящем дереве, подложив чужой файл по нужному
пути: форма R5 присваивает путь и теряет чужой файл (`foreign file survived: False`), новая форма
ставит `…-cold-{pid}-0` и оставляет чужое в покое; `remove_file` + `remove_dir` убирают ровно своё.

**7. Мутации.** 15 затронутых вариантов, 0 выжили: снятие `Result` с `set_chosen`; чтение `CHOSEN`
внутри `verdict`; `clear_chosen()` в читателе; запись негодного текста в `remember`; возврат
сид-правила в `is_default`; снятие охраны сида в `load`; снятие охраны сида в `save`; возврат `create_dir_all`; возврат `remove_dir_all`; переименование одного из новых
тестов; отсутствие перевода; лишний ключ, который просит страница; переименование имени, которое
ищет страница; `seal()` раньше `register()`; запись в `std::env::set_var` из `write()`. Каждый упал
на том гейте, который должен.

## CHECK

- `reconcile_version_select.py` на интегрированной базе: **296 гейтов `ok`, 0 падений, `RESULT: ok`**.
- Тот же прогон на дереве, собранном с нуля из опубликованного `T-0006-A7.patch`
  (`9ef119a` + девять артефактов + он один): тот же результат, а итоговое дерево
  `0b73f79d6ea8a4276474c1b49961ed7e339b9273` — байт в байт с тем, на котором всё это проверялось.
- Патч применим и на «только A7 R1–R4» (без соседних артефактов): шесть гейтов — `en_us`/`ru_ru`,
  `jdk25/bin/java`, `version_manifest.json`, `server.jar`, `cargo` — честно становятся `absent`,
  падений 0. То есть патч не зависит от чужих файлов; и обратно: ни один из девяти артефактов манифеста
  не трогает мои два файла (`git diff --stat` по коммитам базы — пусто).
- Tree-sitter (`tree-sitter-rust`): `version_select.rs` и `multiplayer.rs` парсятся без `ERROR`-узлов;
  1892 строки, ни одной строки длиннее 100 символов, ни одного хвостового пробела; новый тест
  `a_guests_turn_keeps_no_line_and_needs_no_file` — строки 1872–1891, вызовы только `Choice::take`,
  `clear_chosen`, `set_chosen`, `chosen`, `read_line`, `SETTING.save`, `SETTING.is_default`,
  `horizon_hooks::seat`, `horizon_hooks::engine::set_seat` (список получен из AST).
- Имена, которые вызывают новые тесты, сверены по AST с модулем: у
  `an_unusable_request_is_refused_and_destroys_nothing`, `the_states_walk_in_order_and_reset_is_the_only_way_out`
  и `a_negotiation_refused_leaves_the_intention_standing` вне модуля нет ни одного
  вызова (только `expect_err`), а у холодного и сид-теста из внешнего — лишь `std::env::temp_dir`,
  `std::fs::{create_dir, write, read_to_string, remove_file, remove_dir}`, `std::process::id` и
  `horizon_hooks::{seat, engine::set_seat}`. То есть тесты не ссылаются на несуществующие хелперы и
  не берут из `std::` ничего кроме уже использованного этим модулем.
- Публичный API и набор вариантов совпадают с базой (списки выше пусты).
- Не проверялось здесь: компиляция, `cargo test`, `clippy`, `rustfmt`, реальный `Extras::save`
  (нет cargo/rustc/java), поведение на живой сборке. Утверждения про компиляцию — только на
  перечисленные статические проверки и AST.

## NEXT

Жду следующего назначения. Что осталось за рамками и что стоит решить до мержа:

- Что может показать только стойка: `cargo test` (35 тестов модуля), `clippy`, `rustfmt`, и реальный
  `Extras::save` на собранной игре. Здесь этого нет — ни `cargo`, ни `rustc`, ни `java`.
- Новый сид-тест меняет `SEAT` (`thread_local` в `horizon-hooks`) на своём потоке и возвращает его
  обратно, как это делает тест в `game/interface/cosmetics`; `Choice::take()` сериализует тесты
  состояния между собой. Если на стойке тесты модуля пойдут вперемешку с чужими, вывод стоит
  посмотреть глазами, а не по моей модели.
- `t0006.py` (многосессионный рестарт + сравнение папок) и `mutate.py` — инструменты проверки, не
  часть патча: в слоте разрешены только два файла. Лежат в `/tmp/a7-t0006/`; опубликовать их третьим
  файлом (например в `tools/starling-092/preview-java-versions/`) можно только по согласованию.
- Если понадобится разведение «намерение/переговоры» на уровне API (например, чтобы страница могла
  показать «сервер отказал», не трогая выбор), это уже касание `multiplayer.rs` и `Outcome` — а значит
  отдельный разговор, не этот слот.
