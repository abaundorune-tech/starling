# T-0010-L03-QA — A7: независимая test-only модель перехода login → play для 763 и 764

Запись в `docs/arena-team/QUEUE.json` (ветка `arena-team`): `agent A7`, `task T-0010-L03-QA`,
`state sent`, `result docs/arena-team/inbox/A7/T-0010-L03-QA-result.md`,
`patch docs/arena-team/inbox/A7/T-0010-L03-QA.patch`. Задание:
`docs/arena-team/tasks/T-0010.md`, раздел «T-0010-L03-QA — A7».

## START

Получено RUN T-0010-L03-QA. Содержание слота: независимо (не повторяя сломанный внутренний патч
A16, у которого большинство строк диффа были без `+`) подготовить **чистый stand-alone Rust файл без
внешних зависимостей** — только тестовая модель; id пакетов 763 `[0,1,2]`, 764 `[0,1,2,3]`,
clientbound `[0..4]`; **два отдельных** перехода — читающая сторона и пишущая; 763 `LoginSuccess`
сразу в Play без ACK, 764 `LoginSuccess`/`ACK → Configuration` и `finish → Play`, с точным порядком
в обе стороны; реальный `ClientSession` — отдельно, как описание фактического API источника, без
интеграции; плюс независимые Python-assertions по закреплённым source blobs; `rustc --test` — только
если компилятор доступен; явно не утверждать компиляцию, если её не было. Только test-only артефакты,
auth не тронут, полноценную L06 не запускать.

Что здесь «независимо»: числа взяты не из модели A16 и не из активного кода, а из двух закреплённых
`protocol.json` — и проверены по их git blob hash, вычисленному мной по скачанным байтам.

## COMMANDS

```bash
# 1. источник: два закреплённых protocol.json (api.github.com — разрешённый хост)
BLOB763=ded2ed27cd56818fef731b65738fbe6c7fe0893a      # data/pc/1.20/protocol.json    (763)
BLOB764=e527ecd721cc4c07edc5e1d961daad4c576eeea3      # data/pc/1.20.2/protocol.json  (764)
for s in $BLOB763 $BLOB764; do
  curl -s "https://api.github.com/repos/PrismarineJS/minecraft-data/git/blobs/$s" |
    python3 -c 'import base64,json,sys; sys.stdout.buffer.write(base64.b64decode(json.load(sys.stdin)["content"]))'
done                                   # -> raw/protocol-763.json, raw/protocol-764.json

# 2. provenance: пересчёт blob hash и sha256 по фактическим байтам
python3 -c 'import hashlib;d=open("raw/protocol-763.json","rb").read();print(hashlib.sha1(b"blob %d\0"%len(d)+d).hexdigest(),hashlib.sha256(d).hexdigest(),len(d))'

# 3. артефакты (отдельная временная копия, в inbox активного дерева ничего не писалось руками)
#    l03_state_model.rs      модель: таблицы id + две машины переходов + 13 #[test]
#    l03_reference_check.py  сверка модели с источником (raw) или со snapshot (stdlib, без сети)
#    l03_source_snapshot.json  выжимка из тех же двух blob'ов с записанными хэшами
python3 l03_reference_check.py --data763 raw/protocol-763.json --data764 raw/protocol-764.json
python3 l03_reference_check.py                 # тот же файл, но без исходных байт: режим snapshot
python3 mutate.py                              # 9 мутантов против гейтов reference-проверки

# 4. патч — через git diff --no-index (как требует слот), и обязательный проход git apply --check
mkdir -p work/a/docs/arena-team/inbox/A7/T-0010-L03-QA work/b/docs/arena-team/inbox/A7/T-0010-L03-QA
cp art/* work/b/docs/arena-team/inbox/A7/T-0010-L03-QA/
(cd work/b && git diff --no-index --src-prefix=a/ --dst-prefix=b/ ../a docs > T-0010-L03-QA.patch)
git worktree add --detach /tmp/a7-l03qa/apply 9ef119ab186bf094f4e661768e569f784aabb565
cd /tmp/a7-l03qa/apply && git apply --check ../../T-0010-L03-QA.patch && git apply ../../T-0010-L03-QA.patch

# 5. чего здесь запустить НЕЛЬЗЯ
which rustc cargo                  # -> нет ни того, ни другого; rustc --test НЕ выполнялся
```

## RESULT

Патч добавляет три файла и только три, все в моём inbox (ничего активного, никакого `crates/`):

| файл | строк | sha256 |
| --- | --- | --- |
| `docs/arena-team/inbox/A7/T-0010-L03-QA/l03_state_model.rs` | 805 | `31d9eb6ad6ded8de4fb55059ee0c790b41fdfeda658be37aed25ea50d3655fce` |
| `docs/arena-team/inbox/A7/T-0010-L03-QA/l03_reference_check.py` | 271 | `733b7b202d7ac68b12679dfde346966ce374523e9ecd73b562642608ffa5d8d9` |
| `docs/arena-team/inbox/A7/T-0010-L03-QA/l03_source_snapshot.json` | 91 | `a1f943cc698bc4374291be7736f4910b787c4fd2d78a8fff47fd6ef71ed45481` |

Сам патч (`sha256 36185be8a949523fa1a8fb24d774f391492af8fa21fa3b588168d102ccd176f0`): 1185 строк,
**3 хунка, 1167 строк `+`, 0 строк `-`**, три `new file mode` и три `--- /dev/null`
— то есть это обычные add-диффы, а не текст, где у половинок строк потерян `+` (болезнь A16-P1).

### Что сказала сверка с источником (режим raw, 29 проверок, 0 падений)

* Провенанс подтверждён по фактическим байтам: blob763 → sha1
  `ded2ed27cd56818fef731b65738fbe6c7fe0893a` (совпал с закреплённым), sha256
  `3b4fb2620f5d08927f94509ae028b475f7ef3bf2e7eb987af499d3ad632765ad`, 181249 байт; blob764 → sha1
  `e527ecd721cc4c07edc5e1d961daad4c576eeea3`, sha256
  `e038fd10ee94a8395062034e6ad8aff6c989e7206b74906c3a04daebc7c004fc`, 188350 байт.
* **763 login serverbound = ровно [0,1,2]**: `login_start`, `encryption_begin`, `login_plugin_response`.
  `login_acknowledged` в 763 **нет ни под каким id** — то, из-за чего первая модель A16 была отклонена.
* **764 login serverbound = [0,1,2,3]**, где `3 → login_acknowledged`.
* **clientbound login = [0..4] в обеих версиях и одними теми же именами**: `disconnect`,
  `encryption_begin`, `success`, `compress`, `login_plugin_request` (`success` — это то, что активный
  адаптер называет `LOGIN_FINISHED`).
* **У 763 нет конфигурации как фазы**: в документе нет ключа `configuration` (только `types`,
  `handshaking`, `status`, `login`, `play`). В 764 он есть: clientbound `0..8`, serverbound `0..5`, а
  `finish_configuration` в 764 — это **2 в обе стороны**, тогда как активный адаптер нумерует его 3
  (`ids.rs:67`, `ids.rs:114`). Это отдельная ловушка интеграции, не выдумка: разные числа.

### Модель

`l03_state_model.rs` — один файл, без `use`, без `extern crate`, без `horizon_protocol` (проверяется
гейтом: в коде не встречается ни одного пути crate, кроме `super::`). Внутри:

* таблицы id (`LOGIN_CLIENTBOUND_763/764`, `LOGIN_SERVERBOUND_763/764`,
  `CONFIGURATION_CLIENTBOUND_764/SERVERBOUND_764`, пустой `CONFIGURATION_763`) — 763 и 764 записаны
  **разными** таблицами намеренно, чтобы нельзя было «удлинить 763» правкой одной общей строки;
* `enum Phase { Handshake, Status, Login, Configuration, Play }` с `phase_number()` по нумерации
  реального `to_u8` (`session.rs:24`);
* **две отдельные машины**: `Reading` (что пришло от сервера) и `Writing` (что уходит), каждая со своим
  `phase()`, `receive_login/receive_configuration` и `send_login/send_configuration`; `Refusal::Unknown`
  для id, которого в этом релизе нет, и `Refusal::OutOfOrder` для пакета, который существует, но не
  сейчас (с указанием, что должно предшествовать);
* `Connection` над ними — хранитель **порядка обеих сторон**:
  * 763: `read(2 success)` оканчивает login — переводит **обе половины** в `Play`, потому что после
    него клиенту в 763 нечего отправлять; `send(3)` → `Unknown` (ack в 763 не существует);
  * 764: `read(2 success)` оставляет обе половины в `Login`; `send(3 login_acknowledged)` требует,
    чтобы success был прочитан (иначе `OutOfOrder`), и переводит **обе** в `Configuration`;
    `read_configuration(2)` → читающая в `Play`, `send_configuration(2)` → пишущая в `Play`;
* `ordinary_trace()` печатает обычный вход каждой версии: 763 — три события, 764 — шесть;
* 13 `#[test]`: таблицы (3), поведение 763 (3), поведение 764 (4), трассы и разрыв соединения (3).

Реальный `ClientSession` описан в шапке файла как anchor и **не интегрирован**: `lib.rs:44`
(`pub enum State`), `adapter/session.rs` — `pub struct Session` :44, `reading()/writing()` :99/:102,
приватные `set_reading/set_writing` :105/:108, `clientbound()` :130 (двигает только читающую:
`Login + login::clientbound::LOGIN_FINISHED → Configuration`, `Configuration +
configuration::clientbound::FINISH_CONFIGURATION → Play`, `Play + play::clientbound::START_CONFIGURATION
→ Configuration`), `serverbound()` :205 (двигает только пишущую: `Login +
ids::login::serverbound::LOGIN_ACKNOWLEDGED (=3, ids.rs:50) → Configuration`,
`Configuration + configuration::serverbound::FINISH_CONFIGURATION → Play`); зеркало
`adapter/client_session.rs` — `pub struct ClientSession` :70, `new` :167, `reading/writing` :216/:219,
`serverbound(id, payload)` :225, `clientbound(body)` :297, и его собственный тест :1155-1171, который
проходит `LOGIN_FINISHED → (reading Login, writing Configuration)`, затем `LOGIN_ACKNOWLEDGED`, затем
`finish_configuration` = 3 в обе стороны → `(Play, Play)`.

Из этого прямо следует вывод слота: **активный код живёт в «нативной» форме, где каждая половина
переходит своим событием, и ни 763, ни 764 этой форме не соответствуют** — в 763 переход делает одно
принятое событие и ack не существует вовсе, в 764 переход делает одно отправленное событие, а
`finish_configuration` там 2, а не 3. Плюс: в базе 763 вообще не является известной версией —
`adapter.rs:82` перечисляет 14 версия от `Current` до `V1_20_2`, а тест `adapter.rs:533` закрепляет
`ServerVersion::from_protocol(763) == None`. Любая L06-интеграция обязана менять этот тест осознанно;
сейчас 763 нельзя даже назвать.

### Проверка reference-скрипта

`l03_reference_check.py` — stdlib, без сети. Два режима, и они не подменяют друг друга:

* **raw** — оба `protocol.json` на месте, их байта хэшируются в закреплённые blob sha1 и sha256,
  таблицы модели сравниваются с источником: **29 проверок, 0 падений**;
* **snapshot** — исходных байт нет, сравнивается с `l03_source_snapshot.json` (выжимка из тех же
  blob'ов с записанными хэшами и датой вывода): **24 проверки, 0 падений**, и скрипт печатает, что это
  более слабое утверждение.

`mutate.py` (временный инструмент, в патч не входит) прогоняет 9 мутантов модели: добавить ack в 763,
сдвинуть id конфигурации, дать 763 конфигурацию, переименовать пакет, убрать переход пишущей половины,
сменить текст отказа, удалить guard на success, перевернуть предикат фазы, удалить один тест —
**9/9 пойманы**, каждый тем гейтом, который должен.

## CHECK

* `git apply --check` и `git apply` патча на чистом дереве `9ef119ab186bf094f4e661768e569f784aabb565`:
  ok; после применения все три файла побайтно равны источникам (`cmp`); тот же `--check` проходит на
  втором чистом дереве и на кончике моей ветки `aa4b58c4` (патч только добавляет файлы).
* `python3 l03_reference_check.py` в применённом дереве: raw 29/29 ok, snapshot 24/24 ok, 0 падений.
* `python3 mutate.py` против применённого дерева: 9 мутантов, 0 выживших.
* Структура Rust-файла проверена AST (tree-sitter-rust): парсится без `ERROR`/`MISSING`-узлов,
  805 строк, 13 `#[test]`, ни строки длиннее 100 символов, только ASCII, баланс `{}` и `()` = 0;
  все вызовы методов разрешаются внутри файла; поля литералов `Refusal::*` соответствуют перечислению;
  все семь таблиц объявлены и используются.
* НЕ выполнялось здесь: `rustc --test` (ни `rustc`, ни `cargo` в песочнице нет) — то есть **13 тестов
  модели не запущены**, они написаны и статически проверены, но компиляции не видели. Сеть не
  использовалась кроме api.github.com за двумя закреплёнными json; никаких серверов, никакого входа,
  никаких фикстур-симуляций соединения; auth и активный код не изменены; 763 не активирована; L06 не
  запускалась; PR/APK/main нет.

## NEXT

Жду следующей команды. Полезное диспетчеру:

1. На стойке: `rustc --edition 2021 --test l03_state_model.rs && ./l03_state_model` (в репозитории
   edition 2024 — там проходит и та же команда без `--edition`). Если тесты падут, вывод покажет,
   какая из половин перепутана; сама модель этого отсюда не утверждает.
2. Для A16 (L03): числа и порядок взяты из того же источника, что и в этой модели; конкретные расхождения
   с «нативной» формой — `finish_configuration` 2 против 3 и отсутствие ack в 763 — стоит зафиксировать
   в его таблице до того, как патч снова пойдёт на компиляцию.
3. Для L06: прежде чем интегрировать переход, нужен ответ, кто такой 763 в `ServerVersion`
   (`adapter.rs:82`, `:533`) — это осознанное изменение закреплённого теста, а не побочный правки.
4. Биомы остаются непроверенными (по записи A14 L02/R1 и R2), так что реальным входом эти артефакты
   считать нельзя: они закрывают только вопрос «штатного» перехода login → play.
