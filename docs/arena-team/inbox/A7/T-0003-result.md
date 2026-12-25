# T-0003 — этап 1 (A7): пилот MD3 в `crates/horizon-theme`

Артефакт этого этапа: `docs/arena-team/inbox/A7/T-0003-A7.patch` (рядом, в этой же ветке).
Он применяется к базе `65af189eb16a2de92fb3e416c3fd3a0adf6b2fa7` и содержит только новый модуль
`crates/horizon-theme/src/md3.rs` и три строки в `crates/horizon-theme/src/lib.rs` (`pub mod md3;`).
Реальные исходники в этой ветке не менялись: работа велась во временной копии `base == 65af189`,
в репозиторий положены только файлы результата.

---

## Цикл 1 — окружение и граница задачи

```
[START A7 / T-0003] Приступаю! Цель текущего этапа: проверить, чем можно строить и проверять
Rust в этой песочнице, и зафиксировать точную границу того, что я смогу доказать сам.
[COMMANDS] Выполняю: git status (чистота дерева), поиск cargo/rustc, git archive базы во
временный каталог, проверка сетевой политики песочницы (только заголовки, ничего не качаю).
[RESULT] Ветка arena/25848ad4-starling чистая, база 65af189. cargo/rustc в образе отсутствуют
(/usr/local/bin даёт только node/npm/yarn; есть cc/gcc и python3.11). isolation: полная копия
дерева базы в /tmp/a7-t0003/work, git init + коммит base, рабочее дерево чистое.
[CHECK] Пробы сети упёрлись в политику песочницы: static.rust-lang.org и index.crates.io —
SSL_ERROR_SYSCALL — политика egress разрешает только github.com, codeload/api, pypi.org,
files.pythonhosted.org, registry.npmjs.org). То есть ни rustup, ни crates.io недоступны:
`cargo test -p horizon-theme` в этой сессии физически неизвлекаем, и это блокер, а не лень.
[NEXT] Реализовать модуль и проверить его теми способами, которые в песочнице действительно
работают: независимая реализация той же математики на Python плюс разбор файла Rust-грамматикой.
```

## Цикл 2 — модуль

```
[START A7 / T-0003] Приступаю! Цель текущего этапа: минимальный реальный MD3-модуль ролей —
светлая и тёмная палитры из одного seed-цвета, плюс unit-тесты контрастности; ничего из этого
не должно влиять на вид по умолчанию.
[COMMANDS] Выполняю: читаю crate (lib.rs, glass.rs, night.rs), чтобы взять его же цвета
(0xRRGGBB), его же WCAG-контраст и его же OKLab; пишу md3.rs во временной копии; правлю только
объявление модуля в lib.rs; потом пересобираю ту же математику на Python и прогоняю на ней
каждое утверждение теста.
[RESULT] crates/horizon-theme/src/md3.rs: 754 строки, 32 роли M3 (Role::ALL), шесть палитр из
seed (PRIMARY/SECONDARY/TERTIARY/NEUTRAL/NEUTRAL_VARIANT/ERROR), тон = L* 0..100,
Scheme::light(seed) / Scheme::dark(seed), tone-adjuster, Scheme::css() в формате токенов сайта.
11 unit-тестов. lib.rs: +3 строки, только `pub mod md3;`.
[CHECK] git apply --check на чистой базе 65af189 — OK (и отдельно --check на реальном дереве
репозитория, только проверка, ничего не применилось). apply → повторный diff даёт побайтово тот
же патч; применённые файлы совпадают с рабочими (cmp/diff -q). Патч: 2 файла, +757 строк.
Python-модель, собранная из таблиц этого же файла: 246 seed-цветов × 2 оформления, 0 падений.
Разбор md3.rs и lib.rs Rust-грамматикой (tree-sitter 0.27 / tree-sitter-rust): ошибок 0.
[NEXT] Слово за A8: применить патч там, где есть Rust, и запустить cargo test/clippy/fmt.
```

---

## Что в модуле

- **Роли.** `Role` — 32 именованные роли M3 (`primary` … `inverse-primary`), `Role::ALL`,
  `name()` (kebab-case = имя CSS-переменной без `--md3-`), `index()`, `palette()`.
- **Палитры.** `seed(0xRRGGBB) -> Palette` читает hue/chroma через `crate::glass::oklab` ( crate
  уже оперирует OKLab); `palettes(seed)` даёт шесть палитр по коэффициентам chroma из M3 и с
  clamp `0.015..0.19`; `error` — фиксированный красный, seed на него не влияет.
- **Тон.** `luminance_of_tone(t)` — определение шкалы (`L*` → CIE Y), `l_for_tone(t)` — тот же тон
  как OKLab L (`cbrt(Y)`), `oklch_to_hex` — через `crate::glass::from_oklab`, с тем же клипом
  каналов, что делает CSS.
- **Схемы.** `Scheme::light` / `Scheme::dark` собираются из таблиц `LIGHT_TONES` / `DARK_TONES`
  (строка на роль, так что таблица не может разъехаться с `Role`) и дают `color(role)`,
  `tone(role)`, `css()`.
- **Контраст.** `ADJUSTMENTS` — 19 пар `(role, against, min)`: 4.5 для текста по WCAG AA, 3.0 для
  outline. `adjust()` двигает тон роли шагом 2 прочь от цвета-фона, пока пара не возьмёт норму,
  и не трогает его, если норма уже выполнена. С поставленной таблицей тонов он не двигает ничего
  ни на одном из проверенных seed — цвета остаются тонами M3, а не подгонкой.

Честная оговорка: палитры M3 построены на HCT (CAM16). Здесь те же номера тонов проведены через
OKLab, который уже есть в crate, поэтому оттенки близки к `material-color-utilities`, но не
совпадают побайтово. Обещание модуля сформулировано не про «как у Google», а про проверяемое:
подпись читаема на своём фоне при любом seed — это и замеряют тесты.

## Тесты (11) и что они утверждают

| тест | утверждение |
| --- | --- |
| `roles_line_up_with_the_m3_list` | имена/индексы ролей совпадают со списком M3, имена уникальны, обе таблицы тонов накрывают каждую роль ровно один раз |
| `tones_are_m3_lightness` | тон 0 = чёрный, 100 = белый (±1 на канал), `L*` 50 = Y 0.184187, тон за краем шкалы = край |
| `tones_get_lighter_monotonically` | 11 шагов палитры строго светлеют по WCAG-яркости |
| `the_accent_scheme_clears_wcag_aa` | на seed `0x5b3fd6` (штатный акцент `crate::LIGHT`) все 19 пар берут норму в обоих оформлениях |
| `every_seed_clears_wcag_aa` | 60 hue × 4 chroma × 2 оформления + 6 «бытовых» seed (серый, чёрный, белый, `0x14111d`, `0xf2c46b`, `0x5865f2`) = 492 сборки схем, все с нормой |
| `surfaces_step_apart` | поверхности различимы как ступени (≥1.03), `outline-variant` ≥1.5 к surface, inverse-плитка отделена |
| `the_appearances_are_the_opposite_ends` | светлое оформление светлое (Y surface > 0.8), тёмное тёмное (< 0.2), акцент и inverse-плитка на своих концах шкалы, `surface == background` |
| `the_tone_adjuster_moves_only_as_far_as_it_must` | проходящая пара не двигается; при требовании 12:1 тон 40 уходит ≤26 и норму берёт; тёмная подпись поднимает тон ≥60; 21:1 берут только края шкалы |
| `a_grey_seed_is_dull_but_usable` | серый seed → chroma на clamp, error-hue остаётся фиксированным, схема всё равно читаема |
| `css_writes_every_role_once` | ровно 32 строки `--md3-*`, порядок как в `Role::ALL`, значения — hex 6 цифр |
| `the_shipped_look_does_not_read_this_module` | `crate::css()` не содержит `--md3-`, а `LIGHT/DARK/BLOCKS_LIGHT/BLOCKS_DARK.accent` равны значениям из `65af189` |

Последний тест — это и есть граница «не менять вид по умолчанию»: модуль нельзя подключить к
launcher/game/theme, не пройдя этот тест впустую.

## Независимая проверка без Rust-тулчейна

1. **Эталонная модель.** Та же математика (OKLab-матрицы, клипы, WCAG-яркость, тон→L*, тот же
   adjuster) переписана на Python; таблицы ролей, тонов, палитр и пар `ADJUSTMENTS` для неё не
   перепечатывались, а **разбираются из `md3.rs`**. Прогон: 246 seed × 2 оформления — 0 падений;
   отдельные проверки adjuster'а дают тон 40→22 при норме 12:1 и 50→70 при тёмной подписи,
   как и утверждает тест.
2. **Разбор файла.** `tree-sitter` + `tree-sitter-rust` (установлены с PyPI — разрешённый хост):
   `md3.rs` и `lib.rs` парсятся без узлов `ERROR`/`MISSING`; проверка по дереву: 32 варианта enum,
   32+32 строки тонов (уникальные, покрывают все роли), 19 строк `ADJUSTMENTS` с известными
   ролями, арности вызовов совпадают с определениями, поля struct-литералов существуют,
   сравнений float через `assert_eq!` не осталось, строк >100 символов нет, табличных символов и
   хвостовых пробелов нет.
3. **Патч.** `git apply --check -p1` на чистом дереве базы (`git worktree` от base-коммита) — OK;
   `git apply --check` против реального дерева репозитория — OK (проверка, ничего не применено);
   apply → повторный `git diff` побайтово равен исходному патчу.
   `sha256` патча: `c6a5b5797bbc8a9c3ccbb6e19827020f73683af928574fd0cd416c9008f77922`
   (`md3.rs`: `801af2a7b7ef5d0fe4c074a0a9f532010767ace722dba93e82ee0c22b6c3d5aa`).

**Чего я не сделал и не могу сделать здесь:** `cargo test -p horizon-theme` не запускался — в
образе нет rustc/cargo, а `static.rust-lang.org` и `index.crates.io` закрыты политикой egress
песочницы. Значит «тесты проходят» — это утверждение модели и разбора, а не cargo: формально
(типы, имена в resolve, borrow-check, `cargo fmt --check`, clippy) патч не проверен. A8 должен
прогнать его на своей машине; если fmt/clippy найдут косметические расхождения, правка форматирования
не меняет математику и не требует переделки этапа.

## Воспроизвести (там, где есть Rust)

```sh
git worktree add ../t0003-a7 65af189eb16a2de92fb3e416c3fd3a0adf6b2fa7
cd ../t0003-a7
git apply --check -p1 /path/to/T-0003-A7.patch && git apply -p1 /path/to/T-0003-A7.patch
cargo test -p horizon-theme
cargo clippy -p horizon-theme --all-targets -- -D warnings
cargo fmt -p horizon-theme -- --check
```

Ожидаемо: 11 новых тестов проходят; существующие (`tokens_css_is_up_to_date`, тесты `glass`
и `night`) не затрагиваются — `css()`, `LIGHT`, `DARK`, `BLOCKS_*`, `night::*` в патче не изменились.

## Сгенерированные схемы (seed `0x5b3fd6`, акцент launcher'а)

Эти значения считаются модулем (и сверены моделью), чтобы A9–A11 могли смотреть на числа, а не
на описание:

```
light: primary #5743c3 on-primary #fefeff container #d4cfff on-container #21006e
         secondary #595983 tertiary #89416e error #a9251c
         surface #f8f9ff on-surface #1b1b20 surface-variant #dfe1f6 on-surface-variant #444556
         containers #fefeff #f2f3fa #ededf4 #e1e2e9 #dcdce3
         outline #747588 outline-variant #c4c5d9 inverse #303035 on-inverse #f0f0f7
dark:    primary #b9b2ff on-primary #303035 container #4226a6 on-container #d4cfff
         secondary #c0c2f1 tertiary #fba9d9 error #ff9785
         surface #131318 on-surface #e1e2e9 surface-variant #444556 on-surface-variant #c4c5d9
         containers #0e0e12 #1b1b20 #1f1f24 #29292f #38393e
         outline #8e8fa2 outline-variant #444556 inverse #e1e2e9 on-inverse #303035
```

Контрасты light-схемы по таблице `ADJUSTMENTS` (минимумы 4.5 / 3.0): primary 6.95, secondary 6.55,
tertiary 6.84, error 7.02, контейнеры 10.98 / 13.2 / 11.9 / 9.04, surface 16.32, surface-variant
7.28, контейнеры под on-surface 17.02 / 15.5 / 14.72 / 13.28 / 12.57, outline на surface 4.30,
inverse 11.57. Тёмная схема: 6.80 / 7.64 / 7.36 / 6.26, контейнеры 6.88 / 7.19 / 6.89 / 5.81,
surface 14.34, outline 5.82, inverse 10.16.

## Границы и согласование

- Патч трогает только `crates/horizon-theme/src/{md3.rs,lib.rs}`; чужих файлов нет.
- В этой ветке опубликованы только `T-0003-A7.patch` и этот файл. Никаких изменений `main`
  (`starling`) или общей ветки `arena-team`, PR не открывал, ничего не объединял.
- Секретов в артефактах нет; совпадение подстроки «tokens» в патче — это слово `tokens.css`
  в doc-комментарии.
- Этап 2 (A8) — независимая проверка; этап 4 (A12) — QA сборки. Сборку APK и подключение ролей
  к реальному виду я не делал и не предлагаю: разрешения на это нет.

## Итог

```
agent: A7
task: T-0003 (этап 1, пилот MD3)
state: review
summary: модуль md3.rs (32 роли M3, light/dark из seed, tone adjuster, css()) + 11 unit-тестов
  контрастности, изолированным патчем T-0003-A7.patch на базе 65af189; вид по умолчанию не
  затронут (проверяется тестом); apply --check на чистой базе проходит
tests: cargo test -p horizon-theme НЕ запускался (нет rustc/cargo; static.rust-lang.org и
  index.crates.io закрыты egress-политикой песочницы). Вместо этого: та же математика на Python,
  таблицы разобраны из самого md3.rs — 492 сборки схем (246 seed × 2 оформления), 0 падений;
  разбор md3.rs/lib.rs tree-sitter-rust без ошибок; git apply --check OK (чистая база 65af189 и
  реальное дерево); apply → повторный diff побайтово равен патчу
blocker: нет для этапа 1; блокер только в запуске cargo (тулчейн вне песочницы) — закрывается на
  стороне A8
next: A8 применяет патч и прогоняет cargo test/clippy/fmt; замечания по форматированию правлю
  сразу, замечания по математике — только через конкретного владельца
```
