agent: A10
task: T-0004
state: done
summary: UX ошибок подключения на Preview39 (26.3, протокол 777): проверен выбор версии, сообщения RU/EN о несовместимости, авторизации и таймауте; найдены 6 дефектов отсутствующих/жёстко зашитых строк, исходники не менялись, патч не формировался (запрещено изменениями рабочего дерева)
tests: не запускались (в沙боксе нет цепочки инструментов Rust — cargo/rustc отсутствуют; диспетчер проверит на компиляционном стенде)
blocker: none
next: A9/A11 продолжают реестры/чанки/матрицу local-тестов; владельцу — решение о патче-lang и правках UX

# T-0004 — пилот входа на разных версиях Java Edition, этап A10: UX ошибок подключения

## Базовая линия (только чтение)

- Проверяемая база: публичная ветка `starling`, коммит `65af189eb16a2de92fb3e416c3fd3a0adf6b2fa7` (моя рабочая ветка `arena/91557630-starling`).
- В коде закреплённая версия: `horizon-core/src/version.rs` — `VANILLA_VERSION = "26.3"`, `PROTOCOL_VERSION = 777` (соответствует диапазону 1.21.9–26.4 из T-0004).
- Поддерживаемые более старые протоколы (`crates/horizon-protocol/src/adapter.rs`, `ServerVersion::ALL`): 26.2, 26.1, 1.21.11, 1.21.10, 1.21.8, 1.21.6, 1.21.5, 1.21.4, 1.21.3, 1.21.1, 1.20.6, 1.20.3, 1.20.2. Заметьте: 1.21.7 и 1.21.9 в таблице отсутствуют (1.21.9 входит в текущий диапазон Current).
- Соединение со старыми версиями отключено по умолчанию; включается только переменной окружения `HORIZON_OLDER_SERVERS=1` (`crates/horizon-client/src/net.rs`, `older_servers_enabled`). В интерфейсе переключателя нет.
- Preview41 — отдельный неопубликованный патч; выводы ниже относятся только к Preview39, не претендуют на Preview41.
- Чужие серверы, чужие учётные записи, обход авторизации/античита не использовались. Исходное дерево не менялось, PR не открыт, ветки main/arena-team/чужие не затронуты.

## Что проверено в коде (чтение)

### Выбор версии и несовместимость в списке серверов
`crates/horizon-client/src/multiplayer.rs` — пинг сервера:
- если `protocol == PROTOCOL_VERSION` (или поддерживаемый старый при включённом `older_servers`) → `Ping::Ok`, иначе → `Ping::Incompatible`.
- Несовместимый сервер отображается с жёстко зашитой английской строкой: `crate::lang::get_or("multiplayer.status.incompatible", "Incompatible version!")` (строка 540–542), красным текстом вместо числа игроков, спрайт `gui/sprites/server_list/incompatible`.
- Ключ `multiplayer.status.old` и `multiplayer.status.incompatible` отсутствуют и в `en_us.json`, и в `ru_ru.json` — переводов нет ни на одном языке; на экране при отсутствии перевода показывается сам ключ.

### Подключение, авторизация, таймаут
`crates/horizon-client/src/net.rs`:
- TCP-соединение: таймаут соединения 10 с, `READ_TIMEOUT = 30 с` на чтение (сервер шлёт keep-alive раз в 15 с).
- Статусы подключения: `connect.connecting`, `connect.authorizing`, `connect.encrypting`, `connect.joining` — через `tr(lang, key)`.
- Онлайн-режим без аккаунта: `horizon.multiplayer.not_signed_in` — есть и в `en_us.json`, и в `ru_ru.json` (строка Microsoft-аккаунта в лаунчере).
- Отказ сессии: `disconnect.loginFailedInfo` с обёрткой причины сессионного сервиса.
- Неверный адрес: `horizon.multiplayer.invalid_address` — есть в обоих языках.
- Разрыв соединения: `connection_lost` — таймаут → `disconnect.timeout`, закрытие потока → `disconnect.endOfStream`, иначе → `disconnect.genericReason` ("Internal Exception: ...").

### Файлы языков (чтение)
- `crates/horizon-client/assets/horizon/lang/en_us.json` — источник английских строк.
- `crates/horizon-client/assets/horizon/lang/ru_ru.json` — русский перевод.
- Проверено grep-ом: ключи `disconnect.timeout`, `disconnect.endOfStream`, `disconnect.genericReason`, `disconnect.loginFailedInfo`, `multiplayer.status.incompatible`, `multiplayer.status.old`, `connect.connecting`, `connect.authorizing`, `connect.encrypting`, `connect.joining` **отсутствуют** в обоих файлах.

## Найденные дефекты UX (доказаны чтением кода)

| # | Дефект | Где | 후дствие для пользователя |
|---|--------|-----|---------------------------|
| D1 | `disconnect.timeout` отсутствует в en_us.json/ru_ru.json | `net.rs: connection_lost` | При обрыве по 30-с таймауту пользователь sees сырой ключ "disconnect.timeout" вместо понятной фразы (RU/EN) |
| D2 | `disconnect.endOfStream` отсутствует | `net.rs: connection_lost` | При закрытии соединения сервером — сырой ключ |
| D3 | `disconnect.genericReason` отсутствует | `net.rs: connection_lost` | При прочих разрывах ("Internal Exception: ...") — сырой ключ или запутанная техническая фраза |
| D4 | `disconnect.loginFailedInfo` отсутствует | `net.rs: run` (Hello → auth) | Отказ авторизации сессионным сервисом показывает сырой ключ вместо локализованной причины |
| D5 | `multiplayer.status.incompatible` — жёстко зашитый английский "Incompatible version!", без перевода на RU | `multiplayer.rs:540-542` | Несовместимая версия сервера в списке — только по-английски, без объяснения, какая версия нужна и что делать |
| D6 | `connect.connecting/authorizing/encrypting/joining` отсутствуют в lang-файлах | `net.rs: status()` по ходу подключения | Пользователь видит сырой ключ прогресса вместо "Подключение…", "Авторизация…" и т. п. |

Кроме того: несовместимость сервера в списке не объясняет ожидаемый протокол (777 / 26.3) и не предлагает явного действия ("попробовать присоединиться всё равно" доступно только при включённом `HORIZON_OLDER_SERVERS`, а это скрытая переменная окружения, без UI).

## Рекомендуемые улучшения (не скрывать отказы)

1. Добавить в `en_us.json` (источник) и `ru_ru.json` (перевод) ключи: `disconnect.timeout`, `disconnect.endOfStream`, `disconnect.genericReason`, `disconnect.loginFailedInfo`, `multiplayer.status.incompatible`, `multiplayer.status.old`, `connect.connecting`, `connect.authorizing`, `connect.encrypting`, `connect.joining` — с понятными формулировками, без подмены причины отказа на общую.
2. Отказ сервера (включая логин/онлайн-режим) показывать текстом сервера, без автоповтора и без затихающего masking; кнопка "Повторить" — только явным действием пользователя.
3. В строке несовместимости добавлять ожидаемую версию/протокол клиента (26.3 / 777) и версию сервера из пинга.
4. Вынести включение старых версий из скрытой переменной окружения в явный флаг экрана выбора версии с предупреждением о рисках декодирования реестров и чанков.

Эти правки касаются только файлов языков и текстов экранов — они не меняют поведение подключения, не обходят авторизацию и античит.

## Ограничения

- Инструменты Rust (cargo/rustc) в沙боксе отсутствуют — код не компилировался, тесты (`incompatible_server_narration_matches_vanilla_order` и др. в multiplayer.rs, тесты net.rs) не запускались. Фактические команды и результаты тестов отсутствуют; диспетчер проверит на компиляционном стенде.
- Патч с исправлениями lang не сформирован: задание запрещает изменения реального исходного дерева в этой ветке; патч может быть выдан A7/A10 отдельно только по явному разрешению владельца.
- Не проверялись: Preview41 (неопublikован, не претендую), версии вне заявленного диапазона, удалённые серверы, чужие аккаунты, сетевые вызовы вне локальных тестовых серверов.
