# T-0005-R3-A7 — сохранение выбора штатным `horizon_hooks::settings::Store`, с `Origin::Settings`

База: `preview-quarry-java-versions` @ `9ef119ab186bf094f4e661768e569f784aabb565`, **строго поверх
`T-0005-R1-A7.patch` + `T-0005-R2-A7.patch`**. Проверено наложением всех трёх на чистую базу:
7 файлов дерева побайтово совпадают с тем, которое я проверял (`cmp` → same, ниже).

Артефакты здесь: `T-0005-R3-A7-result.md` (этот файл) и `T-0005-R3-A7.patch`
(4 файла, 19 хунков, +564/−33, 42 435 байт, 796 строк, sha256
`6b2d27527f2c07d46fbc3c85762d4598f3a2fdf3b2142ac5d2708eb329fc62a2`).

Работа во временном clone (`/tmp/a7-t0005-r2/staging`, HEAD `ddf19d2` от `5d0a639` = база+R1+R2).
В ветку опубликованы только файлы этого inbox. PR/APK/main/`starling`/`arena-team` — нет; секретов
нет; внешних серверов нет; lang-файлы, `TESTED`, `UNSUPPORTED`, серверная половина, auth/античит и
правила доступа не тронуты.

## Цикл 0 — как это устроено в дереве (прочитано, а не догадано)

* `crates/horizon-hooks/src/settings.rs`: трейт `Store { file, owns, load, save, is_default }`,
  реестр `Registry<dyn Store>`, `engine::load` читает каждый файл один раз и отдаёт строку тому,
  у кого `file()` совпал и `owns(key)` истинно; `engine::append(file, text)` дописывает строки
  магазинов после строк движка и возвращает «всё по умолчанию»; `engine::save_own` пишет собственные
  файлы, сохраняя строки, которые ничьи.
* `crates/horizon-client-render/src/extras.rs:8` — `pub const FILE: &str = "horizon-extras.txt"`, и
  `Extras::save(dir)` **перезаписывает** файл целиком (свои строки + строки магазинов) — значит
  исчезнувшая строка действительно уходит из файла, а не остаётся в нём.
* Образцы магазинов: `horizon-discord::SETTING` (процессный переключатель, `first_player() ==
  seat()==0`, ключ `discordPresence`) и `cosmetics::STORE` (посидячий, ключи `cosmeticsMine`,
  `horizonMarks`, …). Ключи в этом файле — camelCase, без точек.
* Место регистрации: `crates/horizon-client/src/entry.rs` — `game::player_hooks::register();`
  непосредственно перед `horizon_hooks::engine::seal();` («none registers after this point»), а
  `entry::start` вызывают и десктопный/launcher-сборка (`horizon-mod-host/src/loading.rs`), и
  Android (`horizon-client/src/android_lib.rs`). Загрузка настроек (`Settings::load`,
  `settings.rs:403/432`) происходит позже, поэтому магазин, зарегистрированный здесь, успевает
  прочитать свою строку при старте.
* Про **конфликт имён**: в этом модуле уже есть `pub(crate) static STORE: Mutex<()>` — тестовый
  замок R2. Поэтому настройки живут в `pub static SETTING: Setting` (как `horizon-discord::SETTING`),
  а `STORE` остаётся замком. Отдельная проверка сверщика это фиксирует.

```
[START A7 / T-0005-R3] Приступаю: штатный Store, Origin::Settings, единое правило на сохранение и
сброс.
[COMMANDS] чтение settings.rs (трейт + engine::* + тесты), extras.rs (FILE, save), cosmetics::STORE,
horizon-discord::SETTING, entry.rs (порядок register/seal), callers of entry::start.
[RESULT] файл horizon-extras.txt, ключ serverVersion, регистрация в player_hooks::register до seal.
[CHECK] см. цикл 3.
[NEXT] состояние с origin, магазин, тесты.
```

## Цикл 1 — состояние теперь помнит, кто его сделал

`CHOSEN: Mutex<Option<String>>` → **`Mutex<Option<(Origin, String)>>`**: текст и knob пишутся и
читаются вместе, поэтому отказ не может свалить ответственность на переменную из-за строки из файла.

* `Origin::Settings` — третий вариант; `label()` даёт `SAVED = "The saved setting"` (MENU —
  "Server Version menu", ENV — "HORIZON_SERVER_VERSION"; три имени различны, это проверка).
* `set_chosen(text)` = `remember(Origin::Menu, text)`; магазин зовёт **тот же** `remember` с
  `Origin::Settings`. Внутри `remember` — единственный `classify`-гейт: текст, который закончился бы
  отказом, не сохраняется ни с какого knob. В модуле ровно одно место, где `CHOSEN` получает значение.
* `request()` отдаёт сохранённую пару до переменной: приоритет «то, что помнит игра (клик или файл) →
  `HORIZON_SERVER_VERSION` → Auto». Дефолт прежний: если строки нет и никто не нажимал, отвечает
  прежнее автоправило R1 (в тестах — `selection() == classify(env_text())`).
* `clear_chosen()` (кнопка Reset) снимает пару целиком — вместе с правом на строку.
* `reason_for(address, origin)` получил третью ветку: `("is set to", "Press Reset")`. Тексты для
  переменной и для меню не изменились ни на байт.

Примеры того, что увидит игрок после рестарта (`play.example`, сервер репортит 777):

```
The saved setting selects 26.2 (protocol 776), which is incompatible with play.example: it reports
26.3 (protocol 777). Press Reset to join it as it speaks, or name the release it reports.

The saved setting asks for Java 26.4 (protocol 778), which is incompatible with this build: it has
no translation for that release. Press Reset to join play.example as 26.3 (protocol 777).
```

## Цикл 2 — магазин

```rust
const SETTING_FILE: &str = "horizon-extras.txt";   // == horizon_client_render::extras::FILE
const SETTING_KEY: &str = "serverVersion";         // camelCase, как discordPresence / cosmeticsMine

pub static SETTING: Setting = Setting;
pub struct Setting;                                 // состояние — в CHOSEN модуля

impl horizon_hooks::settings::Store for Setting {
    fn file(&self) -> &'static str { SETTING_FILE }
    fn owns(&self, key: &str) -> bool { key == SETTING_KEY }
    fn load(&self, key, value) { if !self.owns(key) || !first_player() { return }
                                 if let Err(r) = remember(Origin::Settings, value) { log::warn!(...) } }
    fn save(&self, line) { if !first_player() { return }
                           if let Some(text) = chosen() { line(SETTING_KEY, &text) } }
    fn is_default(&self) -> bool { chosen().is_none() }
}
```

* **не отдельный файл**: та же `horizon-extras.txt`, что у `discordPresence` и косметики; сверщик
  сверяет строку с `extras::FILE` и падает, если разойдутся;
* **не мутация окружения**: `set_var` в модуле нет (по-прежнему и grep-проверкой, и мутантом), файл
  читает и пишет движок на своём пути сохранения настроек, а не поток, обработавший клик;
* **один процесс — одна строка**: `first_player() = horizon_hooks::seat() == 0`, как у Discord-
  переключателя, поэтому второй игрок split-screen не перезаписывает и не дублирует выбор;
* **невалидное значение не проходит**: `load` зовёт `remember`, то есть `classify` — строки
  `26.4`, `778`, мусор и пустое значение отбрасываются с `log::warn!`, состояние остаётся «нет
  выбора», `is_default()` истина, `save` не пишет ничего; строк меню это не меняет (15, как и было);
* **reset** снимает выбор, `is_default()` снова истина, `save` молчит — а поскольку `Extras::save`
  перезаписывает файл, старая строка из него уходит; чужие строки (`fps:30`,
  `discordPresence:false`) остаются, они не наши.

Регистрация — `crates/horizon-client/src/game/interface/player_hooks.rs::register()`:

```rust
    if let Err(e) = horizon_hooks::settings::register(&crate::net::version_select::SETTING) {
        log::error!("Server Version: its settings line came too late: {e}");
    }
```

## Цикл 3 — тесты и машинные проверки

Шесть чистых unit-тестов в модуле (без файловых I/O, без потоков; только трейтные методы и замок):

| тест | что держит |
|---|---|
| `a_saved_line_round_trips_and_names_the_setting` | `load` → выбор; `save` отдаёт ровно ту же одну строку; `selected_with_origin()` = `Origin::Settings`; отказ цитирует настройку, «Press Reset», и не поминает ни переменную, ни меню |
| `a_file_with_no_line_keeps_the_old_answers` | обратная совместимость: без строки — нет выбора, ничего не пишется, `selection()` = прежний ответ переменной/авто |
| `a_line_the_rule_refuses_is_not_stored_or_saved` | `26.4`, `778`, мусор, пусто: не сохранено, не сохранено обратно, `is_default`, строк меню не добавилось |
| `a_press_over_a_saved_line_is_the_one_that_saves` | клик поверх загруженной строки заменяет её и в состоянии, и в `save`; origin становится Menu; текст один, не два |
| `reset_takes_the_line_out_and_leaves_other_hands_lines` | Reset → `is_default`, `save` молчит; перезапись файла сохраняет чужие строки и теряет нашу |
| `the_key_is_this_stores_and_no_other` | `owns()` истинна только для `serverVersion`; `serverVersionName`, чужие ключи (discord/cosmetics/движковые) — ложь; чужая строка не создаёт выбор |

Запуски (временный clone на `ddf19d2`, затем повторно в чистом worktree с наложенными R1→R2→R3):

```
python3 tools/starling-092/preview-java-versions/reconcile_version_select.py
  -> 222 ok, 0 failures, RESULT: ok    (+50 к числу R2, из них 41 — новая секция "settings:";
     BLOCKED: java, manifest,
     server.jar, cargo — их на этой машине нет)
/tmp/a7-t0005-r2/mutate.py            -> 23/23 мутаций поймано, restored: True
/tmp/a7-t0005-r2/parse.py             -> version_select.rs 1651 L / 30 #[test] / 0 ERROR / 0 >100 col
                                          multiplayer.rs   3523 L / 25 #[test] / 0 ERROR / 0 >100
/tmp/a7-t0005-r2/links.py             -> приватных/неразрешённых doc-ссылок нет
stacking: git apply R1 -> R2 -> R3 на 9ef119a; cmp всех 7 изменённых файлов с tested-деревом -> same
   тот же прогон сделан отдельным worktree, где все три патча взяты из этого inbox (опубликованные
   копии, sha 12b6bd50… / 930755f2… / 6b2d2752…): те же 7 файлов -> same, RESULT: ok
```

Секция `settings:` сверщика (41 проверка) зеркалит слой на Python и сверяет его с исходником: файл и
ключ против соседних магазинов, «целый ключ, не префикс», один пишущий `CHOSEN` (в `remember`),
`set_chosen → remember(Origin::Menu)`, `load → remember(Origin::Settings)`, `save` = максимум одна
строка, `is_default` = «нет выбора», seat-guard, приоритет над переменной, round-trip по всем
текстам таблицы, отбрасывание refused-строк, перезапись файла с чужими строками, регистрация ровно
один раз внутри `player_hooks::register`, порядок `register()` < `engine::seal()` в `entry.rs`,
достижимость из `android_lib` и `horizon-mod-host`, и то, что `STORE` (тестовый замок) не занят под
магазин. Плюс новые мутанты: «строка минует правило», «магазин изобретает свой файл», «магазин
забирает префикс ключей», «сохраняет выбор дважды», `is_default` никогда истина, «строка на каждого
игрока», «загруженное притворяется нажатием» (и в состоянии, и в цитате), «магазин не зарегистрирован».

## Строки

Новых lang-ключей нет: страница и её 16 ключей из R2 не изменились (сверщик проверяет ровно 16),
ключ `serverVersion` — это настройки, а не перевод. `Origin::Settings` приходит в текст отказа той
же plain-строкой, что и R1/R2 (в текстах отказов имени переменной ключа нет намеренно). Единственное
новое пользовательское слово — `SAVED = "The saved setting"` внутри уже существующих текстов отказа;
если владелец захочет переводить и их, это отдельная строка для A10.

## Чего я не делал и почему (блоке́ры)

1. **cargo/clippy/fmt по-прежнему не запускались**: rustc/cargo на этой машине нет, зеркала закрыты
   egress-политикой. Всё, что я мог проверить без компилятора, проверено выше; 30 тестов модуля
   написаны, но здесь не компилировались. Отдельно: в R3 трогается сигнатура `CHOSEN`, и `net.rs` /
   `multiplayer.rs` читают её только через функции модуля (`chosen()`, `request()`, `selected_with_origin()`),
   но это рассуждение по grep, а не по компилятору.
2. **Строка не появляется в Extras-странице**: магазин не регистрирует `pages::Page`, потому что
   выбор — не переключатель, а значение из списка; строка настроек появляется сама, как только игрок
   нажал row. Это осознанно меньше, чем «настройка в UI», и не требует новых lang-ключей (A10
   переводит только R2).
3. **Значение по-прежнему не применяется к `HORIZON_OLDER_SERVERS`** и ни к чему на серверной
   стороне: сохранённый пин так же проверяется по пингу (правило R1), а не становится доверием.
4. Файл `horizon-extras.txt` пишется движком; я не добавлял собственного I/O, поэтому проверка
   «что реально после рестарта строка прочитана» — это уже стенд с `cargo test -p horizon-client
   version_select` (чистые тесты) и один ручной прогон UI.

## Дальнейшая работа

1. A8: `cargo test -p horizon-client version_select` (30 тестов), `clippy`, `fmt`.
2. Владелец: подтвердить `serverVersion` как имя ключа и `"The saved setting"` как цитату; при
   желании — строка на Extras-странице (`horizon_hooks::pages::register`) отдельным этапом.
3. A10: только 16 ключей R2; новых нет.
4. A11/A12: наполнение `TESTED` прогонами; persistence на это не влияет.

## Итог

```
agent: A7
task: T-0005-R3-A7 (сохранение выбора версии штатным settings::Store)
state: review
summary: выбор Server Version теперь настройка, а не только состояние процесса: `pub static SETTING`
  реализует horizon_hooks::settings::Store и владеет одной строкой `serverVersion:<text>` общего
  файла `horizon-extras.txt` (не своего файла, не env-переменной); читает и пишет её движок на пути
  загрузки/сохранения настроек, а поток клика трогает только Mutex, в котором теперь лежит пара
  (Origin, String) — отсюда новый Origin::Settings и цитата "The saved setting" с советом "Press
  Reset"; сохранение и загрузка идут через один и тот же remember()=classify-гейт, поэтому
  refused-значение (26.4, 778, мусор, пустое) не сохраняется и не пишется обратно; Reset снимает
  пару, и поскольку Extras::save перезаписывает файл, строка уходит вместе с выбором, чужие строки
  остаются; приоритет прежний: память (клик или файл) > HORIZON_SERVER_VERSION > Auto, дефолт
  без строки побайтово старый (Auto/Env), тексты R1 для переменной и R2 для меню не изменились;
  регистрация — в player_hooks::register() до horizon_hooks::engine::seal(), куда приходят и
  desktop, и launcher-сборка, и Android; TESTED/UNSUPPORTED/серверная часть/auth/античит/lang не
  тронуты, новых lang-ключей нет
patch: T-0005-R3-A7.patch — надстраиваемый строго поверх R1-A7 и R2-A7 на чистой
  9ef119ab186bf094f4e661768e569f784aabb565; 4 файла (version_select.rs +322, reconciler +260,
  player_hooks.rs +5, docs/native-client.md +10), 19 хунков, +564/−33, 42 435 Б, sha256
  6b2d27527f2c07d46fbc3c85762d4598f3a2fdf3b2142ac5d2708eb329fc62a2; доказано наложением R1->R2->R3
  в чистом worktree: все 7 изменённых файлов совпадают с tested-деревом (cmp), и там же RESULT: ok
tests: 30 unit-тестов модуля (6 новых: round-trip save/load, обратная совместимость без строки,
  отбрасывание неверного persisted value, клик поверх сохранённого, reset и чужие строки, конфликт
  имён ключа) + 25 тестов экрана R2 без изменений; cargo test/clippy/fmt НЕ запускались — rustc и
  cargo на машине нет, зеркала rust-lang.org/crates.io закрыты политикой egress; вместо этого:
  сверщик 222 ok / 0 failures / RESULT: ok (в том числе на последовательно наложенных R1+R2+R3),
  23/23 мутаций поймано, tree-sitter 0 ERROR и 0 строк >100, приватных/неразрешённых doc-ссылок нет
blocker: только запуск cargo и один ручной прогон настроек после рестарта; содержательных блокеров
  нет; отдельно — решение владельца про имя ключа и про строку на Extras-странице (не делал, чтобы
  не плодить UI без перевода)
next: A8 прогоняет cargo/clippy/fmt и проверяет файл после реального рестарта; владелец утверждает
  ключ serverVersion и цитату; A10 — только 16 строк R2 (новых нет); A11/A12 наполняют TESTED
```
