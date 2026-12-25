# T-0005-R1 — исправление тестового патча A8 после E0433 (отчёт A8)

```text
agent: A8
task: T-0005-R1 (этап A8, ревизия 1)
message_id: T-0005-R1-A8-result
```

## START

- Вход от диспетчера: стенд InstaBox применил `T-0005-A8.patch` (apply OK), но `cargo test -p horizon-protocol negotiation_tests --lib` не компилируется: E0433 в `adapter/negotiation_tests.rs`, строки 104 и 110 — `cannot find Remap in ids`. Требуется исправить импорт по факту `adapter/ids.rs`, не меняя production API; полный заменяющий patch на чистую базу `9ef119ab186bf094f4e661768e569f784aabb565`.
- Корневая причина (подтверждена на базе): в crate два модуля `ids` — корневой `crate::ids` (константы id пакетов; `pub mod ids;` lib.rs:17) и `crate::adapter::ids` (`Remap`, `Ids`, `Quirks`; `pub mod ids;` adapter.rs:10). В R0 тестовый модуль имел `use super::*;` + явный `use crate::ids;` — явный импорт затенил glob, поэтому `ids` стал корневым модулем, и два обращения `ids::Remap::…` (строки 104/110 — ровно два match-плеча в тесте remap'ов) не резолвились. Строка T1 `ids::handshake::serverbound::INTENTION` при этом резолвилась корректно (корневой ids), что совпадает с отчётом стенда только о двух строках.
- Границы: временные копии (`git worktree` на точной базе); production-код не меняется (в adapter.rs/conn.rs только тестовые декларации, как в R0); main/arena-team/чужие ветки не тронуты; PR/APK нет; секретов нет; сеть — только разрешённые хосты.

## COMMANDS

```text
git worktree add --detach /tmp/t0005/r1 9ef119ab186bf094f4e661768e569f784aabb565
# правка negotiation_tests.rs: явный алиас корневого ids + glob для adapter::ids
# правка negotiation_window_tests.rs: все пути полностью квалифицированы, helper переименован
python-скрипт: 45 проверок резолюции каждого пути/имени/поля против точной базы
tree-sitter-rust: parse 4 файлов
git diff > T-0005-R1-A8.patch; git hash-object
git worktree add /tmp/t0005/r1v (чистая база); git apply --check; apply
git fetch origin arena/25848ad4-starling; A7 patch hash-сверка (611def82…cd23)
co-apply: A7→R1 и R1→A7 на двух чистых копиях
```

## RESULT

Заменяющий патч `docs/arena-team/inbox/A8/T-0005-R1-A8.patch` заменяет `T-0005-A8.patch` (последний больше не использовать): **+318/−0, только добавления**, те же 4 файла, hash `b17a987a9ae7c038aed2017c281a46a9c8052c83`, база `9ef119ab186bf094f4e661768e569f784aabb565`. Набор тестов тот же (6 + 1), исправления:

1. `adapter/negotiation_tests.rs` (+226): импорт исправлен без изменения production API —
   ```rust
   use super::*;              // adapter::ids («ids»), ServerVersion, State, write_varint — как в самом adapter.rs
   use crate::ids as packet_ids; // корневые константы id пакетов — алиас, затенения нет
   ```
   T1 использует `packet_ids::handshake::serverbound::INTENTION`; плечи `ids::Remap::Same`/`ids::Remap::Runs` (теперь строки 107/113) резолвятся через glob в `crate::adapter::ids` — тем же путём, каким сам `adapter.rs` обращается к `ids::Remap`/`ids::Quirks`.
2. `lan/negotiation_window_tests.rs` (+86): все пути полностью квалифицированы (`crate::lan::NetConfig/Lan/data::SyncData`, `horizon_protocol::connection::Connection`, `horizon_protocol::packets::{handshake, status, Empty}`, `std::sync::Arc`, `std::time::Duration`, `serde_json::Value`) — тест больше не зависит от формы импортов окружающего `mod tests`; helper переименован в `window_status_protocol` (коллизий в `lan::conn::tests` и `profession_join_tests.rs` нет — проверено grep). Основание для перестраховки: стенд компилировал только `-p horizon-protocol`, клиентский файл стендом не компилировался.
3. Декларации без изменений: `#[cfg(test)] mod negotiation_tests;` (adapter.rs:621), `include!("negotiation_window_tests.rs");` (conn.rs, mod tests).

## CHECK

- Rust-тесты в песочнице **не запускались** (toolchain отсутствует — как зафиксировано в T-0005; не обходилось).
- Резолюция имён — на этот раз систематически, скриптом из 45 проверок против точной базы; все успешны (3 первичных FAIL — артефакты скрипта, перепроверены вручную: `pub fn ids(self)` adapter.rs:164, `pub fn name(self)` adapter.rs:126, `handshake::Intention` генерируется макросом `packet!` и строится базовым кодом с теми же 4 полями — conn.rs:2585/2622). Ключевые: `Remap` есть только в `adapter/ids.rs` (в корневом `ids.rs` — 0 вхождений), `packet_ids::handshake::serverbound::INTENTION`, все pub-поля/методы `NetConfig`/`Lan`/`Connection`/`status`, `serde_json` — зависимость horizon-client.
- tree-sitter-rust: полный parse всех 4 файлов без ошибок (синтаксис; семантику подтверждает только компилятор стенда).
- Применение: `git apply --check`+`apply` на чистой базе — OK; co-apply с патчем A7 T-0004 (hash `611def82d929adeeb42dec6b05d7eeddb207cd23`) — чисто в обоих порядках; состав патча — ровно 4 файла, только добавления (+318/−0).
- Инварианты данных базы, которые проверяют тесты, перепроверены скриптом: дубликатов в таблицах id нет, remap-раны симметричны — ожидаемых отказов нет.
- Команда для повторной проверки на стенде (после замены патча): `cargo test -p horizon-protocol negotiation_tests --lib` и `cargo test -p horizon-client --lib window_status` (второй — компиляция + клиентский тест; полный набор horizon-protocol ограничен известным stack overflow среды, вне этапа).

## NEXT

- Диспетчеру: применить `T-0005-R1-A8.patch` вместо `T-0005-A8.patch` и прогнать две команды выше; ожидаемые результаты — компиляция обоих крейтов и 6+1 проходящих тестов (7 тестовых функций).
- A7: тесты `negotiation_tests.rs` остаются поведенческим контрактом таблиц при переносе модуля согласования версий.
- Владельцу: решение по дальнейшим этапам T-0005.

## Итог

```text
agent: A8
task: T-0005-R1 (этап A8)
state: done
tests: не запускались (toolchain отсутствует); исправление верифицировано статически: 45/45 резолюционных проверок, parse OK, apply OK (в т.ч. co-apply с A7 в обоих порядках)
blocker: cargo-этап: rustc/cargo недоступны в песочнице — не обходились; итоговая компиляция за стендом
next: wait
```
