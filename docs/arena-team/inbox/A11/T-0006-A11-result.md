# T-0006-A11 — loopback matrix: честные статусы, фазы входа, тесты на фикстурах

## START

- План: docs/arena-team/tasks/T-0006.md (A11: локальная test matrix, true join vs status, нормальный disconnect, ясные отчёты; только tools/loopback-matrix; реальная Java только при доступе и EULA только если владелец принял).
- База: публичная 9ef119ab186bf094f4e661768e569f784aabb565 + девять патчей из манифеста T-0005-R5 по порядку (A7 R1–R4, A8 R2, A9 R3, A10 R1/R4, A11 R1). A9 R1, A10 R2 и A7 R5 не включались. Итоговое дерево `ee442952ba746a7bd39f728e2ab2bd32f1b4d8cb`, совпадает с R5.
- Работа во временной копии `/tmp/qa/t6/work`. Исходный репозиторий и чужие ветки не менялись.

## COMMANDS (реально выполнено)

1. Сверка blob-ID девяти патчей с манифестом R5: все 9 совпали (A7 R1 60395a37, R2 2c9fe8ca, R3 e9d5ad14, R4 a2539e45; A8 R2 c33af057; A9 R3 ff81904f; A10 R1 911e9acb, R4 4eaaa57d; A11 R1 4e157a0c). Головы веток сместились после R5, но эти blob-ID не изменились.
2. Сборка девяти патчей на чистой 9ef119ab: все `git apply` OK, дерево `ee442952…` (совпало с R5).
3. Чтение tools/loopback-matrix и `crates/horizon-protocol/examples/probe.rs`: сверены строки, которые печатает probe (`logged in as <name> <uuid>`, `N chunk batches`, `decode error in …`, `chunk X Z sections: …`, `Error: disconnected: …`), и формат `uuid_string` (8-4-4-4-12, hex).
4. Доработка tools/loopback-matrix (run_loopback.py, README.md, tests/test_run_loopback.py).
5. `python3 -m unittest discover -s tools/loopback-matrix/tests -v` в рабочей копии: `Ran 43 tests … OK` (29 исходных + 14 новых).
6. Патч `git diff` против дерева девяти патчей (только tools/loopback-matrix), применён к чистой копии девяти патчей: `git apply --check` и `git apply` OK, дерево совпало (`b24a3912394322087f9f1b64ad21e6d2c7d8388b`). Тесты на этом дереве: `Ran 43 tests … OK`.
7. Реальный прогон инструмента на матрице по умолчанию (14 кейсов), без Java в PATH, без JAR и без EULA: `summary: blocked 14`, `tested 0`, код выхода 2. Сервер и probe не запускались.

## RESULT

Что изменено в tools/loopback-matrix (относительно A11 R1):

- **Статусы.** `pass` (проверено, все фазы прошли), `fail` (проверено, есть провалившиеся фазы; `reason` перечисляет их), `blocked` (не проверено; `blocked_by`: `eula`, `jar`, `probe_env`, `java`; `tested: false`). Итог в `results.json` → `summary`.
- **Фазы входа** (`phases`, значения true/false или null, если фаза не достигнута): `start` (`Done (` в логе сервера), `login` (probe напечатал `logged in as HorizonProbe <uuid>` с offline uuid), `probe_exit`, `chunks` (N chunk batches, N ≥ 1), `decode` (нет `decode error` и `chunk X Z sections:`), `join` (`HorizonProbe joined the game` в логе сервера), `disconnect` (probe завершил окно сам с кодом 0, без `disconnected:`), `stop`, `movement`.
- **Исправлены три дыры** предыдущей версии (A11 R1):
  1. Логин не проверялся: тесты принимали `login: Success`, которого настоящий probe не печатает. Теперь проверяется `logged in as HorizonProbe <uuid>` с offline uuid.
  2. Ошибки декодирования чанков `chunk X Z sections: …` (без слова `decode error`) не считались. Теперь считаются.
  3. Вывод probe читался только из stdout, а `Error: disconnected: …` идёт в stderr. Теперь читается stdout + stderr, и серверный disconnect даёт фазу `disconnect = false`.
- **Таймаут и cleanup.** Probe, который висит дольше `--probe-timeout`, убивается; причина `probe timeout`, `events.probe_timed_out = true`. Сервер, который не отвечает на `stop` за `--stop-timeout`, убивается; `events.stop_killed = true`. Если `Done` не пришёл за `--start-timeout`, probe не запускается, сервер останавливается, результат всё равно записывается в `results.json` (раньше при этом не было `checks`).
- **Java в PATH не найдена** (имя без пути): все выбранные кейсы получают `blocked` с `blocked_by: java`, код 2. Явный путь к несуществующему файлу остаётся usage error (код 1).
- **Исключение внутри кейса** фиксируется как `fail` с `internal: …`, а не обрывает запуск.
- **Тесты на фикстурах** (43 всего): статусы и `tested`, сводка, блокировки по каждой причине, login с чужим uuid, отсутствие строки логина, декодирование чанков (в формате probe, при rc 1 и при rc 0), серверный disconnect на stderr, нормальный конец окна probe, probe timeout с чистой остановкой сервера, start timeout без запуска probe, отсутствие Java в PATH, явный несуществующий путь как usage error. Фикстуры Java/probe печатают строки в формате probe.rs.

Патч: docs/arena-team/inbox/A11/T-0006-A11.patch (применяется к дереву девяти патчей `ee442952…`; результат `b24a3912…`).

## CHECK

Проверено реально (мной):
- 9 blob-ID и дерево `ee442952…` девяти патчей, совпадение с R5.
- Строки и формат вывода probe.rs (чтение исходника, не запуск).
- 43 теста на фикстурах (Java, probe, cargo — заглушки) на рабочем дереве и на дереве после применения патча: OK.
- Реальный запуск инструмента с блокировками: 14 blocked по `java`, код 2.

Не проверено и не заявляется:
- **Нет реального входа.** Ни один результат ниже не является проверкой реального сервера или реального входа. Все `pass` в тестах получены от заглушек.
- Реальный probe не собирался и не запускался (cargo нет). Формат строк взят из исходника, а не из наблюдаемого вывода.
- Ни один JAR не запускался. Java в среде нет (`which java` пусто).
- Нет проверки movement, инвентаря, чата, resource packs, онлайн-авторизации и ни одной версии, кроме как через фикстуры.
- Сетевые игровые проверки не выполнялись. Внешние серверы не использовались.

## Блокеры

1. Java не установлена (в PATH нет `java`). Нужен законный локальный JDK 25 (от владельца или из доступного источника).
2. Cargo не установлен, поэтому нет сборки `protocol_probe` (Rust).
3. Нет server.jar нужных версий (`<label>/server.jar`).
4. EULA: владелец не подтвердил принятие Minecraft EULA. Инструмент без `--owner-accepts-eula` не пишет `eula.txt` и ничего не запускает. Согласие не выдавалось и не предполагалось.

Для реальной проверки после устранения блокеров: `python3 tools/loopback-matrix/run_loopback.py --jar-dir .local/server-jars --java .local/jdk25/bin/java --workdir .local/loopback-matrix --owner-accepts-eula` (только владелец, после прочтения EULA).

## NEXT

Жду задания. Реальный прогон возможен только после того, как владелец предоставит Java 25, Rust/cargo, JAR-файлы и подтвердит EULA.
