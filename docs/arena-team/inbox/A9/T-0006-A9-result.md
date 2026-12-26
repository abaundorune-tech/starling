# T-0006-A9 — A9: продуманное переключение версий (Mobile UX реального экрана Server Version)

Задача: T-0006, часть A9. Улучшить реальный экран Multiplayer version picker поверх принятой
цепочки A7 R1–R4 / A8 R2 / A9 R3 / A10 R1,R4 / A11 R1, меняя только
`crates/horizon-client/src/multiplayer.rs` и `crates/horizon-client/src/title/tests.rs`.

Ключевые требования выполнения: выбранный режим и его статус видны; Auto/Native/Manual понятны;
удобный список; навигация пальцем и клавиатурой; подтверждение и Reset; случайное изменение
недопустимо; поиск/группировка — только при реальной интеграции без новой зависимости; API
`version_select` и resolver не менять; новые i18n-ключи перечислить как контракт A10; никаких
фальшивых «протестированных» версий; база — публичный `9ef119ab186bf094f4e661768e569f784aabb565`
плюс ровно девять патчей из manifest T-0005-R5-A11; Preview41 не откачивается; результаты —
только patch и result в `docs/arena-team/inbox/A9/` на `arena/2e8b9a17-starling`; без PR/APK.

---

## [START A9 / T-0006-A9]

1. Восстановить точную базу: публичный `9ef119ab…` + девять canonical-патчей из manifest
   T-0005-R5-A11, сверить дерево с manifest (`ee442952…`) побитно.
2. Разобрать текущий экран: `Screen::Version`, `version_select::menu/selected_row/selection/
   chosen/set_chosen/clear_chosen`, геометрию (`version_area/content/row_at`), footer, клики,
   стрелки/Enter, scroll, озвучку (narration/narratable), маршрутизацию title.rs
   (`arrow_key` → `arrow`, `confirm` → `confirm`, Tab → `tab_dir`, текстовые поля →
   `focused_text`).
3. Спроектировать pending-модель так, чтобы **ни одна** сигнатура, которую зовёт
   неизменяемый `title.rs` (`arrow`, `confirm(&self)`, `tab_dir`, `escape`, `buttons`,
   `wheel/drag/release`, `has_fields`, `focused_text`), не изменилась.
4. Реализовать: удержание выбора до подтверждения, явные Apply/Cancel/Reset, статусную строку,
   различимую подсветку удержанной строки, Tab по футеру, озвучку статуса.
5. Переписать/добавить тесты в разрешённых файлах; проверить всё, что проверяемо без
   компилятора; собрать patch; опубликовать patch + отчёт.

## [COMMANDS]

Фактически выполнено (временная копия `/tmp/t0006-base`):

1. База: `git fetch`; `git clone … --filter=blob:none`; `git fetch --depth 1 origin
   9ef119ab186bf094f4e661768e569f784aabb565`; `git checkout --detach 9ef119ab…`; последовательно
   `git apply --check` + `git apply` для девяти патчей из manifest (A7 R1–R4, A8 R2, A9 R3,
   A10 R1/R4, A11 R1, извлечены из remote blob'ов, sha256 всех девяти совпали с manifest);
   `git write-tree` = `ee442952ba746a7bd39f728e2ab2bd32f1b4d8cb` — **точное совпадение** с
   manifest.
2. Чтение базы: `crates/horizon-client/src/multiplayer.rs` (вариант `Version`, draw 1455+,
   `version_step` 1727+, `confirm`, click-arms, `buttons` 940+, `version_label/version_note/
   version_button_label`, `tab_dir`, геометрия 438–530), `net/version_select.rs` (публичный
   контракт: `Entry{request,selectable,matches,protocol}`, `Refusal`, `Decision`, `Origin`,
   `menu`, `selected_row`, `selection`, `chosen`, `set_chosen`/`clear_chosen`/`remember`,
   `lock_store`; файл не менялся), `title.rs` (маршрутизация: `arrow_key` 3377, `confirm`→
   `screen.confirm()` при `&self.mode`, Tab 3233, `caret_field` 3888, `escape` 3777,
   `Button` 505), `title/tests.rs` (Fixture, паттерны тестов), деривы (`Screen` = Clone+Debug,
   **не Copy**; `Cell` в `ConfirmDelete` — модель для изменяемого состояния без `&mut`).
3. Правки — только `multiplayer.rs` и `title/tests.rs` (см. [RESULT]); `net/version_select.rs`
   и все прочие файлы не тронуты (`git diff --stat` = 2 файла).
4. Проверка синтаксиса без компилятора: `tree-sitter` + грамматика Rust
   (`pip install tree-sitter tree-sitter-rust`; rustc/cargo в стенде нет, см. CHECK) — парс
   `multiplayer.rs`, `title/tests.rs` и контрольного нетронутого `net/version_select.rs`:
   **0 ERROR-узлов** во всех трёх; сырой баланс скобок изменённых файлов — `{}` 0, `()` 0,
   `[]` 0 (дельты).
5. Скрипт-сверка идентификаторов добавленного кода против определений крейта: все
   используемые функции/константы разрешаются (`format_translation` — импорт `crate::text`
   строкой 7 `multiplayer.rs`; `version_label/version_word/version_status/version_pending_row`
   определены в том же модуле; `lock_store` — `pub(crate)` в `version_select.rs`).
6. Сборка патча: `git diff > T-0006-A9.patch`; проверка на **точной базе**: `GIT_INDEX_FILE`
   указывает на временный индекс, `git read-tree ee442952…`, `git apply --cached --check` → OK;
   `git apply --cached`; `git write-tree` =
   `2e06694b013fd44097ba48bfedaec419f20e73a7`; `git diff 2e06694b… --stat` на рабочем дереве —
   пусто (дерево патча == рабочему дереву); `git apply --numstat` — только 2 разрешённых файла.
7. Проба компилятора (честная попытка снять blocker): `cargo`, `rustc`, `rustup`, `java` —
   отсутствуют; `apt-get update` — deb.debian.org не в allowlist песочницы; npm-пакет `rustc`
   (реальный tarball скачан и разобран) — это **загрузчик** с `static.rust-lang.org` (в
   allowlist нет); pypi `rustup` 1.29.3 — wheel только с rustup-прокси (тот же заблокированный
   источник); npm `@ai-ecoverse/wasi-rustc` (tarball скачан, 64 МБ) — rustc **в wasm**
   (хост `wasm32-wasip1-threads`, цель компиляции `wasm32-wasip1`, std только для wasm) —
   нативную сборку крейта не даёт. Компиляция не выполнена; блокер честно зафиксирован.
8. Публикация: локальная ветка была на базовом коммите `65af189`, удалённая
   `origin/arena/2e8b9a17-starling` = `4c0af50` (коммиты прошлых раундов); все 9 локальных
   untracked-дубликатов опубликованных файлов сверены с удалёнными blob'ами **sha256-в-sha256**
   (совпадение полное), дубликаты сняты, `git merge --ff-only origin/arena/2e8b9a17-starling`
   → fast-forward `65af189…4c0af50`; затем добавлены только два новых файла этого этапа.

## [RESULT]

### 1. Модель поведения (pending-choice / confirmation)

Состояние `Screen::Version { scroll, pending: Option<String>, armed: bool }` — всё
странично-локальное, `version_select` хранит только подтверждённый выбор (API и resolver не
тронуты; `confirm()` остался `&self`, поэтому `title.rs` не менялся).

* **Строка списка** — тап или стрелка **удерживает** строку (`pending`), ничего не записывается:
  `set_chosen` из клика по строке больше не вызывается вообще. Тап по строке, которая уже
  «в силе», — «оставить как есть»: удержание сбрасывается. Refused-строки инертны, как и было.
* **Статус всегда виден** — строка под заголовком: при удержании
  «Selected: {метка строки}; Apply to use it» (белым), в покое — «In force: {текущий режим}»
  (серым), где `{текущий режим}` — тот же словарь, что у кнопки списка (Auto / имя релиза /
  Refused); это же — сообщение экрана для диктора, и озвучиваемый список помечает удержанную
  строку, когда она есть, иначе строку «в силе».
* **Различимая подсветка**: строка «в силе» — существующая заливка + тег `Current`; удержанная —
  полая белая рамка (1 px) + тег `Selected`. Две отметки никогда не совпадают на одной строке.
* **Apply** (новая кнопка, id 63, включена только когда удержано **реальное изменение**) —
  `set_chosen(удержанного)`; страница **остаётся открытой**, отметка «Current» и статус
  переключаются на записанное (визуальное подтверждение); удержание считается отработанным.
* **Enter** — клавиатурный Apply (тот же эффект, страница остаётся); без удержания Enter не
  делает ничего и не покидает страницу.
* **Cancel** (id 61, теперь `gui.cancel`, всегда активна) и **Escape** — уход со страницы без
  записи: удержание умирает со страницей, записанный выбор стоит, как и раньше.
* **Reset** (id 62, активна, когда есть что отменять) — двухступенчатый:
  1) при удержании — сбрасывает удержание и остаётся (записанное не трогает);
  2) без удержания при наличии записанного выбора — первый пресс **вооружает** (надпись кнопки
  меняется на «Confirm reset?»), второй пресс стирает выбор и уходит на список; любой другой
  пресс (строка/Cancel) снимает вооружение. Случайно стереть выбор одним тапом нельзя.
* **Клавиатура**: стрелки ходят по selectable-строкам (от удержанной, иначе от «в силе», иначе
  с конца/начала), удерживают соседа и держат строку в прокрутке; шаг на строку «в силе»
  сбрасывает удержание; Tab ходит по футеру Cancel → Reset → Apply → мимо (Shift+Tab назад,
  «ниоткуда» — на последнюю) — новый arm `tab_dir` для страницы версии.
* **Автоприменение везде убрано**: раньше тап/стрелка/Enter писали выбор немедленно, Reset
  стирал мгновенно — теперь запись только через Apply/Enter (подтверждение), стирание — через
  два пресса Reset.

### 2. Что изменено (2 файла, patch `T-0006-A9.patch`)

`crates/horizon-client/src/multiplayer.rs` (+570/−100):
вариант `Version` (два новых поля + документация), константа `VERSION_APPLY = 63`; хелперы
`version_word` (вынесен из `version_button_label`), `version_pending_row` (строка удержания,
«нет изменения» если это строка «в силе»), `version_status` (статусная строка, общая для draw и
narration); `buttons` — футер Cancel/Reset/Apply (x = (w−308)/2, три кнопки по 100);
`narration` — статус в сообщении экрана; draw — статусная строка, полая рамка и тег
удержанной строки, озвучка удержания; `version_step` — удержание вместо записи; `confirm` —
Enter-Apply; click-arms — удержание строки, двухступенчатый Reset, Apply, Cancel без записи;
`tab_dir` — ходьба по футеру; конструктор `version()` — новые поля; тесты (см. ниже).

`crates/horizon-client/src/title/tests.rs` (+62/−0): новый тест
`the_title_confirms_the_version_page_held_row` — title-уровневая связка: открытие страницы
кнопкой футера (кнопка ищется по префиксу, устойчиво к `HORIZON_SERVER_VERSION`), стрелка
удерживает `native`, `chosen()` пуст, Enter записывает и остаётся, Escape возвращает список;
guard `version_select::lock_store()` + очистка в конце.

Тесты `multiplayer.rs` (`mod tests`, тот же guard `VersionChoice`):
переписаны под новую модель `the_version_page_leaves_and_forgives` (сетка футера 3 кнопки
59/163/267×212, Cancel-семантика, Enter без удержания), `a_press_of_a_version_row_holds_it_for_apply`
(было `…_selects_that_protocol`: тап не пишет, Apply пишет, отметка следует, мимо-тапы не
держат), `the_pads_arrows_walk_the_version_rows` (стрелки держат, Enter пишет, ходьба
продолжается от «в силе»); добавлены `reset_asks_before_it_forgets` (инертный Reset, сброс
удержания, вооружение/подтверждение/стирание, снятие вооружения строкой и Cancel),
`a_press_on_the_row_in_force_drops_the_hold`, `leaving_without_applying_changes_nothing`
(Escape/Cancel/вооружённый Reset+Escape не пишут), `tab_walks_the_version_footer`;
без изменений `the_version_rows_line_up`, `the_server_list_opens_the_version_page_on_its_default`.

### 3. Контракт i18n для A10 (новые ключи — ровно 5)

| ключ | английский fallback | где |
|---|---|---|
| `horizon.multiplayer.version.apply` | `Apply` | кнопка записи удержанной строки |
| `horizon.multiplayer.version.pending` | `Selected` | тег удержанной строки справа |
| `horizon.multiplayer.version.status.pending` | `Selected: %s; Apply to use it` | статусная строка при удержании; `%s` — метка строки (`version_label`) |
| `horizon.multiplayer.version.status.inforce` | `In force: %s` | статусная строка в покое; `%s` — `version_word(selection())` (Auto/имя релиза/Refused) |
| `horizon.multiplayer.version.reset.confirm` | `Confirm reset?` | вооружённая надпись Reset |

Переиспользованы без изменений: `gui.cancel` (ванильный, уже используется в крейте), а также
существующие `horizon.multiplayer.version.{title,note,auto,native,unknown,current,reset,
button,auto.short,refused.short,auto.note,native.note,proven.note,unproven.note,
unsupported.note,refused.note}`. В lang-файлы ничего не добавлялось (запрещено задачей).

### 4. Поиск и группировка — не добавлены (осознанно)

Список — 14 строк (Auto, Native, 12 релизов; refused-строка появляется только при refusal «в
силе»). Фильтр потребовал бы новое текстовое поле и фокус-путь (`focused_text`/`has_fields`/
`focused_box` — технически возможны только в разрешённых файлах, но) **фильтрацию `menu()`,
которая сдвигает индексы строк и ломает инвариант «добавление строки не двигает остальные»,
разделяемый `selected_row`, `version_row_at`, геометрией и принятыми тестами**; группировка —
та же проблема индексов. Честная интеграция без риска регрессий в принятой цепочке не
усматривается — не добавлено (правило задачи: только при реальной интеграции).

### 5. Метаданные патча

* База: `9ef119ab186bf094f4e661768e569f784aabb565` + девять manifest-патчей → дерево
  `ee442952ba746a7bd39f728e2ab2bd32f1b4d8cb` (совпадение с manifest точное).
* `T-0006-A9.patch`: 49 215 байт; sha256
  `598e507ec6cc508c557db8397ad58d74f504d0bc6d9c8da036b2b0e69fc6cee2`; git blob
  `7e605c297135dd11c914b038830078da312c0b85`; `git apply --numstat`:
  `crates/horizon-client/src/multiplayer.rs +570/−100`,
  `crates/horizon-client/src/title/tests.rs +62/−0` — других файлов нет.
* Дерево после применения патча на точную базу: `2e06694b013fd44097ba48bfedaec419f20e73a7`.
* Новых зависимостей нет; `version_select.rs` и resolver не тронуты; фальшивых версий/статусов
  нет — метки proven/unproven и отказ-строки рисуются как раньше, дисклеймер страницы
  («Not tested means no proof…») сохранён.

## [CHECK]

Реально проверено:

1. База воспроизведена побитно: 9/9 sha256 патчей совпали с manifest, дерево базы
   `ee442952…` == manifest (tree ID).
2. `git apply --cached --check` патча на временный индекс, прочитанный из `ee442952…` — OK;
   итоговое дерево `2e06694b…`; `git diff 2e06694b…` рабочего дерева — пусто.
3. `git apply --numstat` — только `multiplayer.rs` и `title/tests.rs`.
4. Синтаксис: tree-sitter Rust — 0 ERROR-узлов в обоих изменённых файлах (контрольный
   нетронутый `version_select.rs` — тоже 0); баланс скобок 0/0/0.
5. Сверка идентификаторов добавленного кода по определениям крейта — все разрешаются;
   все вызовы `version_select` соответствуют его неизменному публичному API
   (`menu`, `selected_row`, `selection`, `chosen`, `set_chosen`, `clear_chosen`,
   `Entry::request/selectable`, `lock_store`).
6. Публикация: fast-forward `65af189…4c0af50` после побайтовой сверки 9 опубликованных ранее
   файлов; в коммит вошли только два новых файла.

**Блокер (честно): компиляция не выполнялась.** `cargo`/`rustc`/`rustup`/`java`/`javac` в
песочнице отсутствуют; `apt` (deb.debian.org) не в allowlist; npm `rustc` и pypi `rustup` —
загрузчики с `static.rust-lang.org` (не в allowlist); найденный npm `@ai-ecoverse/wasi-rustc` —
wasm-хост-компилятор (цель/std только `wasm32-wasip1`), нативную проверку не даёт. Поэтому
`cargo test`/`cargo check` не запускались, и **успешная компиляция/прохождение тестов не
заявляются**. Ниже точные команды для стенда с тулчейном (rust-version 1.95, edition 2024):

```
git apply --check docs/arena-team/inbox/A9/T-0006-A9.patch   # на дереве 9 патчей
git apply docs/arena-team/inbox/A9/T-0006-A9.patch
cargo test -p horizon-client --lib multiplayer::tests::the_version_page
cargo test -p horizon-client --lib multiplayer::tests::reset_asks_before_it_forgets
cargo test -p horizon-client --lib multiplayer::tests::a_press_of_a_version_row_holds_it_for_apply
cargo test -p horizon-client --lib multiplayer::tests::a_press_on_the_row_in_force_drops_the_hold
cargo test -p horizon-client --lib multiplayer::tests::leaving_without_applying_changes_nothing
cargo test -p horizon-client --lib multiplayer::tests::tab_walks_the_version_footer
cargo test -p horizon-client --lib multiplayer::tests::the_pads_arrows_walk_the_version_rows
cargo test -p horizon-client --lib the_title_confirms_the_version_page_held_row
cargo test -p horizon-client --lib multiplayer::tests::the_version_rows_line_up
cargo test -p horizon-client --lib multiplayer::tests::the_server_list_opens_the_version_page_on_its_default
```

Логика тестов дополнительно сверена вручную по математике `version_step`/`version_pending_row`
(picks = [0..13], порядок Auto, Native, релизы по возрастанию новизны; поведение на каждом шаге
каждого теста просчитано), включая случаи refusal «в силе» (нет помеченной строки) и устаревшее
удержание после Enter-Apply (читается как «нет изменения»).

### 6. Публикация (запись, дополнена после пуша)

* Коммит доставки: `d0988a4` («A9 T-0006-A9: hold-then-apply Server Version picker UX (patch +
  report)») в `arena/2e8b9a17-starling`, поверх `4c0af50` (fast-forward после побайтовой сверки
  опубликованных ранее файлов); в коммите ровно два файла — patch и этот отчёт.
* Удалённая верификация: GitHub contents API для
  `docs/arena-team/inbox/A9/T-0006-A9-result.md` и `…/T-0006-A9.patch` при
  `ref=arena/2e8b9a17-starling` — **HTTP 200** обоих; sha256 patch-файла, прочитанного с
  удалённой ветки, = `598e507e…c6cee2` — совпадает с локальным.

## [NEXT]

1. Стенду с тулчейном: прогнать команды из CHECK; при расхождении — точечный репорт, патч
   правится поверх той же базы.
2. A10 — перевести ровно 5 новых ключей из контракта (раздел RESULT п.3); 英文 fallback'и уже в
   коде, lang-файлы не трогать до A10.
3. QA: проверить на устройстве, что тап по строке больше не меняет протокол джойна до Apply
   (это основное требование «без случайного изменения»), и что Enter с фокусом на футер-кнопке
   жмёт именно её (title.rs маршрутизирует Enter сфокусированной кнопки через click — не менялось).
4. Жду следующего задания.
