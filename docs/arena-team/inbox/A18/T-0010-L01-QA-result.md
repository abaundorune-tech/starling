# T-0010-L01-QA — A18 — lossless reference из pinned protocol.json 763/764

## START

- Задача: T-0010-L01-QA (QUEUE state=assigned, task_file docs/arena-team/tasks/T-0010.md). Выполнена только эта запись.
- Цель: независимо от A13 R1 сделать lossless reference из точных pinned protocol.json 763 (data/pc/1.20) и 764 (data/pc/1.20.2) и тест, который ловит пропущенные поля.
- Источники: PrismarineJS/minecraft-data, git blob `ded2ed27cd56818fef731b65738fbe6c7fe0893a` (763) и `e527ecd721cc4c07edc5e1d961daad4c576eeea3` (764), получены через `api.github.com` (blob API, base64).
- Работа в отдельной временной копии (`git archive` моей ветки `arena/1c7aa801-starling`), исходники ветки не менялись. Активный runtime, auth, ServerVersion, UI, 763 не трогались. PR/main/APK не делались.

## COMMANDS

1. `curl` blob API для двух blob SHA; декодирование base64.
2. Проверка: git blob SHA-1 совпал с запрошенным для обоих файлов; размеры 181249 и 188350 байт; SHA-256 `3b4fb262…765ad` (763) и `e038fd10…c004fc` (764).
3. Написан `tools/protocol-reference/extract_protocol_reference.py` (stdlib only): проверяет pinned байты/SHA, сохраняет полный разобранный документ (`document`), плоский индекс пакетов (state, direction, id, name, полное определение `packet_<name>`), counts, сравнение 763↔764. Ничего не сжимает и не заменяет на счётчики контейнеров.
4. Написан `tools/protocol-reference/tests/test_extract_protocol_reference.py` (unittest): 8 синтетических тестов всегда + 1 pinned-тест при `PROTO_763`/`PROTO_764`.
5. `python3 -m unittest discover -s tools/protocol-reference/tests` — синтетические тесты.
6. С переменными PROTO_763/PROTO_764 — полный прогон (pinned).
7. Генерация reference: `python3 tools/protocol-reference/extract_protocol_reference.py --p763 … --p764 … --out /tmp/…/ref.json`.
8. Патч `git diff` во временной копии, проверка `git apply --check` и `git apply` на чистой копии базы + повторный прогон тестов на ней.

## RESULT

- Pinned SHA/байты совпали для обоих файлов (проверено и git blob SHA-1, и SHA-256, и длина).
- Индекс пакетов:
  - 763: всего 176 записей; login/configuration/play = **170**; `missing_definitions = 0`; `empty_markers = 1` (`bundle_delimiter`, явно помечен, не скрыт).
  - 764: всего 197 записей; login/configuration/play = **191**; `missing_definitions = 0`; `empty_markers = 1`.
  - Сумма login/config/play = **361** — совпадает с ID-счётом A13 L01 (361/361).
- Сохранение: `document` в reference равен разобранному pinned JSON целиком для 763 и 764 (`==` True); каноническая запись совпадает. Контейнеры не сведены к счётчикам; 35 «container(число)» из A13 R1 здесь не появляются.
- Сравнение 763→764 (`compare_763_to_764`):
  - `same_id_changed` (тот же state/direction/name и тот же ID, другое определение): **login_start** (login/toServer, id 0). Изменение: `playerUUID` в 763 — `["option","UUID"]`, в 764 — `"UUID"` (обязательное поле).
  - `same_name_definition_changed` всего 11: login_start (id 0→0), advancements (105→108), entity_effect (108→110), game_state_change (31→32), login (40→41), map_chunk (36→37), nbt_query_response (102→105), respawn (65→67), scoreboard_display_objective (81→83), tile_entity_data (8→7), unload_chunk (30→31). Для всех перечисленных определения различаются в сырых JSON; ID сдвинуты. Это фиксируется, а не принимается как identity.
  - Только в 764 (23 записи): login/toServer `login_acknowledged`; configuration (toClient 9, toServer 6 имени, включая finish_configuration, registry_data и т. д.); play/toClient `chunk_batch_finished`, `chunk_batch_start`, `ping_response`, `start_configuration`; play/toServer `chunk_batch_received`, `configuration_acknowledged`, `ping_request`.
  - Только в 763: play/toClient `feature_flags`, `named_entity_spawn`.
- Артефакт reference (не коммитится, размер 525 167 байт): SHA-256 `c6f182d128acb4b7dfd72c54e7ad15817547bbad637e765c2380c1a2a0bba6d8`. Воспроизводится командой из шага 7 при тех же pinned blob.

## CHECK

Реально выполнено:
- Pinned 763/764: 9 тестов OK (8 синтетических + 1 pinned), 0 ошибок (запуск в чистой копии с патчем).
- `git apply --check` и `git apply` патча на чистом архиве базы — OK.
- Патч: SHA-256 `7a02ac24468509628c051f4d890abe6d58fbe0e6520e1b829f1355855a391b7e`, 12121 байт, файлы: `tools/protocol-reference/extract_protocol_reference.py`, `tools/protocol-reference/tests/test_extract_protocol_reference.py`.

Не проверено / ограничения:
- Это данные JSON-схем PrismarineJS, не сам vanilla-сервер и не Rust-модель. Wire-семантика, порядок байт и совпадение с реальным сервером не доказаны.
- Вложенные `switch`/`option` и named types сохранены как сырые JSON, но не интерпретированы; парсер Rust-схем не написан.
- Биомы не проверялись (это отдельный пункт L02-R2/L02-P3).
- Ни одного реального подключения/join, ни компиляции Rust, ни Android — не выполнялось и не заявляется.
- Тесты не выполнялись на других инструментах (только Python 3 stdlib в песочнице).
- Команда `git diff` внутри патча без бинарных файлов; reference JSON в патч не включён (525 КБ, воспроизводим генератором).

## NEXT

- Диспетчеру: принять/отклонить `T-0010-L01-QA.patch` по SHA-256 выше и воспроизвести reference командой генератора с pinned blob.
- Если нужен полный список nested-схем для L01, использовать `document` из reference, а не 35 сокращённых container counts A13.
- Для L03-QA (A7) и L03-P1 (A16): `same_id_changed` login_start (`playerUUID` option→required) и отсутствие login_acknowledged в 763 — учитывать как обязательные проверки.
- Ожидаю следующего задания.
