# T-0005-R2-A7 — настоящие сервера в меню: страница Server Version поверх вердикта R1

База: `preview-quarry-java-versions` @ `9ef119ab186bf094f4e661768e569f784aabb565`, **поверх уже
принятого `T-0005-R1-A7.patch`**. Патч **надстраиваемый**, не заменяющий: `git apply
T-0005-R1-A7.patch`, затем `git apply T-0005-R2-A7.patch` на чистой базе дают дерево, побайтово
совпадающее с тем, которое я проверял.

Артефакты здесь: `T-0005-R2-A7-result.md` (этот файл) и `T-0005-R2-A7.patch`
(6 файлов, 39 хунков, +1618/−57, 100 855 байт, 2053 строки, sha256
`930755f2abcbd28a21b441af905f09e1858ec9b00157c9e07d9da277956381f7`).

Работа велась во временном клоне (`/tmp/a7-t0005-r2/staging`, HEAD `5d0a639` от базы `e94b203` =
`9ef119a` + R1), реальные исходники ветки не менялись. В ветку опубликованы только файлы этого
inbox. PR/APK/main/`starling`/`arena-team` — нет; секретов нет; сети, кроме loopback, нет; ни один
запрошенный тест не пропущен без записи ниже.

---

## Цикл 0 — архитектура прочитана до первой строчки кода

Что показала база (изучалось в worktree `9ef119a`, не по памяти):

* экраны меню — варианты `enum Screen` в `crates/horizon-client/src/multiplayer.rs`, у каждого свое
  состояние; контракт страницы — `fn id()` (озвучка), `buttons`, `draw`, `click`, `confirm`, `wheel`,
  `drag`, `release`, `arrow`; хит-тесты и отрисовка всегда идут от одной функции геометрии, виджеты
  регистрируются `widgets::record_as`/`target_as`/`narratable`, строки — только через
  `crate::lang::get_or` / `translation`; прокрутка — `crate::ui::Scroll`;
* нижняя строка списка серверов — сетка кнопок по 74 px (`ROW_WIDTH`), константы `HEADER`/`FOOTER`
  задают область списка; права на строки — у A10, поэтому их не добавлял;
* R1 уже оставил единственный источник истины: `classify`, `verdict`, `Denial::reason(address)`,
  `selection()`, `advertised()`; интерфейс — `selected()`, который зовёт `reason()`;
* настройки платформы — трейт `horizon_hooks::settings::Store` (`crates/horizon-hooks/src/settings.rs`):
  значение живёт статикой в(crate, движок отдаёт ему строки при загрузке/сохранении настроек, не по
  кадру. Образцы: `Lines`/`STORE` в `game/interface/cosmetics/settings.rs`, `Setting` в
  `horizon-discord`.

Вывод: правильный слой для «выбранного параметра» — сам модуль `version_select` (он и так держит
правило), а не переменная окружения и не копия состояния в экране.

```
[START A7 / T-0005-R2] Приступаю. Цель: страница выбора версии внутри Multiplayer-меню, состояние
в памяти процесса, подключение ровно к вердикту R1.
[COMMANDS] чтение multiplayer.rs (2859 строк базы, 20 тестов), version_select.rs после R1 (16
тестов), crates/horizon-hooks/src/settings.rs и cosmetics/Store как образца.
[RESULT] слой состояния — модуль; экран хранит только прокрутку.
[CHECK] ниже — машинные проверки того же.
[NEXT] состояние, затем страница, затем тесты и сверщик.
```

## Цикл 1 — состояние: `CHOSEN`, а не окружение

Модуль `crates/horizon-client/src/net/version_select.rs`:

* `static CHOSEN: Mutex<Option<String>>` + `chosen()`, `set_chosen(text) -> Result<(), Refusal>`,
  `clear_chosen()`; отравку лога игнорирую (`unwrap_or_else(poisoned.into_inner)`), чтобы паника в
  обработчике клика не лишала игрока выбора;
* `set_chosen` сначала зовёт `classify`: **запрос, который закончился бы отказом, не сохраняется
  вовсе** и возвращается `Err` — нажать строку и попасть в состояние «вход всегда останавливается»
  нельзя;
* приоритет: `request()` читает сначала меню (`Origin::Menu`), **потом** `HORIZON_SERVER_VERSION`
  (`Origin::Env`), иначе автоправило. Пока выбор стоит, меню перекрывает переменную; `clear_chosen`
  (кнопка Reset) возвращает решение переменной;
* **`std::env::set_var` в патче отсутствует** во всех трёх файлах (это отдельная проверка сверщика
  и отдельный мутант) — многонитевой процесс не трогает окружение;
* `Entry { Auto, Native, Release { version, proven }, Refused }` + `menu()` + `selected_row()`:
  строки собираются в модуле, экран их только рисует. 13 релизов таблицы (764…776) + Automatic +
  This build only = **15 строк**; у `Refused` строки нет. `ServerVersion::Current` (777) — одна
  строка «This build only», не две;
* `Origin::label()` — `HORIZON_SERVER_VERSION` / `Server Version menu`, а `Denial::reason_for(address,
  origin)` подставляет кто спрашивал и что можно сделать: «Clear the setting» против переменной,
  «Pick Automatic» против меню. `reason()` = `reason_for(address, Origin::Env)`, поэтому тексты R1
  остались байт в байт;
* `net.rs::negotiated_server` возвращает `(Denial, Origin)`, так что в логе клик не обвиняет
  переменную.

Порядок по умолчанию не изменился: **Automatic — прежнее автоправило R1**, оно и есть default; Auto
по-прежнему никогда не прерывает соединение.

## Цикл 2 — страница Server Version

`crates/horizon-client/src/multiplayer.rs`:

* в нижней строке списка появилась 4-я кнопка (id 48, сетка 74 px: x = 59/137/215/293, y = 212),
  подпись «`Version: Auto`» / «`Version: 26.2`» / «`Version: This build only`» — она и открывает
  страницу;
* новый экран `Screen::Version { scroll }`, `id() = "server_version"` (проверено и в
  `title/tests.rs`, где перечислены id экранов), озвучка — `get("horizon.multiplayer.version.title",
  "Server Version")`;
* геометрия одна: `version_area(w, h) -> (top, bottom, left)` кормит и `draw`, и hit-тест
  `version_row_at` (на 427×240 даёт `(45.0, 180.0, 61.0)`), высота контента `24·n + 4`;
* клик по строке → `set_chosen(text)` и остаёмся на странице; строка `Refused` рисуется красным и
  **не нажимается**, её `request()` — `None`;
* кнопки страницы: Done (61, x=111) и Reset (62, x=215), обе y=212, w=100; Reset активна только пока
  выбор стоит. Done и Escape → `Outcome::Open(список серверов)`, выбор сохраняется; Reset → тот же
  выход и `clear_chosen()`; `confirm()` на странице — `Outcome::None` (Enter ничего не «подтверждает»
  вместо выбора строки);
* прокрутка колесом/перетаскиванием, `arrow(up, shift, …)` ходит по строкам с обортом;
* не-розовые цвета собраны `rgba(...)` (текстовые константы базы — 0xRRGGBB, у `HudBatch::text`
  нужен альфа-канал, иначе текст невидим).

Что обещает строка — честно: `TESTED: [i32; 0]`, поэтому **все 13 строк релизов сейчас «not
tested on a vanilla server, so joining may fail»**, помеченных как proven — 0. Формулировка
`proven` есть и включится сама, когда A11/A12 наполнят `TESTED` прогонами. 26.4 не добавлен: у неё
нет строки в списке; если она стоит в переменной, показывается красная `Refused`-строка («names no
release this build can speak; joining is refused»). Обещания войти нет ни в одной строке.

## Цикл 3 — тесты, которых просили

Состояние/сброс/выбранный протокол/дефолт — 5 тестов страницы (`multiplayer.rs`, всего 25):

| тест | что держит |
|---|---|
| `the_version_page_leaves_and_forgives` | Done и Escape возвращают в список и сохраняют выбор; Reset сохраняет молчание |
| `a_press_of_a_version_row_selects_that_protocol` | клик по строке 776 делает его активным и остаётся на странице |
| `the_pads_arrows_walk_the_version_rows` | ↑/↓ и PgUp/PgDn выбирают строку; на странице Enter ничего не подтверждает |
| `the_version_rows_line_up` | строки стоят на одной сетке, hit-тест совпадает с отрисовкой |
| `the_server_list_opens_the_version_page_on_its_default` | кнопка открывает страницу, отмеченную на прежнем автоправиле |

Плюс 8 новых unit-тестов модуля (всего 24): `the_page_starts_on_the_rule_this_tree_had`,
`a_press_remembers_the_choice_without_the_environment`,
`the_stored_choice_is_the_protocol_the_join_speaks`,
`reset_hands_the_decision_back_to_the_variable`,
`the_page_lists_only_releases_the_table_translates`,
`every_row_asks_for_what_it_shows`, `the_page_refuses_to_store_a_refusal`,
`a_denial_says_which_knob_asked_for_it`; общий guard `VersionChoice` берёт `lock_store()` и чистит
`clear_chosen()` на выходе, чтобы тесты не влияли друг на друга.

## Цикл 4 — машинные проверки (всё, что доступно без cargo)

Запуск во временном clone на дереве `5d0a639`, затем повторно в чистом worktree с
последовательно наложенными R1 и R2:

```
python3 tools/starling-092/preview-java-versions/reconcile_version_select.py
  -> 172 ok, 0 failures, RESULT: ok      (сверщик вырос на 367 строк, секция "screen:")
/tmp/a7-t0005-r2/parse.py               (tree-sitter-rust, grammar 1.1.0)
  -> multiplayer.rs 3523 L / 25 #[test] / 0 ERROR / 0 строк >100
  -> version_select.rs 1369 L / 24 #[test] / 0 ERROR / 0 строк >100
/tmp/a7-t0005-r2/mutate.py
  -> 14/14 мутаций поймано, исходники восстановлены (restored: True)
/tmp/a7-t0005-r2/links.py               (приватные/неразрешённые intra-doc-ссылки)
  -> чисто
stacking: git apply R1 -> git apply R2 на 9ef119a; cmp всех 6 файлов с tested-деревом -> same
```

Сверщик проверяет не «красоту», а инварианты: переменная не пишется; меню перекрывает переменную;
Reset возвращает решение переменной; отказ нельзя сохранить; строк ровно 15 (16 с отказом) и ни одна
не изобретена; каждая строка при обратном `classify` даёт себя; proven=0 при пустом `TESTED`; у
обоих origin свои имена и свои советы; 4 формулировки отказа содержат «incompatible» (классификация
переподключения); у экрана ровно одно поле состояния и один источник геометрии; id кнопок 48/61/62
не заняты ничем другим; тесты названы там, где их ищут.

Мутанты: отказ становится сохраняемым; переменная перекрывает меню; Reset ничего не делает; 26.4
получает строку; оба origin винят переменную; текст отказа хардкодит `HORIZON_SERVER_VERSION`; экран
хранит свою копию выбора; появляется вторая геометрия; страница сама называет протокол; клик пишет
окружение; кнопка Version исчезает из футера; документация перестаёт говорить, что значит «not
tested»; теряется тест экрана; страница перестаёт отвечать на стрелки — **все 14 пойманы**.

Отдельно исправлена собственная слепота сверщика: проверка «страница обрабатывает arrow/wheel/…»
сравнивала обрезанное имя (`where[4:]`) и проходила бы вхолостую — теперь ищется настоящее
объявление метода (`^    (?:pub )?fn name\(`).

## Строки для A10 (lang-файлы я не трогал)

Ниже — ровно то, что читает `assets/minecraft/lang/en_us.json`; ключ и английский стоят рядом в
исходнике, поэтому таблица печатается сверщиком и не расходится с кодом.

```
horizon.multiplayer.version.title          = Server Version
horizon.multiplayer.version.note           = Not tested means no proof against a vanilla server yet.
horizon.multiplayer.version.button         = Version
horizon.multiplayer.version.reset          = Reset
horizon.multiplayer.version.current        = Current
horizon.multiplayer.version.auto           = Automatic
horizon.multiplayer.version.auto.short     = Auto
horizon.multiplayer.version.auto.note      = Joins at the protocol the server reports; %s for older ones
horizon.multiplayer.version.native         = This build only
horizon.multiplayer.version.native.note    = Speaks %s and refuses a server that reports another
horizon.multiplayer.version.proven.note    = Speaks %s; tested on a vanilla server with this build
horizon.multiplayer.version.unproven.note  = Speaks %s; not tested on a vanilla server, so joining may fail
horizon.multiplayer.version.unknown        = Unrecognized request
horizon.multiplayer.version.refused.short  = Refused
horizon.multiplayer.version.refused.note   = Names no release this build can speak; joining is refused
horizon.multiplayer.version.unsupported.note = %s is not supported by this build; joining is refused
```

Уже существующие ключи переиспользуются без изменений: `gui.done`, `multiplayer`,
`multiplayer.lan.server_found`, `multiplayer.status.and_more`, `multiplayer.status.cannot_connect`,
`multiplayer.status.incompatible`. Тексты отказа намеренно остаются plain-text (как в R1): в них
имя запроса и адрес сервера, ключом их не покрыть.

## Чего я не делал и почему (блоке́ры)

1. **`cargo test`/`clippy`/`fmt` не запускались — вообще никогда.** В песочнице нет rustc/cargo, а
   `static.rust-lang.org` и `index.crates.io` закрыты политикой egress. Ни один компилятор не видел
   ни R1, ни R2, ни этот патч: 49 тестов написаны, но не скомпилированы. Это блокер №1, и он
   одинаковый для всех трёх ревизий — нужен A8 со стабильным тулчейном.
2. **Персистентность выбора отложена осознанно.** Сейчас состояние живёт `Mutex<Option<String>>` до
   конца процесса. Дырка в этом решении реальная: переменная окружения перекрывает меню только
   «пока выбор стоит», а после рестарта он исчезает. Правильный путь — `Store` по образцу
   `cosmetics::Lines`: `file() = horizon_client_render::extras::FILE`, `owns(key)` по ключу
   `horizon.server_version`, `load` принимает только то, что пропускает `classify`, `save` пишет
   одну строку, `is_default` — «выбора нет»; регистрация там же, где `settings::register(&STORE)`.
   Я не стал делать это молча, потому что после загрузки из файла ложный отказ должен называть
   источником **настройку**, а не клик и не переменную — то есть нужен третий вариант `Origin`, а
   это правка уже согласованного R1-кода. Пусть решение примет владелец (см. NEXT).
3. UI-детали, требующие живого окна, не проверялись визуально: страница существует как код и как
   геометрия, но её никто не рисовал на GPU. Тесты проверяют координаты и hit-тест, а не пиксели.
4. `HORIZON_SERVER_VERSION` по-прежнему читается; переменная не удалялась и не документировалась
   как устаревшая — только приоритет меню над ней.
5. Никаких новых «поддерживаемых» версий: таблица, `TESTED`, `UNSUPPORTED`, `verdict` и серверная
   половина (auth/античит/`accept_older_clients`) в этом патче не изменены — `net.rs` отдает наружу
   только origin вместе с уже согласованным `Denial`.

## Дальнейшая работа

1. A8: `cargo test -p horizon-client` (49 тестов этого дерева, из них 13 новых), `clippy`, `fmt`.
2. Владелец: решение по п.2 — добавляем ли `Origin::Settings` + `Store` (тогда R3 делает
   персистентность) или живём с выбором до конца процесса.
3. A10: 16 ключей выше.
4. A11/A12: `run_local.py` + `protocol_probe` по 764…776 → `TESTED`; тогда же строки сами
   переключатся на «tested on a vanilla server», и появится смысл в `version.proven.note`.
5. 26.4 (778) — только отдельным планом из T-0005; здесь она по-прежнему отказывает.

## Итог

```
agent: A7
task: T-0005-R2-A7 (UI выбора версии в Multiplayer-меню поверх вердикта R1)
state: review
summary: в Horizon-меню есть настоящая страница Server Version: кнопка Version в футере списка
  (id 48) открывает Screen::Version, где 15 строк (Automatic + This build only + 13 релизов
  таблицы 764..776) рисуются тем же модулем, который решает вход; клик пишет выбранный текст в
  Mutex<Option<String>> в version_select, а не в окружение (set_var в патче отсутствует),
  приоритет — меню > HORIZON_SERVER_VERSION > автоправило, Reset (id 62, активна только при выборе)
  возвращает решение переменной; дефолт прежний — Automatic, поведение автоправила R1 не тронуто;
  refusal-строка показывается красным, не нажимается и не может быть сохранена (set_chosen
  возвращает Err); все 13 релизов показаны как «not tested on a vanilla server, so joining may
  fail», proven-строк 0 при TESTED = [], 26.4 не добавлена и не предлагается; отказ теперь говорит,
  кто его вызвал (HORIZON_SERVER_VERSION или Server Version menu) и что делать (Clear the setting /
  Pick Automatic), тексты R1 для переменной сохранены байт в байт, negotiated_server отдаёт
  (Denial, Origin)
patch: T-0005-R2-A7.patch — надстраиваемый поверх T-0005-R1-A7.patch на чистой 9ef119a; 6 файлов,
  39 хунков, +1618/−57, 100 855 Б, sha256
  930755f2abcbd28a21b441af905f09e1858ec9b00157c9e07d9da277956381f7; доказано наложением R1->R2 в
  чистом worktree и cmp: все 6 файлов совпадают с tested-деревом; lang-файлы, assets, серверная
  половина, verdict/classify не тронуты
tests: 49 unit/screen-тестов в дереве (25 в multiplayer.rs, 24 в version_select.rs, в т.ч. 5
  тестов страницы на состояние, сброс, выбранный протокол, hit-тест и дефолт), но cargo test,
  clippy и fmt НЕ запускались — rustc/cargo нет, зеркала rust-lang.org и crates.io закрыты
  политикой egress; вместо этого: сверщик 172 ok / 0 failures / RESULT: ok (и он же на
  последовательно наложенных R1+R2), tree-sitter 0 ERROR и 0 строк >100 в обоих файлах, 14/14
  мутаций поймано, приватных/неразрешённых doc-ссылок нет
blocker: только запуск cargo на стабильном тулчейне и визуальная проверка окна; содержательных
  блокеров нет; отдельно — решение владельца о персистентности выбора (нужен третий Origin)
next: A8 прогоняет cargo/clippy/fmt; владелец выбирает Store (horizon.server_version в
  horizon-extras.txt) или оставляет состояние процессу; A10 добавляет 16 строк выше; A11/A12
  наполняют TESTED, и строки сами становятся proven; 26.4 — отдельным этапом
```
