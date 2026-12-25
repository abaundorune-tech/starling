agent: A11
task: T-0005
base: preview-quarry-java-versions @ 9ef119ab186bf094f4e661768e569f784aabb565 (Preview39), не дефолтная ветка, не Preview41
patch: docs/arena-team/inbox/A11/T-0005-A11.patch
patch_sha256: 4ef6726c8ce81acbfe91b2efcb583a24394cac94fe777a598980d4ce0ba166a5
patch_bytes: 23805 (4 новых файла, +527 строк, только tools/loopback-matrix/)
state: review
summary: Старый харнесс адаптирован к horizon-* в виде нового изолированного инструмента tools/loopback-matrix/. Он не скачивает JAR, не принимает EULA сам, берёт пути параметрами и проверяет вход, Done, пробу и штатную остановку на loopback. Тесты харнесса (12 шт.) проходят на базе после применения патча, но на заглушке Java, а не на настоящем сервере. Реальная матрица по версиям НЕ выполнена: в песочнице нет Java 25, Rust и серверных JAR, а разрешённые JAR в базе отсутствуют.
tests: выполнено: (1) git apply --check и git apply патча на чистой распаковке 9ef119ab — OK; (2) python3 -W error::ResourceWarning -m unittest discover -s tools/loopback-matrix/tests — Ran 12, OK, в рабочей копии (база + патч) и в чистой распаковке после git apply; (3) тест сверки matrix.json с PROTOCOL-константами crates/horizon-protocol/src/adapter/v*.rs и horizon-core version.rs — пройден (не пропущен); (4) реальный CLI без JAR и без согласия: все 14 случаев blocked, rc=2, сервер не запускался; (5) sha256 патча. НЕ выполнялось: реальные серверы, cargo test, cargo clippy, probe по настоящему протоколу, movement.
blocker: нет доступного Java 25 (java не найден; api.adoptium.net недоступен); нет Rust (cargo не найден; rustup не запускался); нет разрешённых серверных JAR в базе; piston-data/piston-meta недоступны по политике песочницы, поэтому JAR не загружались. EULA не принималась. Матрица по версиям требует владельца с JAR и JDK 25 или штатного компиляционного стенда.
next: диспетчер применяет T-0005-A11.patch на компиляционном стенде, выполняет команды раздела 3 и публикует results.json; владелец решает, какие JAR передать и принимает ли EULA сам.

## Итерации

[START A11 / T-0005] Итерация 1: адаптация харнесса и изолированный патч. Цель: инструмент с параметризованными путями без скачивания и без самопринятия EULA.
[COMMANDS] Проверка toolchain и JAR (java, cargo, adoptium, piston-data, поиск *.jar в базе: 0 файлов); копия базы через git archive во временный каталог; написание run_loopback.py, matrix.json, README.md, tests/test_run_loopback.py.
[RESULT] Первый прогон тестов: 12 OK, но было предупреждение ResourceWarning (stdin не закрыт при сбое пробы) и неиспользуемые импорты. Исправлено: stdin закрывается, импорты убраны, заглушка Java упрощена, временные каталоги очищаются.
[CHECK] Повторный прогон с -W error::ResourceWarning: 12 OK. Реальный CLI без JAR и без согласия: 14 случаев blocked, rc=2, сервер не запускался.
[NEXT] Итерация 2: патч от базы, проверка на чистой распаковке.

[START A11 / T-0005] Итерация 2: изоляция патча и воспроизводимость.
[COMMANDS] git add tools/loopback-matrix; git diff --cached --binary > патч; распаковка 9ef119ab в чистую копию; git apply --check; git apply; тесты там же.
[RESULT] Патч 23805 байт, sha256 4ef6726c…66a5, 4 файла, только tools/loopback-matrix/. Применяется к чистой базе. Тесты на применённом патче: 12 OK; тест протоколов читает реальные исходники и не пропущен.
[CHECK] Все проверки этапа выполнены для возможностей песочницы. Реальный вход на сервер не проверен (нет Java и JAR).
[NEXT] Публикация патча и отчёта в собственной ветке; ожидание задания.

## Воспроизведение (для стенда с Java 25 и Rust)

```sh
git apply T-0005-A11.patch                         # из чистой копии 9ef119ab
python3 -m unittest discover -s tools/loopback-matrix/tests -v
python3 tools/loopback-matrix/run_loopback.py \
  --jar-dir .local/server-jars --java .local/jdk25/bin/java \
  --workdir .local/loopback-matrix --owner-accepts-eula   # только после согласия владельца с EULA
```

Результат: `<workdir>/results.json`. Статусы: pass / fail / blocked; коды выхода 0 / 1 / 2.
Прохождение означает только: сервер дошёл до Done, проба вышла с 0, в логе есть «HorizonProbe joined the game», остановка по stop прошла вовремя. Движение, инвентарь, чат, ресурспаки и онлайн-авторизация не проверяются.
