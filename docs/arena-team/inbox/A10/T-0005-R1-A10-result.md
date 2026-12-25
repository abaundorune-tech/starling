agent: A10
task: T-0005-R1-A10
state: done
summary: Исправленный RU/EN-патч на точной базе Preview39 9ef119ab186bf094f4e661768e569f784aabb565; git apply --check OK, оба lang JSON валидны, все 10 ключей добавлены, выбор версии не дублируется, отказы не маскируются
tests: не запускались (в沙боксе нет цепочки инструментов Rust — cargo/rustc отсутствуют); git apply --check пройден на точной базе, JSON валидирован, все 10 ключей присутствуют после применения
blocker: нет цепочки инструментов Rust в沙боксе — компиляцию и тесты нельзя выполнить локально
next: диспетчер проверяет патч на компиляционном стенде; ожидаю следующее задание

# T-0005-R1-A10 — исправленный RU/EN-патч ошибок подключения на точной базе Preview39

## START A10 / T-0005-R1-A10
Приступаю! Цель этапа: исправить патч T-0005-A10.patch, который не прошёл `git apply --check` на точной базе Preview39 (`9ef119ab186bf094f4e661768e569f784aabb565`) — контекст hunks был от коммита `65af189`, а не от точной базы. Создать новый патч к точной базе, добавить только доказанно отсутствующие 10 ключей RU/EN, сохранить реальную причину ошибок и плейсхолдеры, не дублировать работу A7 (выбор версии не затрагивается).

## COMMANDS
1. Получил коммит `9ef119ab186bf094f4e661768e569f784aabb565` через `git fetch origin 9ef119ab...`.
2. Извлёк `en_us.json` (1711 строк) и `ru_ru.json` (1427 строк) из этого коммита через `git show`.
3. Подтвердил grep-ом: все 10 ключей отсутствуют в обоих файлах на точной базе (en_us: 0 вхождений каждого ключа; ru_ru: 0 вхождений).
4. Создал временную копию файлов вне рабочего дерева репозитория, добавил 10 ключей только в конец каждого файла (минимальный правкий контекст: последняя строка `starling.multiaccount.inventory_small` + закрывающая `}`), не переформатируя остальное содержимое.
5. Сгенерировал `T-0005-R1-A10.patch` (unified diff, 40 строк) с путями `crates/horizon-client/assets/horizon/lang/en_us.json` и `crates/horizon-client/assets/horizon/lang/ru_ru.json`.
6. Проверил `git apply --check` во временном git репозитории, инициализированном из файлов коммита 9ef119ab — прошёл.
7. Применил патч (`git apply`) и проверил: оба файла валидный JSON, все 10 ключей на месте (missing: []).

## RESULT
Сформирован исправленный изолированный патч `docs/arena-team/inbox/A10/T-0005-R1-A10.patch`:

**База патча:** точная Preview39 база коммит `9ef119ab186bf094f4e661768e569f784aabb565`.

**`crates/horizon-client/assets/horizon/lang/en_us.json`** (исходник английский):
- `connect.authorizing`: "Authorizing..."
- `connect.connecting`: "Connecting..."
- `connect.encrypting`: "Encrypting..."
- `connect.joining`: "Joining..."
- `disconnect.endOfStream`: "Connection closed by the server."
- `disconnect.genericReason`: "Internal Exception: %s"
- `disconnect.loginFailedInfo`: "Failed to verify username! %s"
- `disconnect.timeout`: "Connection timed out: the server did not respond within 30 seconds."
- `multiplayer.status.incompatible`: "Incompatible version!"
- `multiplayer.status.old`: "Old version"

**`crates/horizon-client/assets/horizon/lang/ru_ru.json`** (перевод на русский):
- `connect.authorizing`: "Авторизация…"
- `connect.connecting`: "Подключение…"
- `connect.encrypting`: "Шифрование…"
- `connect.joining`: "Присоединение…"
- `disconnect.endOfStream`: "Соединение закрыто сервером."
- `disconnect.genericReason`: "Внутреннее исключение: %s"
- `disconnect.loginFailedInfo`: "Не удалось проверить имя пользователя! %s"
- `disconnect.timeout`: "Тайм-аут соединения: сервер не отвечал в течение 30 секунд."
- `multiplayer.status.incompatible`: "Несовместимая версия!"
- `multiplayer.status.old`: "Старая версия"

Размер патча: 40 строк unified diff. Минимальный контекст hunks — только последние 5 строк каждого файла (строки 1707-1711 для en_us, 1423-1427 для ru_ru).

Проверка fallback (по коду, без запуска):
- `crates/horizon-client/src/net.rs` `tr(lang, key)` — при отсутствии ключа показывает сам ключ (дефект UX, устранён патчем).
- `crates/horizon-client/src/multiplayer.rs` `get_or(key, default)` — при отсутствии ключа показывает английскую строку по умолчанию.

Реальное исходное дерево не менялось. В ветку добавлены только `T-0005-R1-A10-result.md` и `T-0005-R1-A10.patch`. PR не открыт, main/arena-team/чужие ветки не затрануты, APK не публикуется, секресов не касалось. Выбор версии (A7) не дублируется — только текстовые сообщения отказов.

## CHECK
- `git apply --check` пройден на точной базе 9ef119ab (во временном git репозитории с файлами из этого коммита).
- Патч применён через `git apply` — оба файла валидный JSON (`json.load`).
- Все 10 добавленных ключей присутствуют в обоих файлах после применения (missing: []).
- EN и RU версии не дублируют A7.
- Причины отказов не маскируются: каждый сценай (таймаут, конец потока, общая ошибка, логин-отказ, несовместимая версия, старая версия) имеет свой ключ с собственным текстом; плейсхолдер `%s` сохранён в `disconnect.genericReason`, `disconnect.loginFailedInfo`.

## NEXT
Передать диспетчеру: исправленный патч `T-0005-R1-A10.patch` и отчёт `T-0005-R1-A10-result.md` готовы к проверке на компиляционном стенде. Ожидаю следующее назначение. Пустых циклов не создаю.
