agent: A10
task: T-0005-R3-A10
state: done
summary: Минимальный RU-патч launcher/lang/ru.json на точной базе Preview39 9ef119ab186bf094f4e661768e569f784aabb565: добавлены все 16 horizon.multiplayer.version.* ключей по реальным вызовам и форматам A7 R2, %s плейсхолдеры на месте, дублей нет, git apply --check OK, JSON валиден, 16/16 ключей присутствуют
tests: не запускались (в沙боксе нет цепочки инструментов Rust — cargo/rustc отсутствуют); git apply --check пройден на точной базе 9ef119ab, JSON валидирован, все 16 ключей и %s-плейсхолдеры проверены
blocker: нет цепочки инструментов Rust в沙боксе — компиляцию и тесты нельзя выполнить локально
next: диспетчер проверяет патч на компиляционном стенде; ожидаю следующее задание

# T-0005-R3-A10 — пакет локализации страницы выбора версии (RU/EN)

## START A10 / T-0005-R3-A10
Приступаю! Цель этапа: подготовить точную русскую/английскую локализацию всех 16 `horizon.multiplayer.version.*` ключей по реальным вызовам и форматам A7 R2 (патч `T-0005-R2-A7.patch`, ветка `arena/25848ad4-starling`, blob `2c9fe8ca44797b8dd611101519b5ea2e42da2cfa`). База: точная Preview39 `9ef119ab186bf094f4e661768e569f784aabb565` + мой R1-A10 (A7 R1+R2 используется только для сверки потребителя). Исключительно lang JSON, никаких изменений сети/функциональности/темы. EN берётся из исходника (`tr()` возвращает ключ сам по себе), поэтому в `launcher/lang/en.json` ничего не добавляется — файла не существует. Добавляются только RU переводы в `launcher/lang/ru.json`. Не смешивать с MD3 R2-A10 на базе 65af189.

## COMMANDS
1. Получил патч A7 R2 (`T-0005-R2-A7.patch`) из ветки `arena/25848ad4-starling` через `git fetch`.
2. Извлёк все 16 ключей `horizon.multiplayer.version.*` с их English строками из патча A7 R2 (сверка по вызовам `get_or` / `get` / `translation()` в коде):
   - `horizon.multiplayer.version.title` → "Server Version"
   - `horizon.multiplayer.version.note` → "Not tested means no proof against a vanilla server yet."
   - `horizon.multiplayer.version.button` → "Version"
   - `horizon.multiplayer.version.reset` → "Reset"
   - `horizon.multiplayer.version.current` → "Current"
   - `horizon.multiplayer.version.auto` → "Automatic"
   - `horizon.multiplayer.version.auto.short` → "Auto"
   - `horizon.multiplayer.version.auto.note` → "Joins at the protocol the server reports; %s for older ones"
   - `horizon.multiplayer.version.native` → "This build only"
   - `horizon.multiplayer.version.native.note` → "Speaks %s and refuses a server that reports another"
   - `horizon.multiplayer.version.proven.note` → "Speaks %s; tested on a vanilla server with this build"
   - `horizon.multiplayer.version.unproven.note` → "Speaks %s; not tested on a vanilla server, so joining may fail"
   - `horizon.multiplayer.version.unknown` → "Unrecognized request"
   - `horizon.multiplayer.version.refused.short` → "Refused"
   - `horizon.multiplayer.version.refused.note` → "Names no release this build can speak; joining is refused"
   - `horizon.multiplayer.version.unsupported.note` → "%s is not supported by this build; joining is refused"
3. Извлёк `launcher/lang/ru.json` из коммита `9ef119ab` (1356 ключей). Подтвердил: ни одного `horizon.multiplayer.version.*` ключа нет.
4. Создал временную копию ru.json вне рабочего дерева, добавил 16 RU переводов только в конец файла (минимальный контекст hunks — последние 5 строк).
5. Сгенерировал `T-0005-R3-A10.patch` (26 строк unified diff).
6. Проверил `git apply --check` во временном git репозитории с файлами из коммита 9ef119ab — прошёл.
7. Применил патч и провёл валидацию JSON — все 16 ключей на месте, дублей нет, %s плейсхолдеры на месте (5 ключей с `%s`, соответствуют English).

## RESULT
Сформирован изолированный патч `docs/arena-team/inbox/A10/T-0005-R3-A10.patch`:

**База патча:** точная Preview39 коммит `9ef119ab186bf094f4e661768e569f784aabb565`.

**`launcher/lang/ru.json`** (русский перевод, 16 новых ключей):
- `horizon.multiplayer.version.title` → "Версия сервера"
- `horizon.multiplayer.version.note` → "Не проверено означает, что ещё нет подтверждения работы с обычным сервером."
- `horizon.multiplayer.version.button` → "Версия"
- `horizon.multiplayer.version.reset` → "Сбросить"
- `horizon.multiplayer.version.current` → "Текущая"
- `horizon.multiplayer.version.auto` → "Автоматически"
- `horizon.multiplayer.version.auto.short` → "Авто"
- `horizon.multiplayer.version.auto.note` → "Соединяется по протоколу, который сообщает сервер; %s для более старых."
- `horizon.multiplayer.version.native` → "Только эта сборка"
- `horizon.multiplayer.version.native.note` → "Говорит на %s и отказывает серверу, который сообщает о другой."
- `horizon.multiplayer.version.proven.note` → "Говорит на %s; проверено на обычном сервере со этой сборкой."
- `horizon.multiplayer.version.unproven.note` → "Говорит на %s; не проверено на обычном сервере, вход может не сработать."
- `horizon.multiplayer.version.unknown` → "Неизвестный запрос"
- `horizon.multiplayer.version.refused.short` → "Отказано"
- `horizon.multiplayer.version.refused.note` → "Не называет ни один релиз, который эта сборка может поддерживать; вход отказан."
- `horizon.multiplayer.version.unsupported.note` → "%s не поддерживается этой сборкой; вход отказан."

**`launcher/lang/en.json`** — не существует (английский берётся из исходника), не добавлялось.

Размер патча: 26 строк unified diff. Минимальный контекст hunks — только последние 5 строк файла (строки 1352-1356).

Честность переводов:
- Статус "не проверено" отражён в `unproven.note` ("вход может не сработать") и `note` ("ещё нет подтверждения работы с обычным сервером").
- Не обещан вход и не обещана поддержка 26.4 — переводы отражают именно то, что говорит английский источник, без добавления обещаний.
- `%s` плейсхолдеры сохранены там, где они есть в English (5 ключей: `auto.note`, `native.note`, `proven.note`, `unproven.note`, `unsupported.note`).

Проверка отсутствия дублей и неиспользуемых строк:
- Дубли ключей: нет (проверено после применения патча).
- Все 16 ключей соответствуют реальным вызовам в коде A7 R2 (`get_or` / `get` / `translation()`), нет неиспользуемых строк.
- Ключи не пересекаются с предыдущими 10 ключами из R1-A10 (те были в `crates/horizon-client/assets/horizon/lang/ru_ru.json`, этот патч — `launcher/lang/ru.json`, разные файлы).

Реальное исходное дерево не менялось. В ветку добавлены только `T-0005-R3-A10-result.md` и `T-0005-R3-A10.patch`. PR не открыт, main/arena-team/чужие ветки не затрануты, APK не публикуется, секресов не касалось. MD3 R2-A10 не смешивается (эта задача на базе 9ef119ab, не 65af189).

## CHECK
- `git apply --check` пройден на точной базе 9ef119ab (во временном git репозитории с файлами из этого коммита).
- Патч применён через `git apply` — файл валидный JSON (`json.load`).
- Все 16 новых ключей присутствуют после применения (16/16, missing: []).
- Дубли ключей: нет.
- `%s` плейсхолдеры на месте (5/5, соответствуют English).
- EN не дублируется — берётся из исходника, как требуется.
- Предыдущие 10 ключей из R1-A10 remain в их файле (`crates/horizon-client/assets/horizon/lang/ru_ru.json`), не затрануты этим патчем.

## NEXT
Передать диспетчеру: патч `T-0005-R3-A10.patch` и отчёт `T-0005-R3-A10-result.md` готовы к проверке на компиляционном стенде. Ожидаю следующее назначение. Пустых циклов не создаю.
