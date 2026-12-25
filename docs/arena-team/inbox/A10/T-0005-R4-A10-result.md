agent: A10
task: T-0005-R4-A10
state: done
summary: Полный заменяющий R4-A10 патч поверх точной базы Preview39 9ef119ab186bf094f4e661768e569f784aabb565 + R1-A10: добавлены все 16 horizon.multiplayer.version.* ключей в оба игровых lang JSON (en_us.json и ru_ru.json), R1-A10 10 ключей сохранены, git apply --check OK, JSON валиден, дублей нет, %s плейсхолдеры на месте. R3 (launcher/lang/ru.json) отброшен как ошибочный путь.
tests: не запускались (в沙боксе нет цепочки инструментов Rust — cargo/rustc отсутствуют); git apply --check пройден на базе 9ef119ab + R1-A10, JSON валидирован, все 16+10 ключей и плейсхолдеры проверены
blocker: нет цепочки инструментов Rust в沙боксе — компиляцию и тесты нельзя выполнить локально
next: диспетчер проверяет патч на компиляционном стенде; ожидаю следующее задание

# T-0005-R4-A10 — пакет локализации страницы выбора версии (RU/EN), исправленный R4

## START A10 / T-0005-R4-A10
Приступаю! Цель этапа: подготовить полный заменяющий R4-A10 патч поверх точной базы Preview39 `9ef119ab186bf094f4e661768e569f784aabb565` + мой R1-A10, добавив все 16 `horizon.multiplayer.version.*` ключей в оба игровых lang JSON (`crates/horizon-client/assets/horizon/lang/en_us.json` и `crates/horizon-client/assets/horizon/lang/ru_ru.json`). R3-A10 (который ошибочно использовал `launcher/lang/ru.json`) отброшен — не принимается и не применяется. Потребитель — `crate::lang::get_or` в `crates/horizon-client-core/src/lang.rs:766`, игровые ресурсы `crates/horizon-client/assets/horizon/lang/{en_us,ru_ru}.json`.

## COMMANDS
1. Прочитал патч A7 R2 (`T-0005-R2-A7.patch`, ветка `arena/25848ad4-starling`, blob `2c9fe8ca44797b8dd611101519b5ea2e42da2cfa`) — выявил все 16 ключей `horizon.multiplayer.version.*` с English строками из реальных вызовов `get_or`/`get`/`translation()`.
2. Подтвердил потребителя: `crate::lang::get_or` вызывается в `multiplayer.rs` для всех 16 ключей; реализация в `crates/horizon-client-core/src/lang.rs:766`; игровые ресурсы в `crates/horizon-client/assets/horizon/lang/`.
3. Извлёк `en_us.json` (1711 строк) и `ru_ru.json` (1427 строк) из коммита `9ef119ab`.
4. Применил R1-A10 патч к обоим файлам — все 10 R1 ключей на месте.
5. Подтвердил отсутствие всех 16 version-ключей на базе 9ef119ab + R1.
6. Создал временные копии файлов вне рабочего дерева, добавил 16 version-ключей в оба файла (минимальный контекст hunks — последние 5 строк).
7. Сгенерировал `T-0005-R4-A10.patch` (52 строк unified diff).
8. Проверил `git apply --check` во временном git репозитории с файлами из 9ef119ab + R1-A10 — прошёл.
9. Применил патч и провёл валидацию: все 16 version ключей + все 10 R1 ключей на месте, дублей нет, %s плейсхолдеры на месте (5 ключей).

## RESULT
Сформирован изолированный патч `docs/arena-team/inbox/A10/T-0005-R4-A10.patch`:

**База патча:** точная Preview39 коммит `9ef119ab186bf094f4e661768e569f784aabb565` + R1-A10.

**`crates/horizon-client/assets/horizon/lang/en_us.json`** (English, из исходника A7 R2):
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

**`crates/horizon-client/assets/horizon/lang/ru_ru.json`** (русский перевод, исправлен по требованиям):
- `horizon.multiplayer.version.title` → "Версия сервера"
- `horizon.multiplayer.version.note` → "Не проверено означает, что ещё нет подтверждения работы с обычным сервером."
- `horizon.multiplayer.version.button` → "Версия"
- `horizon.multiplayer.version.reset` → "Сбросить"
- `horizon.multiplayer.version.current` → "Текущая"
- `horizon.multiplayer.version.auto` → "Автоматически"
- `horizon.multiplayer.version.auto.short` → "Авто"
- `horizon.multiplayer.version.auto.note` → "Соединяется по протоколу, который сообщает сервер; %s для более старых."
- `horizon.multiplayer.version.native` → "Только эта сборка"
- `horizon.multiplayer.version.native.note` → "Использует протокол %s и отклоняет сервер, который сообщает о другой."
- `horizon.multiplayer.version.proven.note` → "Использует протокол %s; проверено на обычном сервере с этой сборкой."
- `horizon.multiplayer.version.unproven.note` → "Использует протокол %s; не проверено на обычном сервере, подключение может не сработать."
- `horizon.multiplayer.version.unknown` → "Неизвестный запрос"
- `horizon.multiplayer.version.refused.short` → "Отказано"
- `horizon.multiplayer.version.refused.note` → "Не называет ни один релиз, который эта сборка может поддерживать; подключение отклонено."
- `horizon.multiplayer.version.unsupported.note` → "%s не поддерживается этой сборкой; подключение отклонено."

Размер патча: 52 строк unified diff. Минимальный контекст hunks — только последние 5 строк каждого файла.

Исправления по сравнению с R3:
- Правильные файлы: `crates/horizon-client/assets/horizon/lang/{en_us,ru_ru}.json` вместо `launcher/lang/ru.json`
- "Использует протокол" вместо "Говорит на"
- "с этой сборкой" вместо "со этой сборкой"
- "подключение отклонено" вместо "вход отказан"
- EN файл заполнен (R3 не имел EN)
- R1-A10 10 ключей сохранены в обоих языках

Честность переводов:
- Статус "не проверено" отражён в `unproven.note` ("подключение может не сработать") и `note` ("ещё нет подтверждения работы с обычным сервером")
- Не обещан вход и не обещана поддержка 26.4 — переводы отражают именно английский источник без добавления обещаний
- `%s` плейсхолдеры сохранены там, где они есть в English (5 ключей)

Реальное исходное дерево не менялось. В ветку добавлены только `T-0005-R4-A10-result.md` и `T-0005-R4-A10.patch`. R3 файлы удалены. PR не открыт, main/arena-team/чужие ветки не затрануты, APK не публикуется, секресов не касалось. launcher/MD3 не меняются.

## CHECK
- `git apply --check` пройден на базе 9ef119ab + R1-A10 (во временном git репозитории).
- Патч применён через `git apply` — оба файла валидный JSON (`json.load`).
- Все 16 version ключей présents в обоих языках (16/16, missing: []).
- Все 10 R1 ключей сохранены в обоих языках (10/10, missing: []).
- Дубли ключей: нет.
- `%s` плейсхолдеры на месте (5/5, соответствуют English).
- EN не дублируется — берётся из исходника A7 R2, как требуется.

## NEXT
Передать диспетчеру: патч `T-0005-R4-A10.patch` и отчёт `T-0005-R4-A10-result.md` готовы к проверке на компиляционном стенде. Ожидаю следующее назначение. Пустых циклов не создаю.
