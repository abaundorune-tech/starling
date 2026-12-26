agent: A12
task: T-0006-A12
kind: read-only QA (static), no code changes
state: done

START:
- Задача владельца: независимая статическая проверка реального меню выбора версии и интеграции
  состояния A7 R4 + совместимость MD3: touch hitboxes, клавиатура, прокрутка/масштабирование на
  узких экранах, выбранная строка, reset, доступность. Точные API/файлы и минимальные
  рекомендации A9. Не редактируй код — только отчёт. Не выдавать статику за GUI/Android тест.
- База: публичный 9ef119ab186bf094f4e661768e569f784aabb565 (ветка preview-quarry-java-versions)
  + 9 патчей из манифеста A11 T-0005-R5 (A7 R1–R4, A8 R2, A9 R3, A10 R1/R4, A11 R1; исключены
  A9 R1, A10 R2). R5-A7 не применялся. MD3-цепочка проверена отдельно (7 патчей на 65af189).

COMMANDS:
- git fetch веток A7/A8/A9/A10/A11 + preview-quarry-java-versions; извлечение 9 патчей;
  sha256 всех 9 совпали с манифестом A11 (A7 R1 12b6bd50…, R2 930755f2…, R3 6b2d2752…,
  R4 10118dd9…, A8 R2 57e120a9…, A9 R3 58538f22…, A10 R1 9c516034…, A10 R4 8bfb00c6…,
  A11 R1 a6363963…).
- git worktree add --detach /tmp/t0006-work 9ef119ab…; git apply --check + apply всех 9 по
  порядку — 9/9 OK; затронутые пути (17) совпадают с манифестом.
- Чтение и проверка: crates/horizon-client/src/multiplayer.rs (меню/скрин Version),
  crates/horizon-client/src/net/version_select.rs (интеграция состояния, A7 R4),
  crates/horizon-client-render/src/ui.rs (Scroll), crates/horizon-client-render/src/widgets.rs
  (a11y-регистр), lang json (en_us/ru_ru), A9 R3 patch, цепочка MD3.
- Независимая проверка MD3-цепочки: 7 патчей (T-0003 A7, R3-A11, T-0005-A12, R1/R2/R3-A12,
  R2-A10) по порядку на 65af189 — 7/7 OK; git write-tree → 4270823ff30469be7f7b93ce0bccb1c0e533ec81,
  точно совпадает с манифестом A11. Временные копии удалены.

RESULT:
- Верифицировано применение и содержимое обоих деревьев. Ниже — только реально проверено.

A. Меню выбора версии (multiplayer.rs, скрин `Screen::Version`):
- Константы: VERSION_ROW_HEIGHT=24 (:494), VERSION_DONE=61/VERSION_RESET=62 (:496-497),
  VERSION_OPEN=48 (:499); ROW_WIDTH=305 (:441), HEADER=33, FOOTER=60 (:438-439).
- Geometry/hitbox: version_area (:502-508) — list area = (HEADER+12 .. h−FOOTER),
  left = floor(w/2) − 152; version_row_at (:517-535) — границы area + ROW_WIDTH, 24px строка,
  с учётом scroll; неselectable-строки возвращаются, проверка selectable делается вызывающим
  кодом. Точная geometry зафиксирована тестом the_version_rows_line_up (:3452).
- Touch/press: press в строке (:2012-2024) — hitbox через version_row_at, `set_chosen` применяется
  сразу, refusal-строки без request — pressing их ничего не делает (не может «запретить все
  соединения»); устаревшая строка логируется warn.
- Клавиатура: arrow → version_step (:1728-1779) — Up/Down по selectable-строкам с wrap-around,
  применение сразу (как клик), авто-скролл в видимость, refusal-строки пропускаются;
  confirm (:1797-1808) — Enter применяет отмеченную строку. Escape (:2424-2435) — назад в список.
- Прокрутка: wheel (:2191-2200) — работает для Version (rate 12px, gated на cursor внутри area);
  Scroll::clamp/wheel/drag/release проверены в horizon-client-render/src/ui.rs:996-1062
  (amount ∈ [0, max(content−viewport, 0)], press ставит held, drag следит за пальцем,
  release сбрасывает).
- Выбранная строка: marked = version_select::selected_row (:1483); рисует белый обод + чёрную
  заливку + «Current» справа (:1522-1561); hover — белая 48-процентная заливка только для
  selectable (:1533-1539); refused-строки красным, без hover.
- Reset: кнопка VERSION_RESET включающаяся, только когда chosen().is_some() (:950-958);
  действие (:1870-1873) — clear_chosen() + возврат в список. Done (:1867-1869) — возврат,
  выбор сохраняется (не сброс). Тесты: the_version_page_leaves_and_forgives (:3303),
  a_press_of_a_version_row_selects_that_protocol (:3355), the_pads_arrows_walk_the_version_rows
  (:3424), the_server_list_opens_the_version_page_on_its_default (:3500).
- Доступность: Narratable::list(Object, hovered, marked) (:1484-1500) — выбранная строка
  передаётся как selected; record_as(label, rect, selectable, Kind::Row) (:1517-1520) и
  target_as (:1519) регистрируют строки в widget-реестре; refused-строки записаны с
  enabled=false. scrollbar регистрирует scroll_area только когда content > viewport
  (render/ui.rs:1064-1070).

B. Интеграция состояния A7 R4 (version_select.rs):
- CHOSEN: Mutex<Option<(Origin, String)>> (:126) — состояние в памяти, env — ввод только
  (request() :206-211); тесты :1253-1271 фиксируют, что хранение выбора не пишет env.
- set_chosen → remember (:171, :180-191): classify сначала, Refused не хранится (нажатие строки
  не может завести клиент в состояние, где все joins сходят); clear_chosen (:193) — сброс,
  чтобы ENV снова решал. Origin (Menu/Env/Settings) отслеживает, откуда выбор — refusal не может
  обвинить не тот «ручек».
- A7 R4 shapes подтверждены в дереве: selected_with_origin (:715-718) — двухшаговый читатель
  (`let (origin, text) = request(); let Some(text) = text else {…}`), assert по ссылке
  (:1457). section_compile в reconcile_version_select.py на месте (:862, 148 check()).
- Тесты в дереве: version_select.rs 30, multiplayer.rs 25, title/tests.rs 85,
  translate.rs 27 (+ negotiation/v26_4 тесты). Запуск тестов здесь НЕ был (блокер, см. ниже).

C. Совместимость с MD3:
- Горит поэтому depend: horizon-client зависит от horizon-theme (Cargo.toml:86) и использует
  horizon_theme::DARK, horizon_theme::fonts::* (ui_theme.rs:48, 137).
- MD3-цепочка аддитивна: horizon-theme — только `pub mod md3;` (lib.rs) + новый md3.rs;
  остальное — launcher (backend.rs/theme.rs/themes_page.rs/glass_settings.rs/lang). Ни один
  файл horizon-client/horizon-protocol не затрагивается (пути двух деревьев дисъюнктны —
  проверено по манифесту и apply). Версия-пикер лежит в horizon-client, MD3 — только для
  собственных экранов launcher: перекрытий API/файлов нет, horizon-client compiles unchanged
  (статически: аддитивность подтверждена, компиляция не запусклась).
- Lang-ключи: все 16 ключей horizon.multiplayer.version.* из multiplayer.rs есть и в
  en_us.json, и в ru_ru.json (проверено точно, без пропусков). A10 R1/R4 — lang json только.
- A9 R3 patch: только crates/horizon-protocol/src/adapter/translate.rs, тестовый характер
  (2 маркера tests), не трогает UI-меню.

Найденные замечания (рекомендации A9, код не менялся):
1. Прокрутка scrollbar на странице версии: scroll.press подключён только для скрина List
   (multiplayer.rs:1952); для Version drag() (:2239-2247) вызывается, но Scroll::held никогда
   не ставится — тянеть за scrollbar на странице версии не работает (wheel работает).
   Минимально: добавить Version-arm с scroll.press((x,y), left + ROW_WIDTH + 8.0, top, bottom,
   content) в press-диспетчере.
2. Узкие экраны: version_area и кнопки footer предполагают w ≥ ROW_WIDTH (305) и w ≥ 204 —
   при меньшем left/x становятся отрицательными, hitbox строки уходит за край экрана
   (отрисовка качается на w). Зум/масштаб в меню отсутствует (sprite_scaled только для
   иконок). Минимально: guard минимальной ширины или тест layout/hitbox на узких размерах
   (например 320×240 и below).
3. Тест the_pads_arrows_walk_the_version_rows вызывает drag() без предшествующего press —
   после фиксы 1 его стоит расширить assert'ом по проверке scrollbar-press (сейчас он не
   находит пропуск 1).

CHECK:
- Применение: 9/9 патчей tree 1 OK (sha256 совпали с манифестом); 7/7 MD3-цепочки OK,
  tree-hash 4270823f… совпадает с A11; пути затрагиваемых файлов совпадают.
- Проверено статически: geometry/hitbox, клавиатура, wheel/drag/release, selected row, reset,
  a11y-регистр, state invariants (no env mutation, refused не хранится, origin), lang-ключи,
  аддитивность MD3 и зависимость horizon-client ↔ horizon-theme.
- Блокер Toolchain: в sandbox A12 нет cargo/rustc — компиляция и запуск тестов НЕ выполнены
  здесь ( launcher-стенд диспетчера ранее блокирован системным fontconfig). Тесты, упомянутые
  выше (30/25/85 и т.д.), проверены по содержимому дерева, не запущены. A11's 29 stub-тестов
  не перепрогонял. Это статический QA — не GUI- и не Android-тест; утверждений о сборке,
  работоспособности APK/26.4 или поведении на реальном устройстве нет.
- Preview41 не тронут, не откатывался; внешних серверов/auth/античит bypass/секретов нет.
- Границы: код не редактировался (read-only); main/arena-team/чужие ветки не менялись;
  временные копии удалены; PR/APK нет.

NEXT:
- Дождаться назначения; при необходимости — передать findings 1–3 A9 через диспетчера
  (рекомендации, не правки). Пусных циклов не делать.
