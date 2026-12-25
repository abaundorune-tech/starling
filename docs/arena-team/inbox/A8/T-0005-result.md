# T-0005 — независимые регрессионные тесты согласования версий и адаптеров (отчёт A8)

```text
agent: A8
task: T-0005 (этап A8)
message_id: T-0005-result
```

## START

- Задание: независимый patch регрессионных тестов штатного согласования версий и текущих адаптеров; не дублировать 3 теста A7 из T-0004; обычные корректные сценарии и честный отказ несовместимого клиента; без сетевых злоупотреблений, атак и вредоносных пакетов.
- База: публичная `preview-quarry-java-versions`, точный коммит `9ef119ab186bf094f4e661768e569f784aabb565` (Preview39).
- Границы: работа в отдельной временной копии (`git worktree`, detach на точной базе); реальные исходники рабочей ветки, main, arena-team и чужие ветки не менялись; PR и APK нет; секреты не считывались; сеть — только разрешённые хосты (github.com, pypi.org).

## COMMANDS

```text
git worktree add --detach /tmp/t0005/copy 9ef119ab186bf094f4e661768e569f784aabb565
# изучение: crates/horizon-protocol/src/adapter.rs, adapter/{ids,session}.rs, v*_ids.rs,
#           crates/horizon-client/src/{net.rs,multiplayer.rs,lan/{conn.rs,mod.rs}}, tests/lan_bot.rs
python3 -m venv /tmp/t0005/venv; pip install tree-sitter tree-sitter-rust   # pypi, штатно
# сканы таблиц: дубликаты Some(n) в v*.rs; HANDSHAKE_SERVERBOUND по версиям; суммы runs
git add -N <2 новых файла>; git diff > T-0005-A8.patch
git worktree add --detach /tmp/t0005/verify 9ef119a…; git apply --check; git apply
gh api repos/…/git/blobs → /tmp/t0005/A7-T0004.ref.patch (T-0004-A7, hash 611def82d929…cd23)
# co-apply: A7→A8 и A8→A7 на двух чистых копиях
tree-sitter-rust: parse всех 4 затронутых файлов
```

## RESULT

Патч `docs/arena-team/inbox/A8/T-0005-A8.patch`: **+294/−0, только добавления**, 4 файла, hash `09511b3fd6fee56bce9f836decd5e4ec55bda00a`, база `9ef119ab`.

1. `crates/horizon-protocol/src/adapter/negotiation_tests.rs` (новый, +223) — 6 тестов, декларируется одной строкой `#[cfg(test)] mod negotiation_tests;` в конце `adapter.rs`:
   - `the_handshake_intent_reaches_every_release_and_back` — точка входа согласования: у всех 14 версий handshake-intent = 0, обратный lookup и тело пакета проходят без изменения;
   - `the_id_tables_are_mutual_inverses_in_every_state` — таблицы id пакетов всех 13 старых версий во всех 5 состояниях и обоих направлениях — взаимно-обратные биекции (поиск в обе стороны по 256 id);
   - `the_entity_serializer_remaps_are_well_formed_inverses` — ручные runs-таблицы remap'ов сериализаторов сущностей: отсортированы, не перекрываются, внутри `u16`, покрытие вверх/вниз симметрично, `up∘down = id`;
   - `every_release_has_its_own_server_list_name` — у каждой версии непустое различимое имя, pinned = `GAME_VERSION`;
   - `an_id_no_table_answers_is_refused` — мусорные id (−1, 256, `i32::MAX/MIN`) дают `None` без паники во всех состояниях и направлениях (честный отказ на уровне адаптера);
   - `the_pinned_version_passes_every_id_through` — pinned-версия без адаптера: passthrough, `ids() == None`.
2. `crates/horizon-client/src/lan/negotiation_window_tests.rs` (новый, +65), подключается одной строкой `include!` в существующий `mod tests` в `lan/conn.rs`:
   - `the_status_ping_reports_each_release_honestly` — реальный путь согласования через status-ping на локальных pipe-соединениях (`Lan::start_with` + `connect_local`, без сокетов и без `resources()`): при включённом `accept_older_clients` каждый из 11 протоколов окна 26.2→1.20.6 (776–766) получает в ответе свой номер; 765/764 (ниже окна), 763/0/999 (неизвестные) и pinned получают номер 26.3 — клиент честно видит «несовместимо», а не «наполовину подключаемо»; при выключенной опции даже 26.2 получает 26.3.

Пересечение с тестами A7 (T-0004: инварианты таблицы протоколов, `at_most` по номерам, отказ неизвестных протоколов) и с 4 существующими тестами adapter.rs — отсутствует: A7 проверяет таблицу протоколов и `at_most`, мои тесты — таблицы id пакетов, remap'ы, имена, handshake и решение окна на status-ping. Матрицу входов lan_bot (нужны `resources()`) тесты не дублируют — работают без ресурсов.

## CHECK

- Тесты Rust **не запускались**: rustc/cargo/rustup в песочнице отсутствуют (проверено повторно), установка требует хостов вне разрешённого списка — ограничение не обходилось. Заявлять прохождение тестов нельзя.
- Выполненная статическая верификация:
  - `git apply --check` + `git apply` на чистой копии точной базы — успешно; состав: ровно 4 файла, только добавления;
  - co-apply с патчем A7 T-0004 (хеш файла `611def82d929adeeb42dec6b05d7eeddb207cd23` совпадает с blob в `arena/25848ad4-starling`) — чисто в обоих порядках (A7→A8 и A8→A7), конфликтов нет;
  - полный parse (tree-sitter-rust) всех 4 затронутых файлов — без синтаксических ошибок;
  - каждый вызываемый символ сверен с кодом базы: `serverbound_id/_up`, `clientbound_id/_down`, `serverbound_body`, `name()`, `ids()`, `Remap::up/down`, `ids::handshake::serverbound::INTENTION`, `State`, `GAME_VERSION`, `NetConfig::{loopback, announce, listen, accept_older_clients}`, `Lan::start_with/connect_local`, `Connection::local/recv/send/reader`, `status::Clientbound::decode`, `serde_json` (регулярная зависимость horizon-client) — существуют и совпадают по сигнатурам;
  - независимые сканы данных: дубликатов значений в таблицах id нет; `HANDSHAKE_SERVERBOUND = [Some(0)]` у всех версий (у 1.21.6 — реэкспорт 1.21.8); суммы runs up/down равны (39/39, 36/36, 34/34, 30/30, 27/27) — инварианты тестов на текущей базе выполняются;
  - ожидания client-теста сверены с кодом: `older_client` = окно `V1_20_6..=V26_2` при включённой опции (позиционная реализация `at_most` на базе даёт тот же ответ, что и номерная после патча A7 — тест проходит в обоих вариантах); `status_json_for(protocol)` пишет номер как есть; `enable_status: true` в `NetConfig::lan`.
- Предварительный статический скан дефектов в текущих таблицах не выявил; тесты превращают эти свойства в постоянные регрессионные проверки. Компиляция, запуск и fmt/clippy — на штатном стенде диспетчера; рекомендуемая команда: `cargo test -p horizon-protocol adapter::negotiation_tests -- --test-threads=1` и `cargo test -p horizon-client --lib lan::conn::tests::the_status_ping` (полный набор horizon-protocol в среде диспетчера останавливается по известному stack overflow — вне этого этапа).

## NEXT

- Диспетчеру: прогнать две команды выше на стенде; при зелёном результате — патч готов к портированию в будущую полную сборочную базу.
- A7: при переносе модуля выбора/согласования версии тесты `negotiation_tests.rs` служат поведенческим контрактом таблиц (биективность, симметрия remap'ов, имена).
- Владельцу: решение по следующим этапам T-0005.

## Итог

```text
agent: A8
task: T-0005 (этап A8)
state: done
tests: не запускались (toolchain отсутствует); статическая верификация выполнена: apply-check OK (в т.ч. co-apply с A7 в обоих порядках), parse OK, сверка API OK, сканы таблиц OK
blocker: cargo-этап: rustc/cargo недоступны в песочнице; установка вне разрешённых хостов — не предпринималась
next: wait
```
