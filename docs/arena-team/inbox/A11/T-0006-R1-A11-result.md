# T-0006-R1-A11 — три логических дефекта loopback-matrix

## START

- Задача от диспетчера: исправить три узких дефекта в tools/loopback-matrix/run_loopback.py. Только этот каталог. Патч поверх девяти патчей и T-0006-A11.
  1. Неверный или неполный UUID в строке логина приводил к исключению `ValueError` и к `internal fail` без нормальной фазы. Нужно: `login = false` без исключения.
  2. При ненулевом коде выхода из `stop` фаза `stop` была `true`. Нужно: `stop = false`.
  3. `tested = true` ставился до фактического запуска, и внешний `UsageError` тоже ставил `tested = true`. Нужно: до запуска и при usage-ошибке `tested = false`, остальные честные фазы сохранить.
- Тесты на локальных фикстурах. Без внешних серверов, EULA, реальной Java, PR, APK, main, секретов.
- Временная копия `/tmp/qa/t6/work`. База: девять патчей T-0005-R5 (`ee442952…`) + T-0006-A11 (`b24a3912…`).

## COMMANDS

1. Аудит кода до правок. Найдено: `uuid.UUID(u)` без обработки `ValueError` (строка регулярки из 36 символов может быть не hex); `server.wait()` без проверки rc, поэтому `stopped_cleanly = True` всегда; `result["tested"] = True` стоял до порта, мира и `Popen`; `check_loopback` для argv пробы выполнялся уже после запуска сервера; внешний `except UsageError` и `except Exception` в `main()` писали `tested = True`.
2. Дополнительно найдено при аудите: `Popen` не был обёрнут. Невыполнимая Java (файл без бита исполнения) ронял весь запуск с трассировкой вместо `fail` для кейса.
3. Правки в run_loopback.py:
   - `same_uuid()` возвращает `False` при `ValueError`. Login берётся через него.
   - `run_case()` оборачивает `_run_case()`. `UsageError` → `fail`, `tested` не меняется (остаётся `false`), фазы `null`. Прочие исключения → `fail` с `internal:`, без изменения `tested`.
   - Argv пробы и movement-пробы строятся и проверяются (`check_loopback`) до `Popen`.
   - `tested = True` ставится сразу после успешного `Popen`.
   - `Popen` в `OSError` → `fail` с `launch:`, `tested = false`, фазы `null`.
   - `stop`: `rc = server.wait(...)`, `stopped_cleanly = rc == 0`, код записывается в `checks.server_returncode`. Ветка «сервер уже вышел» тоже пишет код.
   - `main()`: убраны собственные `try/except`, результаты приходят из `run_case`.
4. Тесты: фикстура Java получила режим `STUB_MODE=stoprc` (код выхода 3 при `stop`). Добавлен класс `Defects` с 7 тестами.
5. `python3 -m unittest discover -s tools/loopback-matrix/tests -p 'test_*.py'` в рабочей копии: `Ran 50 tests … OK`.
6. Контроль: те же новые тесты против прежнего run_loopback.py (дерево T-0006-A11): `FAILED (failures=3, errors=2)` из 7. Не падают на старом коде только два теста (обрезанный UUID и blocked-кейс). Это ожидаемо, они фиксируют уже верное поведение.
7. Патч `T-0006-R1-A11.patch` (только tools/loopback-matrix; README дополнен описанием `tested` и `stop`). Применён `git apply --check` и `git apply` к дереву T-0006-A11 (`b24a3912…`), итог `0942561c…`. Тесты на результирующем дереве: `Ran 50 tests … OK`. Цепочка девять патчей → T-0006-A11 → R1 проверена от чистого `ee442952…`.
8. Реальный запуск инструмента без Java в среде: 14 `blocked` по `java`, `tested 0`, код выхода 2. Ничего не запускалось.

## RESULT

| Дефект | До | После |
|---|---|---|
| Неверный/неполный UUID в логине | `ValueError` → `internal fail`, фаза login не записана | `login = false`, `fail` с причиной `login`, остальные фазы записаны |
| `stop` с ненулевым кодом | `stopped_cleanly = True` | `stop = false`, `checks.server_returncode` = код |
| `tested` до запуска | `tested = True` до `Popen`; внешний `UsageError` ставил `True` | `tested = false` до `Popen`; usage, launch и внутренние ошибки до запуска дают `tested = false` |
| Невыполнимая Java | исключение и трассировка | `fail`, `reason` начинается с `launch:`, `tested = false` |

Новые тесты (класс `Defects`, 7 штук), все на локальных фикстурах:
- `test_malformed_uuid_in_login_line_is_login_false_not_an_internal_error`
- `test_truncated_login_uuid_is_login_false_not_an_internal_error`
- `test_nonzero_exit_from_stop_is_stop_false_with_the_code_recorded`
- `test_zero_exit_from_stop_is_stop_true`
- `test_java_that_cannot_be_launched_is_not_tested`
- `test_probe_usage_error_is_reported_before_launch_with_tested_false`
- `test_blocked_cases_are_not_tested`

Патч: docs/arena-team/inbox/A11/T-0006-R1-A11.patch.

## CHECK

Проверено мной:
- Дерево девяти патчей `ee442952…` (T-0006-A11 применяется, как и раньше).
- T-0006-R1-A11 применяется к `b24a3912…` без ошибок. Итог `0942561c…` совпадает с рабочей копией.
- `Ran 50 tests … OK` на рабочем дереве и на результирующем дереве.
- Новые тесты против старого кода: 5 из 7 падают, что подтверждает, что они реально ловят дефекты (см. COMMANDS, пункт 6).
- Реальный запуск с блокировками: 14 blocked по `java`, код 2.

Не проверено и не заявляется:
- Реального входа, реального сервера, реальной Java, cargo, JAR. Все `pass` в тестах получены от заглушек.
- Фаза `probe_exit` и остальные фазы на реальном probe не проверялись.
- Никаких сетевых игровых проверок, внешних серверов, EULA.

## Блокеры

Без изменений относительно T-0006-A11: нет Java 25, нет cargo/Rust, нет server.jar, нет подтверждения EULA владельцем.

## NEXT

Жду задания.
