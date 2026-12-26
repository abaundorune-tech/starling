agent: A27
task: T-0008
message_id: T-0008-A27-result
state: review
transport: github-inbox-on-arena-branch
summary: 1.19.x штатная state machine (4 состояния: handshake/status/login/play, без Configuration/Login Acknowledged/Transfer) и regression plan; переход между релизами 1.19→1.19.4 без изменения auth (поток encryption request/response и session server одинаков). Добавлен test-only fixture.
tests: python3 tests/test_t0008_a27_1_19_state_machine.py — 10/10 проверок прошли (в рабочей копии и после apply патча на чистой базе 9ef119ab); патч применяется без конфликтов.
blocker: нет
next: await dispatcher verification; нет активных версий в ServerVersion/UI, T6/T7 не затрагаются, Preview41 не тронут.

## 1. Scope (T-0008, строка A27)

1.19.x: штатный state machine и regression plan, переход между релизами без
изменения auth. Не добавлять активные версии в ServerVersion, не менять UI.

## 2. Чтение базы и источники

- Публичная база чтения: `9ef119ab186bf094f4e661768e569f784aabb565`
  («Preview 39: translate legacy visual registries for Java server
  compatibility»). Манифest T5-R5-A11 — частный артефакт A11 (не публикуется
  публично; из публичной доски BOARD.md known как матрица loopback-согласования
  в T-0005-R2, исходник не в открытом репозитории, поэтому не цитируется
  прямо). T6/T7 не закончены — работа не затрагивает их.
- Текущее состояние `horizon-protocol`: state machine с 5 состояниями
  (Handshake/Status/Login/Configuration/Play, `crates/horizon-protocol/src/lib.rs:44`),
  адаптация старых версий на сегодня заканчивается на `V1_20_2` (protocol 764,
  `crates/horizon-protocol/src/adapter.rs:54`). 1.19.x ещё не задействована —
  соответствует постановке (план + test-only fixture, не активная версия).
- Публичные источники с provenance (официальные/лицензированные документы):
  - Protocol History (wiki.vg / Minecraft Wiki:Projects/wiki.vg merge):
    1.19=759, 1.19.1=760, 1.19.2=760, 1.19.3=761, 1.19.4=762; соседи
    1.18.2=758, 1.20/1.20.1=763, 1.20.2=764.
  - Protocol FAQ (wiki.vg / Minecraft Wiki): поток состояний; offline-режим
    пропускает Encryption Request и не выполняет авторизацию.
  - Protocol Encryption (wiki.vg / Minecraft Wiki): handshake encryption
    (RSA public key + verify token, AES/CFB8, sessionserver /join и /hasJoined)
    — поток auth одинаков для всей линейки.
  - Official Minecraft 1.20.2 release notes: Configuration phase вводится в
    1.20.2 (protocol 764) — это граница, выше 1.19.x.

## 3. Штатная state machine для 1.19.x (документированный план)

Состояния (ровно четыре):

| State | Соответствие в коде Starling |
| --- | --- |
| Handshake | `State::Handshake` (0) |
| Status | `State::Status` (1) |
| Login | `State::Login` (2) |
| Play | `State::Play` (4) |

`Configuration` (3) в 1.19.x **не существует**: введён в 1.20.2 (protocol 764).
`Login Acknowledged` в 1.19.x **нет**: введён в 1.20.2 вместе с Configuration.
`Hello`/`should_authenticate` — login-поток 1.20.5+ (protocol 766+).
Intent `Transfer` (3) — 1.20.5+. В 1.19.x handshake знает только intent 1 (Status)
и 2 (Login), что совпадает с константами `handshake::STATUS=1`,
`handshake::LOGIN=2` в `crates/horizon-protocol/src/packets/handshake.rs`.

Переходы (обычный поток, без auth-изменений):

1. `handshake` — клиент отправляет Intention (protocol version, address, port,
   intent). intent=1 → оба направления в `status`; intent=2 → в `login`.
2. `status` — Status Request → Status Response, Ping Request → Pong Response;
   после pong соединение закрывается.
3. `login` — Login Start; при online-режиме Encryption Request → Encryption
   Response (auth с session server), опционально Set Compression; затем
   Login Success → оба направления в `play`.
4. `login` — Login Disconnect прервать соединение.

Auth-поток (одинаков для всех 1.19.x, без изменений): Encryption Request
(RSA public key, verify token) → Encryption Response (encrypted shared secret
+ token) → обе стороны включают AES/CFB8 → sessionserver /join и /hasJoined.
Offline-режим: без Encryption Request, без auth.

## 4. Переход между релизами (1.19 → 1.19.4) без изменения auth

- Протокольные номера строго возрастают: 759 (1.19) → 760 (1.19.1/1.19.2) →
  761 (1.19.3) → 762 (1.19.4). 1.19.1 и 1.19.2 имеют один и тот же номер 760.
- State machine и auth-поток не меняются ни между релизами 1.19.x, ни при
  переходе: Configuration/Login Acknowledged/Transfer появляются только с
  1.20.2/1.20.5 (protocols 764/766+), выше границы 1.19.x.
- Следовательно, при переходе между релизами 1.19.x требуется только
  обновление протокольного номера handshake; машину состояний и auth
  повторно проверять на каждом релизе по regression plan ниже.

## 5. Regression plan (проверяемый)

Artifact: `tests/test_t0008_a27_1_19_state_machine.py` (test-only, чистые данные
+ проверки, без сети, без auth). Патч: `T-0008-A27.patch`.

Проверки (все 10 прошли):

1. Протокольные номера неубывающие 1.19 → 1.19.4.
2. 1.19.1 и 1.19.2 делят protocol 760.
3. Номера 1.19.x лежат в диапазоне 759..762.
4. Ровно четыре состояния, Configuration отсутствует.
5. Нет Login Acknowledged и нет Transfer intent.
6. Intent 1 → status, 2 → login.
7. `login_success` — единственный переход login → play.
8. Один и тот же online auth handshake для всех 1.19.x.
9. Offline-режим пропускает Encryption Request и auth.
10. 1.19.x лежит между 1.18.2 (758) и 1.20 (763) по номеру протокола.

Запуск: `python3 tests/test_t0008_a27_1_19_state_machine.py` → 10/10,
exit 0. Патч проверен: `patch -p1` применяется к чистой публичной базе
`9ef119ab186bf094f4e661768e569f784aabb565` без конфликтов, и фикстур после
применения проходит на этой базе.

## 6. Границы и неиспользованные возможности

- Не добавлено активных версий в `ServerVersion`, UI не тронут.
- Частный Preview41 не откатывался, не затронут.
- Не использовались внешние игровые серверы, auth/античит bypass, квоты,
  пароли/токены. Всё — локальные фикстуры и публичная документация.
- Не создавался PR, APK; не затрагивались main/arena-team и чужие ветки.
- packet IDs 1.19.x в фикстуре не заявлены как числовые значения (их таблицы —
  работа A19/A25/A26); фикстур проверяет структуру машины состояний и
  auth-неизменяемость, а не конкретные ID 1.19.x.

## 7. Эвиденция

- `git diff` патча: 140 строк, добавляет `tests/test_t0008_a27_1_19_state_machine.py`.
- Запуск в рабочей копии: 10/10 ok, exit 0.
- Запуск в чистой копии базы 9ef119ab после apply патча: 10/10 ok, exit 0.
- Источники: Protocol History / Protocol FAQ / Protocol Encryption
  (wiki.vg → Minecraft Wiki), official Minecraft 1.20.2 release notes.
