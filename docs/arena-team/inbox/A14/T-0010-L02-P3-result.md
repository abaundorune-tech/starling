# T-0010-L02-P3 — A14 — результат

## START
Задача из `T-0010.md` (секция `T-0010-L02-P3`): проанализировать регистровые данные 763 (Join Game, `dimensionCodec`) и 764 (Configuration, `registry_data`) по точным закреплённым `protocol.json`; подготовить синтетическую фикстуру для динамической карты ID→name с переставленными ID; проверить парсинг, round-trip, неизвестные имена и различие порядка получения 763/764. Auth и runtime не менять, 763 не активировать, реальные registry ID не утверждать.

Итог: **фикстура и тесты готовы и проверены. Реальные biome/registry ID не подтверждены и не утверждались.** Порядок получения 763/764 подтверждён содержимым pinned `protocol.json` только частично. Полный порядок фаз берётся из протокольной семантики, см. RESULT.

## COMMANDS
Очередь и задание прочитаны через API ветки `arena-team` (`gh api ... ?ref=arena-team`, raw). Запись `T-0010-L02-P3` в состоянии `sent`, агент A14, выполнена один раз.

Источники (SHA-256 проверены в сборщике, значения закреплены в коде):
```
pc/1.20/protocol.json      3b4fb2620f5d08927f94509ae028b475f7ef3bf2e7eb987af499d3ad632765ad
pc/1.20.2/protocol.json    e038fd10ee94a8395062034e6ad8aff6c989e7206b74906c3a04daebc7c004fc
dataPaths.json             3f898abb57813d08ae6510053a2705d993cacd78c0fe3188a7643786a0b28663
minecraft-data 3.120.0 npm tarball sha512 совпал (YIh9ph3L…)
```
Сборка и тесты (repo `tools/registry-map-1-20/`, ветка `p3` от R1-дерева `38e18c33…`):
```
python3 build_registry_p3.py <minecraft-data/data>   # exit 0, фикстура перезаписана идентично в чистом clone
python3 -B tests/test_registry_dynamic_p3.py         # exit 0, RESULT: PASS (25 проверок)
```
Мутации (в копиях, каждая запускалась отдельно):
- m1: порядок шагов 764 переставлен (finish до registry) → exit 1, FAIL F2.
- m2: named-корень закодирован как nameless → exit 1, FAIL A1 и A2.
- m3: динамическая карта заменена на фиксированный порядок индексов → exit 1, FAIL B1, D1, D2.

Не выполнялось: сеть за пределами allowlist, запуск сервера, вход клиента, сборка Rust, изменение `ServerVersion`, меню, Preview41, auth, runtime.

## RESULT

### Что проверено выполнением (Python test, exit 0)
- **A. NBT-корень**: синтетический реестр кодируется в named-режиме (763, пустое имя корня) и nameless-режиме (764). Значение после декода одинаковое. Чтение не в том режиме даёт другое значение или ошибку. Лишние байты отклоняются.
- **B. Динамическая карта**: из декодированного реестра строятся name→id и id→name. Совпадают с ожидаемой перестановкой фикстуры. Имена и ID уникальны, соответствие взаимно однозначное.
- **C. Round-trip**: name→id→name 8/8, id→name→id 8/8.
- **D. Фиксированная идентичность не принимается**: порядок «id = индекс в отсортированных именах» расходится с полученным реестром у 7 из 8 записей. Код использует карту из данных.
- **E. Неизвестное явно**: неизвестное имя → `UnknownName`, неизвестный ID → `UnknownId`, дубли ID/имени и запись без ID отклоняются. Молчаливого fallback нет.
- **F. Порядок получения**: 763 принимает реестр только в Join Game (`play.toClient.login` с `dimensionCodec`). 764 принимает только после `login_acknowledged`, `registry_data` и `finish_configuration` в фазе Configuration, до Join Game без кодека. Реестр после Join Game отклоняется, Join Game до `finish_configuration` отклоняется.

### Что следует из pinned `protocol.json` (статический анализ, не выполнение)
- 763 (`pc/1.20`): `play.toClient.login` содержит поле `dimensionCodec` типа `nbt`. Фазы configuration нет. `login.toServer` не содержит `login_acknowledged`.
- 764 (`pc/1.20.2`): `configuration.toClient.registry_data` содержит поле `codec` типа `anonymousNbt`. `login.toServer.login_acknowledged` есть. Join Game (`play.toClient.login`) не содержит `dimensionCodec`. Есть `play.toClient.start_configuration` и `play.toServer.configuration_acknowledged`.
- Разница типов `nbt` и `anonymousNbt` в `protocol.json` закреплена. Что именно значит «named/nameless root» для каждого типа, в pinned-источниках не написано. Тест A покрывает оба режима как явный параметр. Выбор режима для реального 763 **не подтверждён**.
- Порядок шагов login→ack→configuration→play в фикстуре задан протокольной семантикой. Pinned `protocol.json` подтверждает наличие пакетов, но не всю последовательность.
- Наблюдение, не относящееся к задаче: в 764 `login_start.playerUUID` имеет тип `UUID`, в 763 — `option UUID`. Auth не меняли, отмечаю только для L01.

### Синтетические данные
- Фикстура `fixtures/registry_dynamic_p3.json` (3354 B): 8 записей `synthetic:biome_a…h` с переставленными ID. Пометка `"synthetic": true`. Это **не** реальные ID Minecraft, и тест их не утверждает.

### Ограничения
- Реальный registry 763 и 764 не получен и не проверен. Приёмка P3 не означает совпадения с официальными ID.
- Порядок фаз 764 на живом сервере не проверялся.
- `build_registry_p3.py` читает `minecraft-data` из локального пути. Сеть не используется.

## CHECK
- Патч `T-0010-L02-P3.patch` (22461 B, sha256 `9f2227d2…`), коммит `a8a8ea81…`, дерево `6b766af3…`.
- Чистый clone коммита `a8a8ea81…`: тесты PASS, exit 0. Пересборка фикстуры сборщиком даёт 0 изменённых файлов.
- Наложение патча на базу R1 (`38e18c33…`): `git apply --check` OK, тесты exit 0.
- Наложение патча на базу R2 (`f8aa0a9f…`): `git apply --check` OK. Тесты на R2 не запускались.
- Мутации m1, m2, m3: каждая даёт exit 1.

Выполнено и отделено от статики: сборка фикстуры, 25 проверок теста, 3 мутации, clone-проверка, apply-проверка.
Статика: чтение `protocol.json` (типы, наличие пакетов, порядок фаз).

## NEXT
1. Для реального 763/764 нужен официальный источник NBT-корня и реального реестра (сервер `--reports` вне песочницы). Тогда синтетическую фикстуру заменить реальной, отдельным заданием.
2. Не активировать 763, не менять auth, runtime, ServerVersion, меню, Preview41.
3. Ждём следующего задания от диспетчера.

## Артефакты
- `docs/arena-team/inbox/A14/T-0010-L02-P3-result.md` (этот файл).
- `docs/arena-team/inbox/A14/T-0010-L02-P3.patch` (патч поверх R1 `38e18c33…`).
