# T-0006-R1-A9 — A9: правки по QA A12 (scrollbar press, press→drag, narrow geometry)

Задача: T-0006, раздел `T-0006-R1-A9` (QUEUE.json, agent A9, state sent). Первичный A9 patch
`7e605c297135dd11c914b038830078da312c0b85` и report `366600a1cec37c319adf4f8aea4969ca2f13b5d6`
получены и сверены с удалёнными blob'ами `origin/arena/2e8b9a17-starling` (совпадение точное).
На точной базе «9 патчей + T6-A9» исправить конкретные рекомендации A12: отсутствующий
scrollbar press в `Screen::Version`, реальный тест press→drag, narrow geometry при ширине <305 с
общим hitbox/draw/footer; сохранить pending/apply/cancel/reset и контракт 5 i18n-ключей. Только
`multiplayer.rs`/`title/tests.rs`, дополнительный patch поверх T6-A9, без новых i18n-ключей.

---

## [START R1 / T-0006-R1-A9]

1. Восстановить и доказать базу: дерево девяти manifest-патчей `ee442952…` + опубликованный
   T6-A9 patch → дерево `2e06694b…` (побитно).
2. Прочитать отчёт A12 (blob `be07ae46…`, получен через GitHub blobs API) и взять рекомендации
   1–3 дословно.
3. Разобрать `Scroll` API (`horizon-client-render/src/ui.rs`: `press/drag/release/held`,
   press = колонка `bar_x..bar_x+6`, `held` ставится только `press`) и текущую обработку press
   у `Screen::List`.
4. Реализовать: Version-arm с `scroll.press` в click-диспетчере; общий narrow-layout
   (одна ширина колонки для draw/hitbox/scrollbar, футер, помещающийся в узкий экран);
   переписать хвост теста стрелок в настоящий press→drag→release; добавить narrow-тест.
   Ничего из pending/apply/cancel/reset и i18n не менять.
5. Проверить всё проверяемое без компилятора; собрать инкрементальный patch поверх T6-A9;
   опубликовать patch + отчёт на своей ветке.

## [COMMANDS]

Фактически выполнено (временная копия `/tmp/t0006-base`, рабочее дерево = дерево T6-A9):

1. База: `GIT_INDEX_FILE` на временный индекс; `git read-tree ee442952…` (дерево 9 manifest-
   патчей, побитово сверенное с manifest ранее); `git apply --cached T-0006-A9.patch`
   (blob `7e605c29…`); `git write-tree` = `2e06694b013fd44097ba48bfedaec419f20e73a7` — база R1
   доказана побитно.
2. Отчёт A12: `curl api.github.com/…/git/blobs/be07ae46705a40b2570d0c6c81c8f42642f6cf7e`
   → base64 → `/tmp/a12-report.md`; рекомендации 1–3 прочитаны дословно (scrollbar press,
   narrow geometry, расширение теста press→drag).
3. Чтение: `crates/horizon-client-render/src/ui.rs` (`Scroll::press/drag/release/held`,
   `scrollbar`/`scroll_area`), click-диспетчер `Screen::List` (press до hit-test строк),
   Version-arms draw/click/drag/wheel/release.
4. Правки — только `crates/horizon-client/src/multiplayer.rs`; `title/tests.rs` в R1 не
   требовался (title-уровневое поведение не менялось); `version_select.rs` и прочие файлы не
   тронуты.
5. Проверка синтаксиса без компилятора: tree-sitter Rust — 0 ERROR-узлов; диффы сверены
   построчно.
6. Сборка patch: `git diff 2e06694b… > T-0006-R1-A9.patch`; проверка на точной базе R1:
   временный индекс `git read-tree 2e06694b…`, `git apply --cached --check` → OK; итоговое
   дерево `git write-tree` = `7ee3783161e913697c4b6496c989e14563999abe`; `git apply --numstat` —
   только `multiplayer.rs`.
7. Публикация: `git merge --ff-only origin/arena/2e8b9a17-starling` (ветка уже на `584206c`);
   добавлены только два новых файла этого этапа; пуш в `arena/2e8b9a17-starling`.

## [RESULT]

### 1. Scrollbar press на странице версии (рекомендация A12 №1)

В click-диспетчере `Screen::Version` (arm с `id == None`) нажатие сначала отдаётся колонке
scrollbar — ровно как у `Screen::List`:

```rust
if scroll.press(
    (x, y),
    left + version_row_width(w) + 8.0,
    top,
    bottom,
    content,
) {
    return Outcome::None;
}
```

`Scroll::press` ставит `held` только когда курсор в колонке бара (`bar_x..bar_x+6`), `y` внутри
области и контент не влезает; если пресс взял бар — он **не держит строку** (ранний выход до
hit-test строк). `drag()`/`release()` уже были подключены к Version, поэтому после фикса
перетаскивание за бар реально работает (раньше `held` никогда не ставился и drag был no-op).

### 2. Общая narrow-геометрия (рекомендация A12 №2)

Одна разделяемая схема для draw/hitbox/scrollbar/footer:

* `version_row_width(w)` — ширина колонки: `min(305, w−28)` (28 = поля + колонка бара 6 + зазор
  8 + 2×14 по краям), floor; на широком экране 427 → **ровно 305** (без изменений).
* `version_area(w, h)` — левый край = `((w − version_row_width(w))/2).floor().max(0.0)`: колонка
  центрируется на фактически рисуемой ширине, `left ≥ 0` при любой ширине (при w < 305 раньше
  уходил в минус).
* `version_footer(w)` — `(x, bw)`: три кнопки по 100 с зазором 4, пока `3·bw+8` влезает, иначе
  `bw = min(100, floor((w−16)/3))` с полом 40; `x = ((w − (3·bw+8))/2).floor().max(0.0)`. При
  427 → `(59, 100)` — прежняя сетка без изменений.
* Draw-цикл Version использует `width` для rect/заливок/пустой рамки удержания/тегов
  `Current`/`Selected` и для x scrollbar (`left + width + 8.0`); hitbox `version_row_at`
  использует ту же `version_row_width` — hitbox и рисунок совпадают по определению (одна
  функция).

Проверенная математика (целые GUI-пиксели): w=320 → width 292, left 14, бар [314,320] — ровно
влезает; footer (6,100) → кнопки до 314. w=304 → (276, left 14, бар [298,304]); footer (4,96),
до 300. w=240 → (212, left 14, бар [234,240]); footer (5,74), до 235. w=200 → (172, left 14, бар
[194,200]); footer (4,61), до 195.

### 3. Сохранено без изменений

* pending/apply/cancel/reset: семантика удержания, Apply/Enter, Cancel/Escape, двухступенчатый
  Reset — не тронуты (в R1-diff нет правок `confirm`, click-arms кнопок, `version_step`,
  `buttons`-включённостей).
* Контракт 5 i18n-ключей (`apply`, `pending`, `status.pending`, `status.inforce`,
  `reset.confirm`) — без изменений; **новых i18n-ключей нет** (в R1-diff ни одного нового
  `get_or`).
* `version_select.rs`, resolver, `title.rs`, lang-файлы — не тронуты.

### 4. Тесты (`mod tests` в `multiplayer.rs`; только разрешённые файлы)

* `the_pads_arrows_walk_the_version_rows` — хвост переписан в **реальный press→drag→release**:
  wheel двигает страницу (`amount > 0`); бар-колонка не является строкой
  (`version_row_at` в баре = `None`); press на бар → `scroll.held()` и `pending` не изменился
  (бар не держит строку); `drag` ниже списка → `amount == content − (bottom − top)` (в конец) и
  hold сохранён; `release` → `!held()` и amount сохранён.
* `the_version_page_fits_a_narrow_screen` (новый) — для w ∈ {320, 304, 240, 200}: `left ≥ 0`;
  колонка + зазор + бар помещаются (`left+width+8+6 ≤ w`); три footer-кнопки на экране
  (`x ≥ 0`, `x+bw ≤ w`, y футера); hitbox = рисунку (последний пиксель колонки — строка 0; точка
  внутри прежней полной ширины, но за суженной — не строка); нажатие строки держит её
  (`pending = "native"`) и Cancel уходит в список. Финальные пины: `version_row_width(427) ==
  305`, `version_area(427,240).2 == 61`, `version_footer(427) == (59, 100)` — прежняя широкая
  геометрия не сдвинулась.
* Прежние тесты T6-A9 (`…leaves_and_forgives`, `…holds_it_for_apply`, `…drops_the_hold`,
  `leaving_without_applying_changes_nothing`, `tab_walks_the_version_footer`,
  `the_version_rows_line_up`, `…opens_the_version_page_on_its_default`) — совместимы: их пины
  (427-геометрия, сетка футера 59/163/267) не изменились; мимо-прессы в них не попадают в
  бар-колонку.

### 5. Метаданные patch

* База R1: `9ef119ab…` + 9 manifest-патчей → `ee442952…` + `T-0006-A9.patch` (`7e605c29…`) →
  `2e06694b013fd44097ba48bfedaec419f20e73a7` (все переходы доказаны `write-tree`, побитно).
* `T-0006-R1-A9.patch`: 16 717 байт; sha256
  `6afd84988f5620e2eab8debdfdc3d0be3e2e5f4efecaae8c1231e9e7304cc3c4`; git blob
  `728acef49ad80d14c5b694770c8eeaf6c4778a55`; `git apply --numstat`:
  `crates/horizon-client/src/multiplayer.rs +186/−25` — других файлов нет.
* Дерево после применения R1 на базу R1: `7ee3783161e913697c4b6496c989e14563999abe`.
* Новых зависимостей нет; фальшивых версий/статусов нет; Preview41 не тронут.

## [CHECK]

Реально проверено:

1. Цепочка баз побитно: `ee442952…` → (+T6-A9 patch `7e605c29…`) → `2e06694b…` → (+R1 patch
   `6afd8498…`) → `7ee37831…`; `git apply --cached --check` R1 на индекс из `2e06694b…` — OK;
   numstat — только `multiplayer.rs`.
2. Blob'ы первичного A9 на удалённой ветке совпадают с SHAs задания: patch `7e605c29…`,
   report `366600a1…` (проверено `git show origin/…` + hash-object).
3. Синтаксис: tree-sitter Rust — 0 ERROR-узлов; идентификаторы (`Scroll::press/held`,
   `version_*`) разрешаются по определениям крейта.
4. Семантика Scroll сверена по исходнику `ui.rs`: press = колонка `[bar_x, bar_x+6]` + `y` в
   области + `max > 0`; drag ниже списка → `amount = max`; release сбрасывает только hold.
5. Математика layout на 320/304/240/200/427 просчитана вручную (числа в RESULT п.2); пины
   широкой геометрии совпадают с принятыми тестами.
6. В R1-diff нет новых i18n-ключей и нет изменений `version_select`/resolver/lang.

**Блокер (честно, как и в T6-A9): компиляция не выполнялась.** `cargo`/`rustc`/`rustup`/`java`
в песочнице отсутствуют; источники тулчейна (static.rust-lang.org, deb.debian.org) не в
allowlist; wasm-вариант rustc нативную сборку не даёт. `cargo test` не запускались —
успешная компиляция/прохождение тестов **не заявляются**. Команды для стенда (база: 9 патчей +
T6-A9 + R1-A9):

```
git apply docs/arena-team/inbox/A9/T-0006-R1-A9.patch     # поверх дерева с T6-A9
cargo test -p horizon-client --lib multiplayer::tests::the_pads_arrows_walk_the_version_rows
cargo test -p horizon-client --lib multiplayer::tests::the_version_page_fits_a_narrow_screen
cargo test -p horizon-client --lib multiplayer::tests::the_version_rows_line_up
cargo test -p horizon-client --lib multiplayer::tests::the_version_page_leaves_and_forgives
cargo test -p horizon-client --lib multiplayer::tests::a_press_of_a_version_row_holds_it_for_apply
cargo test -p horizon-client --lib multiplayer::tests::reset_asks_before_it_forgets
cargo test -p horizon-client --lib multiplayer::tests::tab_walks_the_version_footer
```

Внешних серверов, auth/античит bypass, секретов нет; main/arena-team/чужие ветки не менялись;
PR/APK нет; GUI/Android прогонов не было — это статические правки + тесты, поведение на
реальном устройстве не заявляется.

### 6. Публикация (запись, дополнена после пуша)

* Коммит доставки: `a1cd6ac` («A9 T-0006-R1-A9: version scrollbar press, press-to-drag test,
  narrow layout (patch + report)») в `arena/2e8b9a17-starling`, поверх `584206c`; в коммите
  ровно два файла — patch и этот отчёт.
* Удалённая верификация: GitHub contents API для
  `docs/arena-team/inbox/A9/T-0006-R1-A9-result.md` и `…/T-0006-R1-A9.patch` при
  `ref=arena/2e8b9a17-starling` — **HTTP 200** обоих; sha256 patch-файла, прочитанного с
  удалённой ветки, = `6afd8498…304cc3c4` — совпадает с локальным.

## [NEXT]

1. Стенду с тулчейном: применить R1 поверх T6-A9 и прогнать команды из CHECK; при расхождении —
   точечный репорт, правка поверх той же базы R1.
2. QA на устройстве: узкий экран (GUI-ширина < 305) — колонка/бар/футер внутри экрана; drag за
   бар на странице версии реально тянет список; тап на строку по-прежнему только держит.
3. Диспетчеру: state записи T-0006-R1-A9 можно переводить по факту проверки; A10 R2 (ключи из
   T6-A9) не затронут R1 — контракт ключей не менялся.
4. Жду следующей короткой команды.
