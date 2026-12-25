# T-0005-R1-A7 — ревизия: единое правило списка и входа, честный отказ без fallback

База: `preview-quarry-java-versions` @ `9ef119ab186bf094f4e661768e569f784aabb565` (тот же точный
коммит, что и в T-0005). Патч **полный и заменяющий**: он выведен одним `git diff` от чистого
`9ef119a`, а не как надстройка над `T-0005-A7.patch`.

Артефакты здесь: `T-0005-R1-A7-result.md` (этот файл) и `T-0005-R1-A7.patch`
(5 файлов, 7 хунков, +1429/−23, 73 194 байт, 1512 строк,
sha256 `12b6bd5035e20f878eacbc6f324501edd5a58960150e41e74d4dcbb270f7e904`).

Проверено, что патч именно заменяет: на чистом `9ef119a` — `git apply --check` ok и побайтовый
roundtrip; поверх уже применённого `T-0005-A7.patch` он **не** применяется (`multiplayer.rs:315`,
`net.rs:17`, `version_select.rs` уже существует) — то есть накладывать два патча нельзя, нужен один.

Работа велась во временном клоне (`/tmp/a7-t0005/work` + чистые worktree `check`), реальные
исходники ветки не менялись. Auth, античит, серверная половина (`accept_older_clients`,
`lan/conn.rs`, `config.rs`) и правила сервера не тронуты; неподдерживаемые версии не добавлены
(`UNSUPPORTED` по-прежнему `26.4/778`, `TESTED` пуст). PR/APK/main/arena-team — нет.

---

## Цикл 1 — замечание воспроизведено числами

```
[START A7 / T-0005-R1] Приступаю! Цель: убрать вторую копию правила из ping_all и сделать так,
чтобы явно несовместимый запрос честно завершался, а Auto оставился ровно тем, чем был.
[COMMANDS] Сравнение двух правил (опубликованного T-0005-A7 и предлагаемого) скриптом по всей
матрице: 7 формулировок запроса × 17 протоколов (763…779) × {HORIZON_OLDER_SERVERS off, on}
= 238 ячеек; классификатор и вердикт взяты из модуля (зеркало на Python, разобранное из исходника).
[RESULT] Различаются 198 ячеек: 112 — только действие, 86 — и offered, и действие; ячеек, где
расхождение только в offered, 0. По формулировкам запроса: auto — 0 из 34 (правило не изменилось),
"" — 34, "26.4" — 34, "junk" — 34, "native" — 32, "26.2" — 32.
Ключевые ячейки (switch on), подтверждающие замечание:
  '26.2' vs 777  old=(offered True, Translate V26_2)   new=(offered False, Mismatch V26_2/777)
  '26.2' vs 764  old=(offered True, Translate V26_2)   new=(offered False, Mismatch V26_2/764)
  'native' vs 776 old=(offered True, Native)           new=(offered False, Mismatch none/776)
  '26.4' vs 776  old=(offered True, Translate V26_2)   new=(offered False, Refusal Unsupported)
  'junk' vs 764  old=(offered True, Translate V1_20_2) new=(offered False, Refusal Unknown)
То есть при старом списке сервер на 1.21.4 показывался joinable при пине 26.2 и входил с переводом
под 26.2; `26.4` молча согласовывался по пингу; `native` предлагал старые сервера, не собираясь их
переводить. Всё это — следствие того, что к прежнему OR-выражению было лишь добавлено `covers`.
[CHECK] Числа считает скрипт из исходников базы и модуля, не из памяти; матрица и разбор таблицы
тестов входят в воспроизводимый сверщик (цикл 3).
[NEXT] Единая функция вердикта + явный отказ на входе.
```

## Цикл 2 — единое правило: `verdict()`, два вызывающих места

Модуль `crates/horizon-client/src/net/version_select.rs` переписан вокруг одного ответа:

* `Verdict { offered: bool, action: Action }`, `Action = Native | Translate(ServerVersion) |
  Abort(Denial)`;
* `verdict(&Decision, seen: Option<i32>, older_allowed: bool) -> Verdict` — единственная функция,
  которая решает; `covers()`/`pinned()` из прошлой версии удалены, чтобы вторая формулировка
  правила не могла появиться заново;
* `Denial = Refusal(Refusal) | Mismatch { selected: Option<ServerVersion>, seen: i32 }`;
  `Denial::reason(address)` — показываемая причина.

Вызовы:

* `crates/horizon-client/src/net.rs` — `older_server()` заменён на `reported_protocol()` +
  `negotiated_server() -> Result<Option<ServerVersion>, Denial>`; на месте входа вместо `if let
  Some(version)` стоит `match` с веткой `Err(denial) => return Err(Reason::plain(denial.reason(address)))`.
  Запрос `Refused` не вызывает пинг вовсе (отказ до сокета); `Auto` пингует только при
  `HORIZON_OLDER_SERVERS=1`, как и раньше; `Pin`/`Native` пингуют, потому что утверждение о сервере
  надо проверить, а не принять на веру — при отсутствии ответа пинга выбор сохраняет силу.
* `crates/horizon-client/src/multiplayer.rs` — прежнее выражение
  `protocol == PROTOCOL_VERSION || (older_servers_enabled() && from_protocol(..).is_some()) || covers(..)`
  **удалено целиком**; список теперь читает только `verdict(&selection(), Some(number),
  older_servers_enabled()).offered`.

Правило (та же таблица, что в тестах):

| запрос | что сообщает сервер | older_allowed | offered | действие |
| --- | --- | --- | --- | --- |
| auto/unset | 777 | любая | да | Native |
| auto/unset | 776 | вкл | да | Translate(26.2) |
| auto/unset | 776 | выкл | нет | Native (как сегодня: вход без перевода, отвечает сервер) |
| auto/unset | 778/763 | любая | нет | Native (как сегодня) |
| native | 777 | любая | да | Native |
| native | ≠777 | любая | нет | Abort(Mismatch) |
| 26.2 | 776 | любая | да | Translate(26.2) |
| 26.2 | ≠776 | любая | нет | Abort(Mismatch) |
| 26.2 | пинг молчит | любая | да | Translate(26.2) |
| 26.4 / мусор / пусто | любой, в т.ч. None | любая | нет | Abort(Refusal) |

Изменения против прошлой редакции, по пунктам замечания:

1. `Pin`/`Native` больше не живут рядом со старой OR-веткой: у списка нет собственного правила.
2. `Refused` не падает обратно в Auto: соединение честно завершается.
3. `Native` не показывает старые сервера как joinable.
4. `Pin` не переводит для протокола, которого сервер не сообщает (mismatch вместо тихой mistranslation).
5. Причина отказа попадает в `log::error!` и в показываемый текст; формулировка содержит слово
   "incompatible", которое `reconnect::allowed` (crates/horizon-client/src/reconnect.rs:26-40)
   относит к NEVER — такой отказ не переказывается автоматически. Никаких новых lang-ключей:
   текст идёт как `Reason::plain`, по образцу уже существующего отказа invalid address.
6. `Auto` не изменился ни в одной ячейке матрицы (0 из 34).

## Цикл 3 — тесты и машинные проверки

Юнит-тесты модуля: **16**, все чистые (без env, без сети, без сервера) — `classify` + `verdict` +
`Denial::reason` + `report`. Запрошенные пять случаев закрыты явно:
`a_pin_translates_the_release_it_names_only`, `native_allows_this_builds_protocol_only`,
`an_auto_rule_never_stops_a_connection`, `a_refusal_is_not_a_fallback`, `a_mismatch_names_both_sides`,
плюс табличный `the_verdict_table_decides_every_mode` (19 строк), инвариантный
`the_list_and_the_join_read_one_verdict` (8 запросов × 6 ответов × 2 состояния переключателя) и
прежние инварианты таблицы/имён/реестров (`the_release_names_cover_the_table`,
`every_table_release_is_selected_by_name_and_number`, `a_release_with_no_translation_is_refused`,
`an_unrecognized_request_names_nothing`, `asking_for_this_build_selects_nothing`,
`only_proven_releases_are_advertised`, `a_refusal_is_reported`,
`a_shared_protocol_selects_one_translation_whatever_it_is_named`).

Воспроизводимый сверщик `tools/starling-092/preview-java-versions/reconcile_version_select.py`
(490 строк, тоже в патче) в применённом дереве даёт **77 проверок ok, 0 FAIL, RESULT: ok**:

* `table` — 14 вариантов, `Current = (777, "26.3")`, протоколы ровно 764…777, newest-first, 778 вне;
* `archive` — sha256 трёх архивных патчей, найденный список архива (6 релизов), drift
  («только 26.4 предлагался без перевода», «архив omitает 764…772»), обещание README про 26.4;
* `module` — реестры (`ENV`, 4 слова, `UNSUPPORTED=[('26.4', 778)]`, 13 групп `RELEASES`,
  `TESTED=0`), наличие всех 16 имён тестов, «нет номеров протоколов вне реестров»,
  зеркало `classify` совпадает со всеми **57** ожиданиями;
* `rule` — таблица `VERDICTS` разобрана из Rust (19 из 19 строк) и воспроизведена зеркалом
  `verdict` (0 расхождений); инварианты по полной матрице (auto никогда не останавливает,
  Abort ⇒ не offered, явный выбор offered ⇔ говорит то же); пять «no fallback»-случаев;
  форма кода (ветка `Refused` зовёт `stop`, `Pin`/`Native` сверяются с ответом, auto требует
  переключатель) и wiring (`verdict(` в обоих файлах, `Action::Abort(denial) => Err(denial)`,
  `denial.reason(`, список читает только `.offered`, старой OR-строки в списке нет);
* `harness` — отсутствие JDK/jar/cargo помечено BLOCKED, не pass.

Мутации (каждая отдельно, затем откат) — **9/9 поймано**:

| Мутация | Реакция сверщика |
| --- | --- |
| вернуть в список старую OR-формулу | FAIL «both callers ask the same function», «the list reads only the offered flag» |
| `Refused` → тихий возврат к auto | FAIL «a refused request stops» |
| `Pin` без сверки с ответом сервера | FAIL «a pin is checked against the report» |
| auto переводит без `HORIZON_OLDER_SERVERS` | FAIL «the automatic rule still needs its switch» |
| `TESTED = [778]` | FAIL «nothing is claimed proven by mistake» |
| в таблице `VERDICTS` пометить пин 26.2 против 777 как offered | FAIL «the mirror reproduces the verdict table» |
| заменить ожидание `native_refuses(776)` на `Action::Native` | FAIL «the mirror reproduces the verdict table» |
| переименовать Rust-тест | FAIL «test a_pin_translates_the_release_it_names_only» |
| убрать из доков слово `incompatible` | FAIL «docs state 'incompatible'» |

Прочее: tree-sitter-rust — 0 ERROR-узлов в трёх изменённых Rust-файлах; добавленные строки ≤100
колодок; lang/UI/assets — 0 файлов; `git apply --check` на чистом `9ef119a` ok и побайтовый
roundtrip всех 5 файлов; к дизайн-базе `65af189` патч не применим (цель — база совместимости).

## Чего я не делал и почему (блоке́ры)

* `cargo test/clippy/fmt` **не запускались**: нет `rustc`/`cargo`, `static.rust-lang.org` и
  `index.crates.io` закрыты политикой egress; обход не делал. Компиляцию, borrow-check и прогон 16
  тестов проверяет A8/стенд; `cargo fmt` может поправить переносы (в частности
  `let seen = if ask { … } else { … };` и вложенные литералы в таблицах).
* Реального сервера по-прежнему нет (`fetch.py` → piston-meta/piston-data.mojang.com вне egress,
  `run_local.py` требует `jdk25/bin/java` и `<версия>/server.jar`), поэтому `TESTED` пуст,
  `advertised()` пуст, и ни один релиз не объявлен совместным: механизм восстановлен, обещания нет.
* Поведение `Pin` при молчаливом пинге (сервер не отвечает на status) оставлено «доверяем выбору»:
  это единственный способ попасть на скрытый/закрытый сервер; строгая проверка без ответа означала бы
  «пинг обязателен», чего в базе нет. Отмечено как решение владельца.

## Дальнейшая работа

1. A8: применить `T-0005-R1-A7.patch` к чистому `9ef119a`, прогнать
   `cargo test -p horizon-client version_select`, `clippy`, `fmt`; замечания по стилю правлю сразу.
2. Владелец: подтвердить (а) отказ при mismatch как `Err(Reason)` без ключа — т.е. текст на
   английском в лог-стиле базы, без lang-ключа; (б) что пин допустим при молчаливом пинге;
   (в) что выбор имеет силу без `HORIZON_OLDER_SERVERS`.
3. A10: меню поверх `advertised()` (пока пуст) + 3 lang-ключа; список уже читает то же правило,
   поэтому UI не сможет разойтись со входом.
4. A11/A12: прогнать `run_local.py` + `protocol_probe` по 764…776 и наполнить `TESTED`; тогда же
   закрыть два остатка архива (синтетические реестры вместо `v.synthetic_registry()` и TRANSFER при
   не-родном протоколе) — по факту прогонов, не по догадке.
5. 26.4 (778): только по плану из T-0005 (генерация таблиц → `ServerVersion::V26_4` + layout/чанки →
   opt-in гейт → loopback-доказательство → `TESTED.push(778)` и удаление записи из `UNSUPPORTED`
   тем же коммитом). До этого он отказывает, не предлагается и не упоминается в меню/README.

## Итог

```
agent: A7
task: T-0005-R1-A7 (ревизия: единое правило выбора версии и честный отказ)
state: review
summary: замечание воспроизведено по матрице 238 ячеек (198 расхождений со старой редакцией; auto —
  0 расхождений): ping_all действительно оставался на прежнем OR и добавлял covers, поэтому при
  Pin/Native другие релизы показывались joinable, а несовместимый запрос тихо падал в auto.
  Исправлено единой функцией verdict(decision, seen, older_allowed) -> Verdict{offered, action}:
  её читают и список (multiplayer.rs, старая OR-формула удалена целиком), и вход
  (net.rs::negotiated_server -> Result<Option<ServerVersion>, Denial>); несовместимый или
  неподдерживаемый запрос завершается явным Abort с причиной (Mismatch называет обе стороны,
  Unsupported называет Java 26.4 и protocol 778), без автоматического fallback; Auto сохранён
  побайтово поведением прежнего правила; 26.4 по-прежнему вне таблицы и не предлагается
patch: T-0005-R1-A7.patch — полный, выведен от чистого 9ef119ab186bf094f4e661768e569f784aabb565;
  5 файлов, 7 хунков, +1429/−23, 73 194 Б, sha256
  12b6bd5035e20f878eacbc6f324501edd5a58960150e41e74d4dcbb270f7e904; apply --check + побайтовый
  roundtrip на чистой базе; поверх T-0005-A7.patch не применяется (заменяет его); lang/UI/assets
  и серверная половина не тронуты
tests: 16 чистых unit-тестов в модуле (pin/native/auto/refused/mismatch + таблица VERDICTS на
  19 строк + инварианты), но cargo test/clippy/fmt НЕ запускались — rustc/cargo нет, зеркала
  rust-lang.org и crates.io закрыты политикой egress; вместо этого: сверщик даёт 77 ok-проверок
  (0 FAIL, RESULT: ok), зеркало classify совпадает со всеми 57 ожиданиями, зеркало verdict
  воспроизводит все 19 строк Rust-таблицы (0 расхождений), инварианты проверены по полной матрице,
  9/9 мутаций пойманы (в т.ч. возврат старой OR-формулы в список), 0 ERROR-узлов tree-sitter-rust,
  apply --check и cmp roundtrip на чистой базе
blocker: только запуск cargo и наличие ванильных jar/JDK на стенде; содержательного блокера нет
next: A8 применяет и прогоняет cargo; владелец подтверждает отказ при mismatch без lang-ключа и
  доверие пину при молчаливом пинге; A10 строит меню поверх advertised() (пуст до proofs);
  A11/A12 наполняют TESTED прогонами run_local.py + protocol_probe; 26.4 — отдельным этапом
```
