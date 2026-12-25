# T-0003 — этап 3 (A9): точка подключения минимального MD3-модуля

Задача: T-0003, этап 3 — «проверка подходящих точек рендера … без изменения поведения».
База для чтения: `starling` @ `65af189eb16a2de92fb3e416c3fd3a0adf6b2fa7`, ветка `arena/2e8b9a17-starling`.
Метод: только чтение исходников базы; код не писался, реальные исходники не менялись.

---

## [START A9 / T-0003]

Цель этапа: независимо проверить, к какой точке подключается минимальный MD3-модуль из
`crates/horizon-theme` (этап 1, A7) — к `menu_style` / `settings_shell` / `HudBatch`, — и
предложить минимальный контракт и порядок интеграции с сохранением vanilla.

Ограничения, принятые до начала: правки исходников запрещены; разрешена публикация только
этого файла результата в своей рабочей ветке; PR не открывается; основная и общая ветки не
трогаются.

## [COMMANDS]

Выполнялись только читающие команды:

1. `git status --porcelain`, `git branch --show-current`, `git log` — состояние ветки и чистота
   дерева (чисто; HEAD = `65af189`).
2. `grep -rn "menu_style" crates/` — полный список потребителей стиля.
3. `find/grep` по `crates/horizon-theme`, `crates/horizon-client-render/src/menu_style.rs`,
   `graphics_style.rs`, `settings_shell.rs`, `hud.rs`, `hud_kit/tabs.rs`,
   `crates/horizon-client/src/{horizon_look.rs,ui_theme.rs,entry.rs}`.
4. `grep` по `crates/horizon-client/src/android_control_theme.rs` и `android_control_ui.rs` —
   поиск уже существующей Material-3-реализации в репозитории.
5. `cat crates/horizon-client-render/Cargo.toml`, `crates/horizon-client/Cargo.toml` — проверка
   границ слоёв.
6. `grep` по `docs/layers.md`, `docs/design-system.md` — документированные правила.
7. `cargo --version` / `rustc --version` — проверка наличия тулчейна (в песочнице его нет).

## [RESULT]

### 1. Точка подключения — ровно одна

`menu_style::install(MenuStyle)` — `crates/horizon-client-render/src/menu_style.rs:138`.
Хранилище — `OnceLock` (`menu_style.rs:133`), чтение — `menu_style::get()` (`menu_style.rs:143`).

Единственный вызов в репозитории: `crates/horizon-client/src/horizon_look.rs:13`
(внутри `horizon_look::give()`), который вызывается один раз при старте —
`crates/horizon-client/src/entry.rs:129`.

Движковый контракт (`menu_style.rs:16-85`), `Clone + Copy`, без `Default`:

| Структура | Поля | Смысл |
|---|---|---|
| `MenuStyle` | `settings`, `overlay`, `sizes`, `fonts` | весь «вид» меню |
| `SettingsColours` | 11 (`page`, `ink`, `ink_soft`, `muted`, `outline`, `accent`, `face`, `face_hover`, `success`, `warn`, `danger`) | цвета экранов настроек |
| `OverlayColours` | 9 (`page`, `backdrop_muted`, `ink`, `ink_soft`, `rule`, `accent`, `on_accent`, `lit`, `lit_edge`) | цвета оверлеев поверх игры |
| `Sizes` | 10 | типографика и формы в dp |
| `Fonts` | 4 | TrueType-фейсы |

Цвета — `0xRRGGBB`, размеры — dp. `NEUTRAL` (`menu_style.rs:93`) — вид «ничего не задано»:
ванильные серые и цвета чата. `install` одноразовый: второй вызов сохраняет первый и
возвращает `false` → переключение темы в рантайме невозможно, выбор делается только при старте.

### 2. Кто читает стиль (граф потребителей)

`grep -rn "menu_style" crates/` даёт ровно шесть файлов-потребителей:

1. `crates/horizon-client-render/src/graphics_style.rs` — «look» экранов настроек; в нём же
   комментарий: *«a menu theme replaces this module»* (`graphics_style.rs:3`).
2. `crates/horizon-client-render/src/hud_kit/tabs.rs` — полоса страниц/оверлеи.
3. `crates/horizon-client-render/src/radial_overlay.rs` — оверлей радиального меню.
4. `crates/horizon-client/src/ui_theme.rs` — оверлеи (OSK, Stats, тач-контролы): палитра, размеры,
   шрифты.
5. `crates/horizon-client/src/game/runtime/loading_screen.rs` — шрифты загрузочного экрана.
6. `crates/horizon-client/src/horizon_look.rs` — сборка и установка стиля.

Ключевое наблюдение для «сохранения vanilla»: **ванильные экраны стиль не читают** — это
заявлено в док-комментарии `menu_style.rs:1-10` («Vanilla's screens never read it»). Значит,
любой новый токен, попавший в `menu_style`, физически не может изменить ванильный экран.

### 3. Связь `settings_shell` → `menu_style`

`settings_shell.rs` (2926 строк) не обращается к `menu_style` напрямую: он импортирует
`graphics_style as style` (`settings_shell.rs:12`) и рисует только через него — 126 обращений
`style::` (83 `style::fill`, 13 `style::muted`, 11 `style::fill` и т. д.).

`graphics_style.rs` — единственный «look»-слой шелла:

* цвета — из `menu_style::get().settings` (хелпер `b()`, `graphics_style.rs:17-20`);
* **геометрия — константы самого модуля** (`graphics_style.rs:143-166`): `ROW=20`,
  `GROUP_ROW=14`, `PAGE_ROW=16`, `CONTROL_W=112`, `CONTROL_H=16`, `SEARCH_H=16`,
  `SCROLLER_W=6`, `DOCK_H=50`, `BUTTON_H=20`, `INSET=10`, `TITLED=300`. Из `menu_style` берутся
  только цвета; `Sizes` в `graphics_style` не используются вовсе.

Отдельно: полоса страниц шелла рисуется не `graphics_style`, а `hud_kit::tabs`
(`settings_shell.rs:1901` — `tabs::collapsed`, `settings_shell.rs:1945` — `tabs::draw`), а она
берёт цвета из `OverlayColours` (`tabs.rs:44-47`) плюс жёстко зашитые белые
(`tabs.rs:63-66`: `PIP_OFF`, `PIP_ON`, `NAME`, `SELECTED_FILL`) и `tabs.rs:154-176` — рисование.
Практический вывод: цветовая замена только `SettingsColours` оставит полосу страниц в старом
виде — пилот должен либо маппить и `OverlayColours`, либо сознательно оставить смешанный вид.

### 4. Границы слоёв (главное ограничение контракта)

* `crates/horizon-client-render/Cargo.toml`: `horizon-theme` указан **только** в
  `[dev-dependencies]` (секция начинается со строки 97, зависимость — строка 102). В рантайме
  движок не зависит от `horizon-theme`.
* `crates/horizon-client/Cargo.toml:84` — `horizon-theme` в обычных зависимостях платформенного
  крата `horizon-client`.

Следствие: MD3-токены из `crates/horizon-theme` **не могут** попасть в движок напрямую.
Единственное место, где токены превращаются в движковые структуры, — `horizon-client`
(`horizon_look.rs`), который уже является точкой установки. Это и есть правильное место
маппинга MD3 → `MenuStyle`; `horizon-client-render` трогать для этого не нужно.

### 5. Что MD3 может в текущем рендере, а что нет (HudBatch)

`HudBatch` — `crates/horizon-client-render/src/hud.rs:2349`. Цвет HUD-кодировки `0xAABBGGRR`
(`hud::rgba`, `hud.rs:2406`; `menu_style::hud_colour`, `menu_style.rs:148`; `hud_kit::colour`,
`hud_kit.rs:29`).

Доступные примитивы:

| Примитив | Строка | Ограничение для MD3 |
|---|---|---|
| `fill` | `hud.rs:2786` | только осевой прямоугольник |
| `fill_quad` | `hud.rs:2796` | произвольный 4-угольник |
| `fill_gradient` | `hud.rs:2802` | вертикальный градиент |
| `rect_uv` / `sprite*` | `hud.rs:2644`, `2656` | текстуры атласа |
| `text_styled` | `hud.rs:2846` | текст |

Скруглённого прямоугольника и тени/elevation в `HudBatch` **нет**. Скругления существуют только
в слое `ui_theme::Ui::rounded` (`crates/horizon-client/src/ui_theme.rs:496`) — это оверлеи
(OSK, тач-контролы), а не `settings_shell`.

Итог: в текущей архитектуре минимальный MD3-пилот = **цветовые токены** (surface/on-surface/
primary/…). MD3-геометрия (радиусы 8/12, state layers, elevation) потребовала бы новых примитивов
в движке и правок `graphics_style` — это отдельная задача, вне пилота.

### 6. Уже существующий Material 3 в репозитории (риск дублирования)

`crates/horizon-client/src/android_control_theme.rs`: `ThemePreset` (строка 2100) с
`DaylightFrost` — «High-contrast Material 3 light» (строка 2145), палитра `palette_rgb`
(строка ~2186); `android_control_ui.rs` — MD3 Expressive: тональные контейнеры (4416),
8dp-трек слайдера (4451), тональная поверхность (5038).

То есть MD3-опыт в проекте уже есть, но в другом крате и в другой подсистеме (тач-контролы).
Варианты для этапа 1: (а) новый независимый набор MD3-токенов в `horizon-theme`;
(б) свести существующий MD3-опыт в один общий модуль. Рекомендация — (б) (один источник
правды), но это увеличивает объём этапа 1 и требует решения владельца.

### 7. Документированные правила, которые затрагивает MD3

* `docs/design-system.md:174` — **«Blocks, not rounded cards. Every surface is square»**:
  текущая игровая палитра принципиально квадратная, без скруглений и теней.
* `docs/design-system.md:40-41` — контраст: каждая текстовая пара проходит WCAG AA в обеих
  палитрах, тесты лежат в `horizon-theme`.
* `docs/design-system.md:151-152` — игровые экраны настроек берут Blocks-палитру «в более
  лёгкой форме» через `graphics_style.rs` и общий `settings_shell.rs`.
* `docs/layers.md` (M6) — движковые краты не зависят от платформенных; отсюда §4.

Следствие: MD3 — это **вторая тема**, а не замена Blocks. Пилот не должен менять Blocks и не
должен включаться по умолчанию.

### 8. Готовые места для токенов и тестов

* Палитры-образцы в `crates/horizon-theme/src/lib.rs`: `Palette` (`367`), `LIGHT` (`392`),
  `DARK` (`408`), `Blocks` (`429`), `BLOCKS_DARK` (`469`), `BLOCKS_LIGHT` (`495`).
* Радиусы и размеры: `RADIUS=8` (`267`), `RADIUS_PLATE=12` (`268`), `CONTROL_LARGE=40` (`276`).
* Готовый хелпер контраста: `horizon_theme::contrast` (`lib.rs:600`) — `pub`, доступен новому
  модулю.
* Образцы тестов контрастности: `blocks_text_meets_wcag_aa_in_both_appearances` (`lib.rs:771`),
  `menu_text_meets_wcag_aa_over_a_bright_backdrop` (`lib.rs:833`), `contrast_matches_known_values`
  (`lib.rs:861`).
* Генерация CSS-токенов: `horizon_theme::css()` (`lib.rs:618`) → `cargo run -p xtask -- tokens`
  (`xtask/src/main.rs:181`). Пока решение по сайту/лаунчеру не принято, MD3-токены в `css()`
  **не добавлять**.
* Переключатель «не включать по умолчанию»: механизм `horizon.txt` уже есть —
  `ui_theme::preference` (`ui_theme.rs:21`), `set_preference` (`ui_theme.rs:29`); пример
  использования ключа — `crates/horizon-client/src/game/network/friends.rs:48`.
* Готовый список feature-флагов крата `horizon-client` — `Cargo.toml`, секция `[features]`
  (`horizon-extras`, `friends`, …).

---

## Минимальный контракт (предложение)

### Контракт 1 — модуль токенов в `crates/horizon-theme` (этап 1, A7)

Только данные и чистые функции; ноль зависимостей; ноль ссылок на движок.

```rust
pub mod md3 {
    /// Одна палитра MD3 на одно «появление» (светлое/тёмное).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Md3Palette {
        pub surface: u32,            // 0xRRGGBB
        pub on_surface: u32,
        pub surface_variant: u32,    // tonal container
        pub on_surface_variant: u32,
        pub surface_container_high: u32,
        pub on_surface_container_high: u32,
        pub primary: u32,
        pub on_primary: u32,
        pub primary_container: u32,
        pub on_primary_container: u32,
        pub outline: u32,
        pub outline_variant: u32,
        pub error: u32,
        pub on_error: u32,
        pub error_container: u32,
        pub on_error_container: u32,
        pub scrim: u32,
        pub dark: bool,
    }
    pub const LIGHT: Md3Palette = /* … */;
    pub const DARK: Md3Palette = /* … */;
    /// Обе палитры в одном виде: `md3::palette(dark: bool)`.
    pub fn palette(dark: bool) -> &'static Md3Palette;
}
```

Обязательные свойства контракта:

1. **Светлая и тёмная палитры** в одном модуле (требование этапа 1).
2. **Контрастные тесты** тем же хелпером `horizon_theme::contrast` (`lib.rs:600`) по образцу
   `blocks_text_meets_wcag_aa_in_both_appearances` (`lib.rs:771`): минимум — `on_surface` /
   `on_surface_variant` / `on_primary` / `on_error` на своих контейнерах, `primary` на
   `surface`/`surface_container_high` (цель AA 4.5:1).
3. **Токены не попадают в `css()`/`tokens.css`** без отдельного решения владельца по сайту и
   лаунчеру.
4. Модуль **не подключается** никуда: установка — отдельная задача (шаг 3 ниже).

### Контракт 2 — маппинг MD3 → движковые роли

Маппинг живёт **только** в `crates/horizon-client` (платформенный слой) и возвращает
`horizon_client::menu_style::MenuStyle`.

Важно: роли движка (`SettingsColours.page/ink/ink_soft/muted/outline/accent/face/face_hover/
success/warn/danger`) — это **не** MD3-роли. Маппинг MD3 → `SettingsColours`/`OverlayColours`
должен быть явной таблицей «роль → роль», согласованной владельцем, а не выводиться по
совпадению цвета. MD3-пилот может ограничиться палитрой и не трогать `Sizes`/`Fonts`
(они приходят из `horizon-theme` отдельно и сейчас дают текущий вид).

### Контракт 3 — «не включать по умолчанию» и сохранение vanilla

1. `menu_style::install` вызывается **один раз** → «не по умолчанию» означает «не вызывать
   `install` с MD3-стилем в обычной сборке».
2. Предлагаемый переключатель — feature-флаг крата `horizon-client` (рядом с `horizon-extras`,
   `friends` в `[features]`), а не рантайм-настройка: при выключенном флаге
   `horizon_look::give()` остаётся ровно как сейчас (Blocks-палитра), при включённом —
   собирается MD3-`MenuStyle`. Альтернатива для пользовательского выбора — ключ в `horizon.txt`
   (`ui_theme::preference`), но решение всё равно принимается один раз при старте, до `install`.
3. `NEUTRAL` (`menu_style.rs:93`) остаётся дефолтом движка, когда `install` не вызван.
4. Ванильные экраны не читают `menu_style` → MD3-токены в них не попадают по построению;
   в QA (A12) это проверяется явно.

---

## Порядок интеграции (предлагаемый)

| Шаг | Кто | Содержание | Приёмка |
|---|---|---|---|
| 0 | A7 | Модуль `md3` в `crates/horizon-theme`: палитры light/dark + контрастные тесты; изолированный patch; **не подключён** | `cargo test -p horizon-theme` зелёный; дефолтная сборка не меняется; `md3` нигде не импортируется |
| 1 | A8 | Независимая проверка patch apply и тестов | подтверждение или точный блокер |
| 2 | A9/A10/A11 | Проверка точек рендера, доступности/локализации, производительности — **без изменения поведения** | этот отчёт + отчёты A10/A11 |
| 3 | A7/A1 | Маппинг-таблица MD3 → `SettingsColours`/`OverlayColours` в `horizon-client`, за feature-флагом | unit-тест: при выключенном флаге `MenuStyle` побайтово равен текущему |
| 4 | A7 | Первый видимый экран — **только** шелл настроек (`graphics_style` + `settings_shell`), т.к. он рисуется целиком через `graphics_style` | скриншот/снимок-тест; ванильные экраны не изменились |
| 5 | A7 | Полоса страниц: либо маппинг `OverlayColours`, либо решение о смешанном виде (`tabs.rs` рисует своими белыми) | решение зафиксировано в таске |
| 6 | A7/A10 | Оверлеи (`hud_kit::tabs`, `radial_overlay`, `ui_theme`) — отдельной задачей | каждый экран — отдельный шаг |
| 7 | A12 | Интеграционный QA: сборка только из согласованной ветки; проверка, что ванильные экраны не читают новые токены | отчёт; APK не публикуется |

Шаги 3-7 вправе делать только те, кому владелец назначит соответствующую задачу; в текущем
этапе (3) никаких правок кода не производилось.

---

## Риски и наблюдения

1. **Конфликт с документированным дизайном.** `docs/design-system.md:174` требует квадратные
   поверхности («Blocks, not rounded cards»). MD3 со скруглениями и тональными контейнерами
   этому прямо противоречит. Поэтому MD3 — отдельная, недефолтная тема; «заменять ли Blocks»
   — решение владельца, а не агента.
2. **Дублирование MD3.** Уже есть MD3-реализация в `android_control_theme.rs`/`android_control_ui.rs`
   (§6). Нужен один источник правды; выбор (а)/(б) — за владельцем.
3. **Смешанный вид на первом экране.** Полоса страниц рисуется из `OverlayColours` и жёстких
   белых (`tabs.rs:63-66`) — цветовая замена `SettingsColours` её не покрывает (§3).
4. **Локализация.** Строки шелла идут через `lang::get` (`settings_shell.rs:382`, `396`, `419`,
   `764`, `2318`), в том числе `lang::get(cost.label())` (`settings_shell.rs:2318`) — подписи
   стоимости локализуются. Токены тем не затрагивают текст, но новые подписи (например
   «Cost») не должны обходить `lang`; `Cost::label` (`graphics_style.rs:36-49`) отдаёт строки
   напрямую и полагается на `lang::get` на стороне шелла.
5. **Доступность.** `graphics_style` рисует полупрозрачные слои (`hover` = ink@18, `open` = ink@26,
   `veil` = page@77, `glass` = page@118) — при новой палитре альфы умножаются на новые цвета,
   и контраст `muted`/`soft` на hover-пластине надо перепроверить для MD3-палитры (зона A10/A11).
6. **Производительность.** `menu_style::get()` — `OnceLock`, атомарная нагрузка на каждое чтение;
   `graphics_style` читает его на каждый `fill` — ожидаемое влияние нулевое. Если MD3-палитра
   начнёт читаться пофайлово в горячем пути кадра — нужен замер (A11), иначе кеш на уровне
   `horizon_look`.
7. **Форма `hud_colour`.** Любой новый токен должен проходить через `menu_style::hud_colour`
   (`menu_style.rs:148`) / `hud_kit::colour` (`hud_kit.rs:29`), иначе порядок байт ARGB/BGRA
   разъедется.

## Что не делалось в этом отчёте

Код не писался; реальные исходники не менялись; ничего не коммитилось, кроме этого файла
результата; PR не открывался; основная и общая ветки не тронуты; секреты не извлекались.

## [CHECK]

Проверено (только чтением):

* единственность точки установки — `menu_style.rs:138`, `horizon_look.rs:13`, `entry.rs:129`;
  других вызовов `menu_style::install` в репозитории нет (`grep` по `crates/`);
* полный список потребителей стиля — 6 файлов (перечислены в §2);
* `settings_shell` не обращается к `menu_style` напрямую — только через `graphics_style`
  (126 обращений `style::`);
* границы слоёв — `horizon-theme` в `horizon-client-render` только как dev-зависимость
  (`Cargo.toml:97`, `:102`), в `horizon-client` — как обычная зависимость (`:84`);
* примитивы `HudBatch` — заливка прямоугольником/4-угольником/градиентом, скруглений и теней
  нет (`hud.rs:2644`, `2786`, `2796`, `2802`); скругления есть только в `ui_theme::Ui::rounded`
  (`ui_theme.rs:496`) — это слой оверлеев, не шелла;
* геометрия шелла задана константами `graphics_style.rs:143-166`, а не `menu_style::Sizes`;
* палитры, хелпер контраста и образцы тестов в `crates/horizon-theme/src/lib.rs:367/392/408/
  429/469/495/600/771/833`;
* существующая MD3-реализация — `android_control_theme.rs:2100/2145/2186`,
  `android_control_ui.rs:4416/4451/5038`;
* правила документации — `docs/design-system.md:40-41/151-152/174`, `docs/layers.md` (M6);
* чистота рабочего дерева до и после работы; в коммит попал только этот файл.

Не проверено (ограничение окружения): запуск тестов невозможен — в песочнице нет Rust-тулчейна
(`cargo`/`rustc` не найдены, `cargo test -p horizon-theme` завершается «command not found»).
Поэтому все утверждения — из исходников, а не из прогона тестов; это нужно учесть при приёмке
этапа 1.

## [NEXT]

Следующий шаг: передать этот отчёт и отчёты A10/A11 координатору; владельцу — решить два
открытых вопроса (1) «MD3 как вторая тема или замена Blocks»; (2) «общий модуль MD3-токенов
с `android_control_theme` или независимый». Код и реальные исходники в этом этапе не менялись;
дальнейшие изменения — по отдельным задачам с согласованной веткой.

---

## Итоговый статус

```
agent: A9
task: T-0003
state: done
summary: Независимо (только чтением исходников базы 65af189) проверена точка подключения минимального MD3-модуля: она ровно одна — menu_style::install(MenuStyle) (menu_style.rs:138), вызывается один раз при старте из horizon_look::give() (horizon_look.rs:13, entry.rs:129); движок читает стиль через menu_style::get() (OnceLock), а шелл настроек рисует только через graphics_style, который берёт из стиля 11 цветов SettingsColours (геометрия шелла — константы graphics_style.rs:143-166, не токены). Граница слоёв: horizon-client-render зависит от horizon-theme только как dev-зависимость (Cargo.toml:97,102), поэтому маппинг MD3→MenuStyle обязан жить в крате horizon-client. HudBatch умеет только осевые прямоугольники/4-угольники/градиент (hud.rs:2644,2786,2796,2802) — скруглений и elevation нет, значит минимальный MD3-пилот = цветовые токены. Предложены минимальный контракт (модуль md3 в horizon-theme с палитрами light/dark и контрастными тестами на существующем horizon_theme::contrast; явная таблица MD3→SettingsColours/OverlayColours в horizon-client; opt-in через feature-флаг и/или horizon.txt при одноразовом install) и порядок интеграции из 7 шагов, начинающийся с неизменённого этапа 1. Код не писался, исходники не менялись, PR не открывался.
tests: не запускались — в песочнице отсутствует Rust-тулчейн (cargo/rustc: command not found); проверка выполнена только чтением исходников и grep по базе 65af189
blocker: нет по публикации результата; открытые вопросы к владельцу — (1) MD3 как вторая тема рядом с Blocks или замена Blocks (docs/design-system.md:174 требует квадратные поверхности), (2) общий ли модуль MD3-токенов с уже существующей MD3-реализацией в android_control_theme.rs:2100
next: ждать решения владельца по двум открытым вопросам; дальнейшие изменения кода — отдельными задачами A7/A8/A12 с согласованной веткой
```
