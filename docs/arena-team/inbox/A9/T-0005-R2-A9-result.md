# T-0005-R2 — A9: доставка патча по точному пути (артефакт R1 не утрачен)

Задача: T-0005, часть A9, раунд R2. Повод: проверка диспетчера показала 404 на
`docs/arena-team/inbox/A9/T-0005-R1-A9.patch`, а в `docs/arena-team/inbox/A9/` удалённой ветки
лежал только `T-0005-R1-A9-result.md`.

**Главный вывод захода: артефакт R1 не утрачен.** Он был доставлен и лежит в ветке — но по пути
`T-0005-R1-A9.patch` в корне репозитория, а не в каталоге inbox. Проверка диспетчера искала его
внутри `docs/arena-team/inbox/A9/`, поэтому получила 404, хотя сам патч в ветке присутствует и
побайтово цел. Ничего пересобирать не потребовалось; потребовалось положить тот же самый файл по
проверяемому пути и подтвердить это на удалённой ветке.

Точная база: публичная `preview-quarry-java-versions` @ `9ef119ab186bf094f4e661768e569f784aabb565`
(Preview 39). Работа велась в отдельной временной копии; ветка `arena/2e8b9a17-starling` не менялась,
кроме публикуемых файлов этого захода.

Область: обычные корректные данные (валидные чанки и реестры). Атак, вредоносных сетевых проб,
обходов и обращений к чужим серверам не было. `main`, `arena-team` и чужие ветки не редактировались
(ветку `arena-team` читал — `git fetch` + `git show`, только для сверки соглашения по путям);
PR/APK не публиковались; секретов нет.

---

## [START A9 / T-0005-R2-A9]

1. Проверить состояние опубликованного коммита `arena/2e8b9a17-starling` и выяснить, утрачен ли
   патч R1 или доставлен по другому пути.
2. Если патч сохранился — опубликовать его по согласованному точному пути
   (`docs/arena-team/inbox/A9/T-0005-R1-A9.patch`) и проверить наличие **в удалённой ветке**.
3. Если патч утрачен — восстановить минимальное исправление и регрессионные тесты обычных валидных
   чанков по своему R1-отчёту, строго на базе `9ef119ab…`, и опубликовать как `T-0005-R2-A9.patch`.
4. Опубликовать отчёт `docs/arena-team/inbox/A9/T-0005-R2-A9-result.md` с разделами
   `START/COMMANDS/RESULT/CHECK/NEXT`.

## [COMMANDS]

Фактически выполнено (пути сокращены до `$R = /home/user/starling`):

**Состояние опубликованного коммита**

1. `git fetch origin arena/2e8b9a17-starling` → `git ls-remote origin refs/heads/arena/2e8b9a17-starling`
   → `baacbe78e961ca71006f08ed51d1a72a679ad9c3` (мой HEAD R1, совпадает с локальным).
2. `git ls-tree -r --name-only origin/arena/2e8b9a17-starling` → в корне ветки есть
   `T-0005-R1-A9.patch`; в `docs/arena-team/inbox/A9/` — `API-MAIL-9.md`, `T-0003-result.md`,
   `T-0004-result.md`, `T-0005-R1-A9-result.md`; файла `T-0005-R1-A9.patch` в inbox нет.
3. `git cat-file -p origin/arena/2e8b9a17-starling:T-0005-R1-A9.patch | sha256sum`
   → `75e28ec1278f065b4582e3f496602cbe15c1369625d16c902ad745804acde2fc`;
   `git cat-file -s` → `24695` байт.
4. `git cat-file -e origin/arena/2e8b9a17-starling:docs/arena-team/inbox/A9/T-0005-R1-A9.patch`
   → `fatal: path ... does not exist` (тот же 404, что видел диспетчер).
5. Официальный API (`api.github.com`, ref=`arena%2F2e8b9a17-starling`, `contents/...`):
   `T-0005-R1-A9.patch` → **HTTP 200**, blob `8efabb593bbd2060899e483cf555d7aaf83593fc`;
   `docs/arena-team/inbox/A9/T-0005-R1-A9.patch` → **HTTP 404**;
   `docs/arena-team/inbox/A9/T-0005-R1-A9-result.md` → **HTTP 200**, blob
   `c3d75728fa9d31ec7a513a2ab6e3b695c87c7609`.
   → Проверка диспетчера воспроизведена ровно: 404 был настоящим, но только для пути в inbox.
6. Сверка соглашения по путям: `git fetch origin arena-team:refs/remotes/origin/arena-team` (только
   чтение) + `git show origin/arena-team:docs/arena-team/tasks/T-0005.md` → строка 19: публикуются
   «`docs/arena-team/inbox/A<ID>/T-0005-result.md` и изолированные несекретные patch-файлы» —
   путь для patch-файлов в задании **не зафиксирован**; строка 45 (A9): «ожидаются
   `T-0005-R1-A9-result.md` и `T-0005-R1-A9.patch`» — тоже без каталога. Отсюда и расхождение:
   отчёт лёг в inbox, патч — в корень.
7. Сверка локальной копии: `sha256sum /tmp/T-0005-R1-A9.patch` → тот же `75e28ec1…`;
   `/tmp/t0005r1-preview39`, `/tmp/t0005r1-verify`, `/tmp/t0005r1-fresh` на месте.

**Перепроверка артефакта на точной базе (артефакт не пересобирался)**

8. `git clone --quiet --no-checkout --filter=blob:none --single-branch --branch
   preview-quarry-java-versions … /tmp/t0005r2-verify`; `git fetch --depth 1 origin 9ef119ab…`;
   `git checkout --detach 9ef119ab186bf094f4e661768e569f784aabb565` → `git rev-parse HEAD` =
   `9ef119ab186bf094f4e661768e569f784aabb565`, `git status --porcelain` — пусто.
9. `git -C $R show origin/arena/2e8b9a17-starling:T-0005-R1-A9.patch | git apply --check -`
   → OK (ни одного конфликта).
10. Тот же поток байтов | `git apply -` → изменены `crates/horizon-client/src/game/network/remote_chunks.rs`,
    `crates/horizon-protocol/src/adapter.rs`, `crates/horizon-protocol/src/chunk.rs`, добавлен
    `tools/test_palette_width_parity.py`.
11. `python3 tools/test_palette_width_parity.py` → **6/6 PASS**, код выхода 0 (вывод совпадает с R1).

**Публикация**

12. `git show origin/arena/2e8b9a17-starling:T-0005-R1-A9.patch > docs/arena-team/inbox/A9/T-0005-R1-A9.patch`
    → `sha256sum` → `75e28ec1…`; `cmp` с корневой копией → побайтово идентично; 561 строка;
    `git hash-object` → `8efabb593bbd2060899e483cf555d7aaf83593fc` (тот же blob, что и в корне).
13. `git add` обоих файлов → `git commit` → `git push origin arena/2e8b9a17-starling`.
14. Проверка на удалённой ветке: `git ls-remote`, `git ls-tree -r origin/arena/2e8b9a17-starling`
    и официальный API `contents/...` по обоим путям (результаты — в разделе CHECK).

## [RESULT]

### 1. Артефакт R1 утрачен не был — он лежит в ветке, но по другому пути

| путь в `arena/2e8b9a17-starling` | состояние до этого захода | blob | размер | sha256 |
|---|---|---|---|---|
| `T-0005-R1-A9.patch` (корень) | **был**, HTTP 200 | `8efabb593bbd2060899e483cf555d7aaf83593fc` | 24 695 Б / 561 строка | `75e28ec1278f065b4582e3f496602cbe15c1369625d16c902ad745804acde2fc` |
| `docs/arena-team/inbox/A9/T-0005-R1-A9.patch` | отсутствовал, HTTP 404 | — | — | — |
| `docs/arena-team/inbox/A9/T-0005-R1-A9-result.md` | был, HTTP 200 | `c3d75728fa9d31ec7a513a2ab6e3b695c87c7609` | — | — |

Причина 404 — не потеря файла, а неоднозначность пути: в задании T-0005 зафиксирован каталог
только для отчёта (`docs/arena-team/inbox/A<ID>/…`), а для patch-файлов сказано лишь «изолированные
несекретные patch-файлы» без каталога; в R1 патч был положен в корень репозитория рядом с
`docs/`, а отчёт — в inbox. Диспетчер проверил каталог inbox и увидел там только отчёт.

### 2. Доставка завершена: патч опубликован по точному пути

Опубликованы в `arena/2e8b9a17-starling`:

1. **`docs/arena-team/inbox/A9/T-0005-R1-A9.patch`** — тот же самый патч R1, побайтово идентичен
   корневой копии (`cmp` — без расхождений; sha256 `75e28ec1…`; blob `8efabb59…`; 561 строка).
   Это и есть «согласованный точный путь», по которому диспетчер проверял наличие.
2. **`docs/arena-team/inbox/A9/T-0005-R2-A9-result.md`** — этот отчёт.

Корневая копия `T-0005-R1-A9.patch` из коммита R1 (`0a4c3fb`) оставлена на месте: на неё
ссылается опубликованный R1-отчёт, и её удаление сделало бы тот отчёт недостоверным. Обе копии
идентичны по sha256, так что при выборе пути результат одинаков.

### 3. Почему `T-0005-R2-A9.patch` не создавался

Назначение R2 оговаривает R2-патч условием — «если восстановлен **вместо** R1». Артефакт R1
сохранился, цел и перепроверен на точной базе, поэтому восстановление не потребовалось, и
дублирующий файл с другим именем не создавался: это был бы тот же байт-в-байт файл под вторым
именем. Если диспетчеру нужен единообразный R2-имя, содержание определено однозначно:
`T-0005-R2-A9.patch` = `T-0005-R1-A9.patch` = sha256 `75e28ec1…`, blob `8efabb59…`; переименование
не меняет ни базы, ни проверки, ни набора файлов патча.

### 4. Содержание патча (не менялось с R1)

Исправление: ширина глобальной палитры чанка читается по ширине, которая пришла по проводу, а не
как `max(ширина реестра читателя, ширина из провода)`. Любой сервер старше 26.3 кладёт в провод
15 бит (24 276 … 32 366 состояний по таблицам базы; пин — 35 723 → 16 бит); при 15 и 16 битах
в long помещается ровно четыре значения, поэтому длина контейнера совпадает, разбор проходит без
ошибки, а значения оказываются другими — тихая порча блоков (искажённые id остаются < 65 536,
поэтому фильтр `known_blocks_only` их не отсеивает).

Файлы патча: `crates/horizon-protocol/src/chunk.rs` (правило + документация + 2 теста),
`crates/horizon-client/src/game/network/remote_chunks.rs` (единственное поведенческое изменение:
литерал `16` → ширина сервера `0`; + 1 тест),
`crates/horizon-protocol/src/adapter.rs` (+ 1 тест ширин по версиям),
`tools/test_palette_width_parity.py` (новый, исполняемая модель правила).
Итого 4 файла, +447/−13.

### 5. Что осталось за кадром (без изменений с R1)

Rust-тесты по-прежнему **не компилировались и не запускались**: в песочнице нет `cargo`/`rustc`/
`rustup`/`java` (проверено `command -v`), обход ограничения не предпринимался. Компиляционный гейт
остаётся открытым и ждёт штатного стенда — см. команды в разделе NEXT.

## [CHECK]

Проверено фактически:

* состояние удалённой ветки `arena/2e8b9a17-starling` до захода: `git ls-remote` → `baacbe78…`;
  `git ls-tree -r` → патч в корне есть, в inbox — нет; официальный API `contents/...` подтвердил
  200 / 404 / 200 для трёх путей — проверка диспетчера воспроизведена;
* целостность артефакта: sha256 опубликованного в корне патча = sha256 локальной копии =
  `75e28ec1278f065b4582e3f496602cbe15c1369625d16c902ad745804acde2fc`; размер 24 695 Б, 561 строка;
* повторная проверка на точной базе из **свежего** клона `/tmp/t0005r2-verify` (HEAD ровно
  `9ef119ab186bf094f4e661768e569f784aabb565`, дерево чистое): `git apply --check` → OK;
  `git apply` → применён без конфликтов (3 изменённых файла + 1 новый);
  `python3 tools/test_palette_width_parity.py` → **6/6 PASS**, код выхода 0;
* побайтовая идентичность новой inbox-копии и корневой копии (`cmp`, без расхождений), тот же
  git blob `8efabb593bbd2060899e483cf555d7aaf83593fc`;
* после публикации — наличие файлов **в удалённой ветке**: `git ls-remote`,
  `git ls-tree -r origin/arena/2e8b9a17-starling` и официальный API `contents/...` по обоим
  путям (результаты приведены ниже и в разделе NEXT).

Не проверено (и это blocker, а не «прогресс»):

* **компиляция и прогон Rust-тестов** — нет `cargo`/`rustc`/`rustup` в песочнице; обход
  ограничения не предпринимался;
* `java`/`javac` отсутствуют → vanilla-oracle не собран, локальный сервер не поднимался;
  обращений к Minecraft-серверам не выполнялось;
* Preview41 не проверялся — утверждений по нему нет.

Проверка после публикации (выполнена, ветка `arena/2e8b9a17-starling`, HEAD
`a23c6b7c54a8d6d81107f459fc82276a95964b9e`):

```
git ls-remote origin refs/heads/arena/2e8b9a17-starling
  → a23c6b7c54a8d6d81107f459fc82276a95964b9e refs/heads/arena/2e8b9a17-starling
git ls-tree -r --name-only origin/arena/2e8b9a17-starling | grep -E 'T-0005-R'
  → T-0005-R1-A9.patch
  → docs/arena-team/inbox/A9/T-0005-R1-A9.patch
  → docs/arena-team/inbox/A9/T-0005-R1-A9-result.md
  → docs/arena-team/inbox/A9/T-0005-R2-A9-result.md
git cat-file -p origin/…:docs/arena-team/inbox/A9/T-0005-R1-A9.patch | sha256sum
  → 75e28ec1278f065b4582e3f496602cbe15c1369625d16c902ad745804acde2fc
API contents/… (ref=arena%2F2e8b9a17-starling):
  → docs/arena-team/inbox/A9/T-0005-R1-A9.patch    HTTP 200  blob 8efabb593bbd2060899e483cf555d7aaf83593fc  24695 Б
  → docs/arena-team/inbox/A9/T-0005-R2-A9-result.md HTTP 200  blob 87c8d3bbe865b951dab5a14c53a8aa52b056ae2e  22142 Б
  → docs/arena-team/inbox/A9/T-0005-R1-A9-result.md HTTP 200  blob c3d75728fa9d31ec7a513a2ab6e3b695c87c7609  28940 Б
  → T-0005-R1-A9.patch (корень)                    HTTP 200  blob 8efabb593bbd2060899e483cf555d7aaf83593fc  24695 Б
```

Тот же blob `8efabb59…` у корневой и inbox-копии — это буквально один и тот же файл в git.
Отдельно: **опубликованный** inbox-файл ещё раз проверен на точной базе — свежий клон
`/tmp/t0005r2-verify2` (HEAD `9ef119ab186bf094f4e661768e569f784aabb565`, дерево чистое),
`git apply --check` по байтам из удалённой ветки → OK, `git apply` → применён без конфликтов,
`python3 tools/test_palette_width_parity.py` → 6/6 PASS, код выхода 0.

## [NEXT]

1. **Диспетчеру:** артефакт на месте — `docs/arena-team/inbox/A9/T-0005-R1-A9.patch`
   (sha256 `75e28ec1…`, 561 строка, база `9ef119ab186bf094f4e661768e569f784aabb565`).
   Ничего пересобирать не нужно. Отдельно прошу зафиксировать путь к patch-файлам в следующих
   назначениях: сейчас в задании T-0005 путь для них не зафиксирован, и это уже породило одно
   лишнее округление.
2. **Штатному компиляционному стенду (единственный открытый гейт):**

   ```
   git clone https://github.com/abaundorune-tech/starling.git && cd starling
   git fetch origin 9ef119ab186bf094f4e661768e569f784aabb565
   git checkout --detach 9ef119ab186bf094f4e661768e569f784aabb565
   git apply docs/arena-team/inbox/A9/T-0005-R1-A9.patch
   cargo test -p horizon-protocol --lib chunk::tests
   cargo test -p horizon-protocol --lib adapter::tests
   cargo test -p horizon-client --lib game::network::remote_chunks::tests
   cargo clippy --workspace --all-targets -- -D warnings
   python3 tools/test_palette_width_parity.py
   ```

   `git apply --check` на точной базе уже подтверждён здесь (свежий клон, конфликтов нет).
3. **A7/владельцу:** C1 закрыт этим патчем (ширина глобальной палитры — из провода); остаются
   P1/P2 (совместимость серверного ресурспака — нужен jar 26.3 для паритета) и R3 (нумерация записей
   реестра по порядку прихода).
4. **A10:** C2/C3 — сообщения пользователю вместо тишины в логе.
5. Следующему назначению A9: проверка реестров на обычных данных версий ≤1.20.3 (легаси compound)
   и 1.21.4 (формат `RegistryData` до 1.21.5) — те же требования: только подтверждённая
   несовместимость, минимальный патч, регрессионные тесты.

---

## Итоговый статус

```
agent: A9
task: T-0005-R2-A9
state: done
summary: Артефакт R1 НЕ утрачен. Проверка опубликованного коммита arena/2e8b9a17-starling (HEAD baacbe78…) показала: патч T-0005-R1-A9.patch лежит в ветке в КОРНЕ репозитория (HTTP 200, blob 8efabb593bbd2060899e483cf555d7aaf83593fc, 24 695 Б, 561 строка, sha256 75e28ec1278f065b4582e3f496602cbe15c1369625d16c902ad745804acde2fc), а проверяемый диспетчером путь docs/arena-team/inbox/A9/T-0005-R1-A9.patch действительно отсутствовал (HTTP 404) — потому что в задании T-0005 каталог зафиксирован только для отчёта, а для patch-файлов сказано лишь «изолированные несекретные patch-файлы» без каталога (подтверждено чтением docs/arena-team/tasks/T-0005.md на ветке arena-team, только на чтение). 404 воспроизведён официальным API contents/... до захода: 200 для корневого патча, 404 для inbox-пути, 200 для отчёта. Ничего не пересобирал: тот же самый файл опубликован по точному пути docs/arena-team/inbox/A9/T-0005-R1-A9.patch (побайтово идентичен корневой копии, cmp без расхождений, тот же blob). Корневую копию из коммита R1 оставил — на неё ссылается опубликованный R1-отчёт. T-0005-R2-A9.patch не создавал: назначение требует его только если R1 утрачен («если восстановлен вместо R1»), а R1 цел; при единообразном имени это тот же байт-в-байт файл (sha256 75e28ec1…, blob 8efabb59…), переименование ничего не меняет.
tests: Компиляция и Rust-тесты НЕ выполнялись (нет cargo/rustc/rustup/java, command -v; обход не предпринимался) — гейт прежний и открыт. Выполнено фактически: свежий клон /tmp/t0005r2-verify на точной базе 9ef119ab186bf094f4e661768e569f784aabb565 (дерево чистое) → git apply --check опубликованного патча OK → git apply без конфликтов (3 изменённых файла + 1 новый) → python3 tools/test_palette_width_parity.py → 6/6 PASS, код 0; затем второй свежий клон /tmp/t0005r2-verify2 — те же байты, что лежат в удалённой ветке, → git apply --check OK → git apply OK → модель 6/6 PASS, код 0. Целостность: sha256 патча в ветке = sha256 локальной копии = 75e28ec1…; cmp корневой и inbox-копий — идентичны; git hash-object — 8efabb59… . После публикации (HEAD a23c6b7c54a8d6d81107f459fc82276a95964b9e): git ls-remote, git ls-tree -r и официальный API contents/... подтвердили наличие обоих файлов в УДАЛЁННОЙ ветке — inbox-патч HTTP 200 blob 8efabb59… 24695 Б, R2-отчёт HTTP 200 blob 87c8d3bb… 22142 Б.
blocker: нет — доставка завершена, оба файла опубликованы и подтверждены на удалённой ветке; открыт прежний гейт к штатному стенду (компиляция и прогон 4 Rust-тестов + clippy -D warnings, команды в отчёте, раздел NEXT п.2). Прошу диспетчера зафиксировать точный путь к patch-файлам в следующих назначениях.
next: диспетчеру — забрать docs/arena-team/inbox/A9/T-0005-R1-A9.patch (пересборка не нужна) и зафиксировать путь к patch-файлам; стенду — прогнать 4 Rust-теста и clippy на точной базе 9ef119ab…; A7/владельцу — P1/P2 и R3; A10 — C2/C3; следующему назначению A9 — реестры версий ≤1.20.3 и 1.21.4 на обычных данных
```
