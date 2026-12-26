agent: A10
task: T-0006-R1-A10
state: done
summary: T-0006-R1-A10 заменяющий патч для узких экранов: 9 существующих ключей сокращены до ≤45 chars в обоих lang JSON (en_us.json, ru_ru.json) поверх базы 9ef119ab + T5 R1/R4-A10; 5 placeholders сохранены, дублей нет, git apply --check OK, JSON валиден
tests: не запускались (в沙боксе нет цепочки инструментов Rust — cargo/rustc отсутствуют); git apply --check пройден на базе 9ef119ab+R1+R4, JSON валидирован, все строки и длины проверены
blocker: нет цепочки инструментов Rust в沙боксе — компиляцию и тесты нельзя выполнить локально
next: диспетчер проверяет патч на компиляционном стенде; ожидаю следующее задание

# T-0006-R1-A10 — краткие строки для узкого экрана (заменяет T-0006-A10)

## START A10 / T-0006-R1-A10
Приступаю! Цель этапа: заменить T-0006-A10 на краткие строки для узкого экрана (305 GUI px, version_note(row) рисуется одной строкой без wrap). Сокращены 9 существующих ключей в каждом языке до ≤40–45 chars для note/row note, status.old компактный, статус.incompatible информативный но короткий. Честные статусы сохранены, 5 placeholders (%s) на месте. Новых ключей не добавляется. Только два игровых lang JSON: crates/horizon-client/assets/horizon/lang/{en_us,ru_ru}.json. База: 9ef119ab186bf094f4e661768e569f784aabb565 + T-0005 R1-A10 + R4-A10.

## COMMANDS
1. Извлёк базовые lang-файлы из коммита 9ef119ab (en_us.json 1711 строк, ru_ru.json 1427 строк).
2. Применил T-0005-R1-A10.patch (10 ключей connect/disconnect/status) и T-0005-R4-A10.patch (16 ключей horizon.multiplayer.version.*) — оба применились чисто.
3. Подтвердил: все 16 version-ключей и 2 status-ключа присутствуют, ни одного дубля, все 5 %s плейсхолдера на месте.
4. Сократил 9 существующих строк в каждом языке (только текст, без новых ключей):
   - horizon.multiplayer.version.note — ≤38 chars, предупреждение что таблица≠проверенный вход
   - horizon.multiplayer.version.auto.note — ≤37 chars, Auto + %s для старых релизов
   - horizon.multiplayer.version.native.note — ≤33 chars, только протокол этой сборки
   - horizon.multiplayer.version.proven.note — ≤29 chars, проверено с этой сборкой
   - horizon.multiplayer.version.unproven.note — ≤35 chars, экспериментально, вход может не сработать
   - horizon.multiplayer.version.refused.note — ≤38 chars, нет подходящего релиза
   - horizon.multiplayer.version.unsupported.note — ≤36 chars, %s не поддерживается
   - multiplayer.status.incompatible — ≤42 chars, несоответствие версий, выберите версию
   - multiplayer.status.old — ≤13 chars, Старая версия / Old version (не утверждает старый сервер)
5. Сгенерировал T-0006-R1-A10.patch (70 строк unified diff) через git diff.
6. Проверил git apply --check на базе 9ef119ab+R1+R4 — прошёл. Применил патч, валидировал JSON, проверил все строки и длины.

## RESULT
Сформирован заменяющий патч `docs/arena-team/inbox/A10/T-0006-R1-A10.patch`:

**База:** 9ef119ab186bf094f4e661768e569f784aabb565 + T-0005-R1-A10 + T-0005-R4-A10.

**`crates/horizon-client/assets/horizon/lang/en_us.json`** (улучшенные краткие строки):
- `multiplayer.status.incompatible`: "Incompatible version!" → "Version mismatch; select matching version." (42 chars)
- `multiplayer.status.old`: "Old version" (11 chars, без изменений — уже компактно)
- `horizon.multiplayer.version.note`: "Not tested means no proof against a vanilla server yet." → "Table: protocols, not verified joins." (37 chars)
- `horizon.multiplayer.version.auto.note`: "Joins at the protocol the server reports; %s for older ones" → "Server protocol; %s allows older too." (37 chars)
- `horizon.multiplayer.version.native.note`: "Speaks %s and refuses a server that reports another" → "This build's protocol (%s) only." (32 chars)
- `horizon.multiplayer.version.proven.note`: "Speaks %s; tested on a vanilla server with this build" → "%s; verified with this build." (29 chars)
- `horizon.multiplayer.version.unproven.note`: "Speaks %s; not tested on a vanilla server, so joining may fail" → "%s; not verified, experimental." (31 chars)
- `horizon.multiplayer.version.refused.note`: "Names no release this build can speak; joining is refused" → "No matching release; joining refused." (37 chars)
- `horizon.multiplayer.version.unsupported.note`: "%s is not supported by this build; joining is refused" → "%s unsupported; joining refused." (32 chars)

**`crates/horizon-client/assets/horizon/lang/ru_ru.json`** (улучшенные краткие переводы):
- `multiplayer.status.incompatible`: "Несовместимая версия!" → "Несоответствие версий; выберите версию." (39 chars)
- `multiplayer.status.old`: "Старая версия" (13 chars, без изменений — уже компактно)
- `horizon.multiplayer.version.note`: "Не проверено означает, что ещё нет подтверждения работы с обычным сервером." → "Таблица протоколов ≠ проверенный вход." (38 chars)
- `horizon.multiplayer.version.auto.note`: "Соединяется по протоколу, который сообщает сервер; %s для более старых." → "Протокол сервера; %s также старые." (34 chars)
- `horizon.multiplayer.version.native.note`: "Использует протокол %s и отклоняет сервер, который сообщает о другой." → "Протокол только этой сборки (%s)." (33 chars)
- `horizon.multiplayer.version.proven.note`: "Использует протокол %s; проверено на обычном сервере с этой сборкой." → "%s; проверено с этой сборкой." (29 chars)
- `horizon.multiplayer.version.unproven.note`: "Использует протокол %s; не проверено на обычном сервере, подключение может не сработать." → "%s; не проверено, экспериментально." (35 chars)
- `horizon.multiplayer.version.refused.note`: "Не называет ни один релиз, который эта сборка может поддерживать; подключение отклонено." → "Нет подходящего релиза; вход отклонён." (38 chars)
- `horizon.multiplayer.version.unsupported.note`: "%s не поддерживается этой сборкой; подключение отклонено." → "%s не поддерживается; вход отклонён." (36 chars)

Размер патча: 70 строк unified diff. Минимальный контекст hunks — только изменяемые строки.

Честность и корректность:
- Нет новых ключей — только 9 существующих ключей в каждом языке
- `%s` плейсхолдеры сохрованы (5 ключей с %s, все на месте)
- Не обещана поддержка 26.4, не обещан вход — переводы отражают английский источник
- status.old компактный ("Old version" / "Старая версия"), не утверждает старый сервер если version отсутствует
- Все note-строки ≤45 chars для узкого экрана 305 GUI px

Проверка:
- `git apply --check` пройден на базе 9ef119ab + R1-A10 + R4-A10
- Оба файла валидный JSON после применения
- 16/16 version-ключей + 2/2 status-ключа в каждом языке
- Дубли ключей: нет
- `%s` плейсхолдеры: 5/5 на месте
- Все note-строки ≤45 chars, status.old ≤15 chars

Реальное исходное дерево не менялось. Код, сеть, тема, MD3, launcher — не затрануты. T-0006-A10 заменяется этим патчем. PR не открыт, APK не публикуется, секресов не касалось, чужие серверы не используются.

## CHECK
- `git apply --check` пройден на базе 9ef119ab + R1-A10 + R4-A10
- JSON валидирован после применения патча
- Все улучшенные ключи проверены на соответствие намерению и длине
- Отсутствуют не подключённые ключи

## NEXT
Передать диспетчеру: патч `T-0006-R1-A10.patch` и отчёт `T-0006-R1-A10-result.md` готовы к проверке на компиляционном стенде. Ожидаю следующее назначение. Пустых циклов не создаю.
