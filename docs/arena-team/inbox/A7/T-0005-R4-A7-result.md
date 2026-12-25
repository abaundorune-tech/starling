# T-0005-R4-A7 — две формы, которые настоящий rustc отверг (E0425, E0382), и статика против них

База: `preview-quarry-java-versions` @ `9ef119ab186bf094f4e661768e569f784aabb565`, **строго поверх
`T-0005-R1-A7.patch` + `T-0005-R2-A7.patch` + `T-0005-R3-A7.patch`**. Проверено наложением всех
четырёх на чистую базу: 7 файлов побайтово совпадают с tested-деревом, сверщик там же `RESULT: ok`.

Артефакты: `T-0005-R4-A7-result.md` (этот файл) и `T-0005-R4-A7.patch`
(2 файла, 4 хунка, +77/−2, 6 215 байт, 115 строк, sha256
`10118dd9bc5b9f307d4700f6adda8684811849b1ec690c0c9a970f02a0697a37`).

Работа во временном clone (`/tmp/a7-t0005-r2/staging`, HEAD `301ad93` от `ddf19d2` = база+R1+R2+R3).
В ветку опубликованы только файлы этого inbox. PR/APK/main/`starling`/`arena-team` — нет; секретов
нет; внешних серверов нет.

**Сразу о главном:** настоящие Rust-тесты (30/30 на кандидате R3, 24/24 на кандидате R2) прогнал
**диспетчер в своей сборке**, с настоящими `horizon-protocol` и `horizon-hooks`. В моей песочнице по
-прежнему нет ни `rustc`, ни `cargo`, и зеркала закрыты политикой egress — поэтому всё, что я делаю
ниже, — это правка по присланной диагностике плюс статические проверки. Я **не утверждаю**, что
crate компилируется целиком, и не утверждаю, что вход в сервер работает: `TESTED` пуст и не менялся.

---

## Цикл 1 — два исправления, ровно как их нашёл компилятор

`crates/horizon-client/src/net/version_select.rs`, `selected_with_origin()` (E0425 — блок `else` у
`let … else` не видит то, что связана его же сигнатура):

```rust
-    let (origin, Some(text)) = request() else {
-        return (Decision::Auto, origin);
-    };
+    let (origin, text) = request();
+    let Some(text) = text else {
+        return (Decision::Auto, origin);
+    };
```

Тот же файл, тест `a_denial_says_which_knob_asked_for_it` (E0382 — `decision` перемещался в кортеж
`assert_eq!`, а ниже того же теста звался `verdict(&decision, …)`):

```rust
-        assert_eq!((decision, origin), (Decision::Native, Origin::Menu));
+        assert_eq!((&decision, origin), (&Decision::Native, Origin::Menu));
```

Это вся правка Rust-кода: две строки плюс два комментария, объясняющих, почему именно так. Поведение
не изменилось — `Origin::Settings`/`Origin::Menu`/`Origin::Env`, приоритет «память (клик или файл) →
переменная → Auto», тексты отказа, `TESTED`, `UNSUPPORTED`, lang-файлы, серверная половина не тронуты
(в диффе только эти два места; `git diff` по файлам — ниже).

## Цикл 2 — тот же класс ошибок искапан по всему моему коду

Проверка не «доверься двум строкам», а поиск формы:

* **все 15 настоящих `let … else`** в четырёх файлах задачи (`version_select.rs` 3, `multiplayer.rs` 8,
  `net.rs` 3, `player_hooks.rs` 1): для каждого вынимается блок `else` и имена, связанные паттерном,
  строковые литералы предварительно обнулены. Сырое выражение ловило 32 места — лишние 17 это
  if/else-выражения вроде `let frame = if frame > 4 { 8 - frame } else { … }` (multiplayer.rs:1281,
  базовый код); правило в сверщике отсекает их (инициализация без скобок + расходящийся блок `else`).
  Ни одного места этого класса у меня не осталось;
* **перемещения до использования**: все `assert_eq!((…))` в моих файлах — их два, `(&decision,
  origin)` (исправлен) и `(top, bottom, left)` в тесте страницы (все три — `f32`, Copy) ✓;
* **подписи `Store`** (то, что компилировал диспетчер, но я сверил и статически): пять методов
  трейта `horizon_hooks::settings::Store` против моего `impl` — `file(&self) -> &'static str`,
  `owns(&self, key: &str) -> bool`, `load(&self, key: &str, value: &str)`,
  `save(&self, line: &mut dyn FnMut(&str, &str))`, `is_default(&self) -> bool` — **same** по всем
  пяти; `settings::register(store: &'static dyn Store) -> Result<(), TooLate>` против моего вызова
  `settings::register(&crate::net::version_select::SETTING)` (unit-структура → `Sync`, `&'static`
  приводится к `&'static dyn Store`), `horizon_hooks::seat() -> usize` против `== 0`;
* **доступность пути**: `pub(crate) mod version_select;` (net.rs:20) и `pub mod net;`
  (client_lib.rs:143), а `player_hooks.rs` — тот же крон (`extern crate self as horizon_client`),
  так что `crate::net::version_select::SETTING` из места регистрации достижим;
* **вызовы нового API вне модуля**: `net.rs:1056` `let (decision, origin) =
  selected_with_origin();` (кортеж из двух ✓), `net.rs:1159` `denial.reason_for(address, origin)`
  против `pub fn reason_for(&self, address: &str, origin: Origin)` ✓ (`address` там `&str`), ветка
  `Err((denial, origin))` против `Result<_, (Denial, Origin)>` ✓; `multiplayer.rs` использует только
  `selection()`, `menu()`, `chosen()`, `set_chosen()`, `clear_chosen()`, `selected_row()`,
  `Entry::*` — все `pub` в модуле.

## Цикл 3 — экран на «очевидные compile blockers» в UI

`multiplayer.rs` компилятор не видел вообще (изолированная сборка была про модуль). Я прогнал по
коду страницы статический экран: тело хелперов страницы (`version_area`, `version_content`,
`version_row_at`, `version_step`, `version_button_label`, `version_label`, `version_note`), все ветки
`Self::Version { … }` в `buttons/draw/click/confirm/wheel/drag/release/arrow/id` и пять тестов
страницы — всего 15 651 символов.

Результат: **121 вызов разрешились на определение с совпадающим числом аргументов, ненайденных
имён и несовпадений арности нет.** Ограничения метода (и почему это не замена компилятору): сверяются
имя и арность (строки и вложенные списки аргументов учитываются по скобкам, определения `fn`
исключаются из списка вызовов, методы std вроде `and_then`/`to_string` пропущены как заведомо
чужие), но **не** типы, не заимствования, не треит-объекты, не выводимые жизни, не `impl`-резолвинг.
То есть экран ловит «нет такой функции/другое число аргументов», но не `expected &str, found String`.
Поэтому он — отчёт о непроверенном, а не гарантия сборки.

## Цикл 4 — статический сверщик учится видеть обе формы

Только согласованный `tools/starling-092/preview-java-versions/reconcile_version_select.py`
(+70 строк, секция `compile:`, 8 проверок), ничего больше в scope не добавлено:

* `no let-else reads a binding of its own pattern` — по всему модулю и по странице;
* `the join reads the pair, then unwraps the text` — отсутствие формы `let (origin, Some(`;
* `no assert moves a value the test still needs` — имя из списка «не Copy» внутри `assert_eq!((…))`
  и то же имя позже в том же тесте;
* две проверки на точную исправленную форму (чтобы регрессия была видна по имени, а не по «что-то
  упало»);
* плюс к этому номера строк в отчёте считаются по обнулённому тексту, иначе они разъезжаются.

**Непустота проверок доказана отдельно**: в worktree на `df33abf` я вернул только `version_select.rs`
к состоянию R3 (`git checkout ddf19d2 -- …`) — то есть к дереву с оригинальными ошибками — и секция
`compile:` упала ровно на них:

```
FAIL  version_select.rs: no let-else reads a binding of its own pattern: [('version_select.rs', 716, ['origin'])]
FAIL  version_select.rs: no assert moves a value the test still needs: [('version_select.rs', 1452, 'decision')]
```

716–717 и 1452 — это те же строки, на которые указал компилятор диспетчера.

Запуски на итоговом дереве (`301ad93`) и в worktree с наложенными R1→R2→R3→R4:

```
python3 tools/starling-092/preview-java-versions/reconcile_version_select.py
  -> 230 ok, 0 failures, RESULT: ok   (было 222; BLOCKED: java, manifest, server.jar, cargo)
/tmp/a7-t0005-r2/mutate.py
  -> 25/25 мутаций поймано, restored: True  (новые два: вернуть let-else; вернуть перемещение)
/tmp/a7-t0003/.venv/bin/python /tmp/a7-t0005-r2/parse.py
  -> version_select.rs 1656 L / 30 #[test] / 0 ERROR / 0 строк >100
  -> multiplayer.rs   3523 L / 25 #[test] / 0 ERROR / 0 строк >100
/tmp/a7-t0005-r2/links.py -> приватных/неразрешённых doc-ссылок нет
stacking: R1 -> R2 -> R3 -> R4 на чистой 9ef119a; cmp 7 файлов с tested-деревом -> same
```

## Чего этот патч НЕ обещает

1. Он не означает, что `cargo build -p horizon-client` проходит. Компилируемым осталось
   **непроверенным** весь кросс-модульный код: `multiplayer.rs` (страница), новые строки `net.rs`,
   регистрация в `player_hooks.rs`. Там, где я мог сказать что-то только по grep, я сказал «по grep».
2. Он не меняет поведение: никаких новых состояний, отказов, версий или приоритетов. `TESTED` пуст,
   `UNSUPPORTED = [("26.4", 778)]`, серверная половина/auth/античит/правила доступа и lang не тронуты.
3. Он не утверждает, что вход в сервер возможен: вход — только по уже согласованному правилу R1, и
   ни одна строка меню не обещает join.
4. Если следующая компиляция найдёт новые E-коды (например, по типам или заимствованиям), это будет
   отдельная ревизия: экран арности их не ловит, и я не делаю вид, что ловит.

## Дальнейшая работа

1. Диспетчер/A8: прогнать те же изолированные сборки на кандидате R4 (модуль должен остаться 30/30) и
   добавить компиляцию `multiplayer.rs` + `net.rs` (то есть весь `horizon-client`), где моих
   проверок меньше всего.
2. Если вскроются новые формы ошибок — добавить их в секцию `compile:` тем же способом: правило plus
  доказательство, что оно не пустое (обратный revert файла и падение на строке компилятора).
3. Владелец: решения R3 (имя ключа `serverVersion`, цитата `"The saved setting"`, нужна ли строка на
   Extras-странице) остаются открытыми; R4 их не касается.
4. A10: 16 ключей из R2, новых строк R4 не добавляет.

## Итог

```
agent: A7
task: T-0005-R4-A7 (две компиляционные правки, найденные настоящей сборкой version_select)
state: review
summary: правок ровно две, обе в crates/horizon-client/src/net/version_select.rs — `selected_with_origin`
  читает пару, а потом разворачивает текст (`let (origin, text) = request(); let Some(text) = text
  else { return (Decision::Auto, origin); };`), потому что в `let … else` блок else не видит связываний
  собственного паттерна (E0425); тест `a_denial_says_which_knob_asked_for_it` сравнивает
  `(&decision, origin)` с `(&Decision::Native, Origin::Menu)`, чтобы не переносить `decision` до
  вызова `verdict(&decision, …)` (E0382); поведение не изменилось (Origin-ы, приоритет память →
  переменная → Auto, тексты отказа, TESTED/UNSUPPORTED, lang, серверная часть — не тронуты). Тем же
  классом вычищено остальное: все 15 let-else в моих файлах (сырое выражение ловило 32, лишнее — if/else базового
  - базового кода), все tuple-ассерты (второй — три f32), подписи Store (5 методов same), register/seat,
  доступность пути crate::net::version_select::SETTING, вызовы в net.rs (1056, 1159); UI-экран по
  коду страницы (15 651 симв, 121 вызов) — ненайденных имён и несовпадений арности нет, но это экран
  имён/арности, а не типы и не заимствования
patch: T-0005-R4-A7.patch — строго поверх R1-A7+R2-A7+R3-A7 на чистой
  9ef119ab186bf094f4e661768e569f784aabb565; 2 файла (version_select.rs 9 ±, сверщик +70), 4 хунка,
  +77/−2, 6 215 Б, sha256
  10118dd9bc5b9f307d4700f6adda8684811849b1ec690c0c9a970f02a0697a37; наложением R1->R2->R3->R4 в
  чистом worktree получено дерево, побайтово совпадающее с tested (7 файлов cmp = same), и там же
  RESULT: ok
tests: настоящие 30/30 Rust unit-тестов version_select (и 24/24 на кандидате R2) прогнал ДИСПЕТЧЕР в
  своей изолированной сборке с настоящими horizon-protocol и horizon-hooks — не в этой песочнице;
  здесь cargo/rustc по-прежнему нет, поэтому мои проверки статические: сверщик 230 ok / 0 failures
  (новая секция compile: на 8 проверок), её непустота доказана возвратом файла к R3 в worktree —
  падения ровно на строках 716 и 1452, то есть на строках компилятора; 25/25 мутаций (две новые —
  вернуть let-else и вернуть перемещение); tree-sitter 0 ERROR / 0 строк >100; doc-ссылки чистые
blocker: полная компиляция crate (multiplayer.rs, net.rs, регистрация магазина) не проверялась нигде;
  содержательных блокеров по задаче нет — обе ошибки закрыты
next: диспетчер прогоняет изолированную сборку на кандидате R4 (модуль) и, если сможет, весь
  horizon-client; новые классы ошибок — тем же методом (правка + правило + обратный revert); владелец
  решает вопросы R3 про ключ и про Extras-строку; A10 без изменений (16 ключей)
```
