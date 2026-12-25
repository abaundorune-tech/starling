# T-0005-R5-A7 — обзор реальной интеграции выбора версии; персистентность после перезапуска (отчёт A7)

```text
agent: A7
task: T-0005-R5-A7
message_id: T-0005-R5-A7-result
base: 9ef119ab186bf094f4e661768e569f784aabb565
stack: 9ef119a + A7 T-0005-R1 + R2 + R3 + R4 (опубликованные патчи) + A7 R5 (этот патч)
```

## START

- Вход: R4 опубликован (`bbfe805`), 30/30 модульных тестов на стенде с настоящими
  `horizon-protocol`/`horizon-hooks`; полный `horizon-client`/GUI стенд не собирает (ALSA).
  Этап: независимый узкий обзор фактической цепочки «меню → колбэк → обычный `Store`
  save/load на старте → резолвер → connect» по исходникам этого дерева — типы, подписи,
  владение/времени жизни, сброс; и доказательство персистентности после полного перезапуска,
  отдельное от 30 модульных тестов. Не серверная и не сетевая проверка.
- Границы соблюдены: 26.4 не добавлял, новых фич не вводил, auth/сервер не трогал, PR/APK/main
  не трогал, секретов нет. Патч выпущен только из-за конкретной находки с точным местом
  (см. «Находка») — одна строка кода плюс тест и гейтсы.
- Инцидент среды (важно для учёта): песочница была пересобрана — `/tmp` стёрся, локальная
  ветка откатилась к `65af189`. Восстановлено из `origin` (`git fetch` + `git reset --hard
  bbfe805`, все 15 опубликованных файлов сверены `cmp` с блобами `bbfe805` — идентичны).
  Дерево обзора собрано заново из опубликованных патчей (worktree на `9ef119a`), а не из
  прежнего `/tmp`-стейджинга.

## COMMANDS

```text
git fetch origin arena/25848ad4-starling preview-quarry-java-versions
git reset --hard bbfe805                     # восстановление ветки после пересборки песочницы
git worktree add --detach /tmp/a7-r5/base 9ef119a
git apply T-0005-R1-A7.patch ... T-0005-R4-A7.patch      # все четыре: чисто, head 797cbc3
python3 tools/starling-092/preview-java-versions/reconcile_version_select.py
python3 /tmp/a7-r5/r5.py && python3 /tmp/a7-r5/r5b.py    # правка + тест + секция restart:
./.venv/bin/python /tmp/a7-r5/restart.py                  # 6 сессий = 6 процессов, реальный файл
./.venv/bin/python /tmp/a7-r5/restart.py --root /tmp/a7-r5/probe   # тот же код без правки
./.venv/bin/python /tmp/a7-r5/mutate_r5.py                # 13 мутантов
tree-sitter-rust: parse version_select.rs / multiplayer.rs / net.rs
git worktree add --detach /tmp/a7-r5/chain 9ef119a && git apply R1..R5 && cmp с tested-деревом
git worktree add --detach /tmp/a7-r5/w2 9ef119a && git apply R1..R5 + T-0005-R2-A8.patch
```

## RESULT

### 1. Цепочка прочитана целиком (file:line в дереве `9ef119a + R1..R4`)

```text
мультиплеер-меню   multiplayer.rs:496-499  (ids: 61 Done, 62 Reset, 48 открыть, 54/55 не тронуты)
                   multiplayer.rs:784 buttons() — те же ids уходят в хит-тест тайтла
                   multiplayer.rs:1864 (List, Some(VERSION_OPEN)) → Open(version())
                   multiplayer.rs:1867/1870 Done → список, Reset → clear_chosen() + список
выбор строки       клик        multiplayer.rs:2013-2021 → set_chosen(text)
                   стрелка     multiplayer.rs:1728-1772 version_step → set_chosen(text).is_ok()
                   Enter       multiplayer.rs:1797-1804 → set_chosen(text)   (все три — один вход)
                   arrow()/confirm() делегируют странице: multiplayer.rs:2127, 1797
экран тайтла       title.rs:2460 (Mode::Multiplayer(_), hit) → multiplayer_click
                   title.rs:3545/3560 Outcome::Open(next) → set_mode(Mode::Multiplayer(*next))
хранение выбора    version_select.rs:124 CHOSEN: Mutex<Option<(Origin, String)>>
                   :171 set_chosen → :179 remember — единственный писатель; classify() не
                   даёт записать refusal-текст; :193 clear_chosen
                   :715 selected_with_origin() — пара «текст + откуда», никогда вразноброд
Store              version_select.rs:292 pub static SETTING; :297 impl horizon_hooks::settings::Store
                   :298 file() → "horizon-extras.txt"; :304 owns() → key == "serverVersion"
                   :311 load() → guard owns+first_player, дальше remember(Origin::Settings, value)
                   :323 save() → guard first_player; ровно одна line(SETTING_KEY, &text)
                   :337 is_default(); :344 first_player() = horizon_hooks::seat() == 0
регистрация        player_hooks.rs:29 settings::register(&net::version_select::SETTING)
                   entry.rs:142 game::player_hooks::register(); entry.rs:143 engine::seal()
                   → порядок фиксирован в одной функции: реестр ещё слушает, TooLate невозможен
движок             horizon-hooks/src/settings.rs:16 trait Store: Sync, :35 register,
                   :85 load_into (по file()+owns()), :98 append_lines (default &= is_default()),
                   :112 save_files (файлы движка пропускает); SEAT — thread_local
                   (horizon-hooks/src/lib.rs:227-229) и «Other threads always see 0.» (:234)
чтение на старте   horizon-client-render/src/settings.rs:404 Settings::load(path) → :432 engine::load(...),
                   причём для extras движок отдаёт тот же текст, что прочитал себе (:430
                   Some(extras_text.clone())) — второй копии настроек нет; :400 load_stores(path)
запись             settings.rs:768 Settings::save(path) → :779 extras.save(dir) →
                   extras.rs:401-406: serialize → engine::append(FILE, &mut text) (:404) →
                   ранний выход «файл только если есть чем отличаться» (:405) → fs::write;
                   :780 engine::save_own(dir, &[extras::FILE])
                   dir = родитель options.txt: game/interface/options.rs:189 (split/mod.rs:88
                   для гостя) → читаем и пишем один и тот же файл одного и того же игрока
сплитскрин         players.rs:312-314 копию профиля P2 пишут на set_seat(0) («values of P1»);
                   players.rs:318-323 настройки гостя грузятся на seat-1; :328 возврат seats.
                   Значит guard first_player() — не косметика: без него файл P2 перезаписал бы
                   выбор P1 прямо посреди сессии
резолвер           net.rs:1049 fn negotiated_server(address) -> Result<Option<ServerVersion>,
                   (Denial, Origin)>; :1056 let (decision, origin) = selected_with_origin()
connect            net.rs:1149 match negotiated_server(address) → Ok(Some(version)) →
                   :1152 c.adapt(version)   (выбранное — то, чем реально говорит соединение)
                   отказ → :1159 denial.reason_for(address, origin) — виновник тот же, что читали
own-ограничение    ни один другой писатель horizon-extras.txt в дереве нет (extras.rs:402-406;
                   Extras::load :196 только читает свои ключи); android.rs:632 файл числится
                   player-файлом, то есть переезжает вместе с профилем целиком
```

Подписи/типы/владение: 5 методов треита совпадают с имплементацией (сверка построчно, как в R4);
`register(&'static dyn Store)` принимает `&SETTING` (`pub static`, `'static`) ✓; `chosen()`
возвращает `Option<String>` (клоп под замком), `save` отдаёт `&str` во `FnMut` ✓;borrow'ов
через границы модуля нет — у модуля нет `RefCell`/нестатических ссылок; мьютекс берётся один раз
за функцию, вложенных захватов нет (`remember` → один lock; `Store::load` → `remember`) →
дедлока на старте нет.

### 2. Находка (одна, конкретная) — `is_default` не учитывал ход игрока

- Место: `crates/horizon-client/src/net/version_select.rs`, `impl horizon_hooks::settings::Store
  for Setting`, `fn is_default` — в опубликованном R4-дереве строки 332–334.
- Что было: `chosen().is_none()`. `save()` на ходу P2 (seat ≥ 1) не пишет ничего, но
  `is_default()` отвечал «есть чем отличаться» → `append_lines` (horizon-hooks/src/settings.rs:98,
  `default &= store.is_default()`) возвращает false → ранний выход `extras.rs:405` не срабатывает →
  в профиль второго игрока пишется `horizon-extras.txt` (полный набор строк движка по умолчанию,
  без нашей строки) там, где правило файла обещает «a vanilla setup gains no file».
- Предпосылка в том же дереве: `crates/horizon-discord/src/lib.rs:148` —
  `enabled() || !first_player()`, тот же файл, тот же guard, учтённый и в `is_default`.
- Доказательство (restart.py, сессия 5 = ход P2 при стоящем выборе P1 `26.2`):

```text
дерево без правки (probe):  guest profile file: YES
                            packBrowser:false / fps:30 / musicPage:false     (и ни одной нашей)
дерево с правкой (base):    guest profile file: none
                            P1 file: packBrowser:false|fps:30|musicPage:false|discordPresence:true|serverVersion:26.2
```

- Правка минимальна: `chosen().is_none() || !first_player()` + комментарий (5 строк doc).
  Поведение P1 не меняется ни в одном сценарии; ни одного ключа, версии, подписи или API не тронуто.

### 3. Персистентность после полного перезапуска — отдельное от модульных тестов доказательство

`/tmp/a7-r5/restart.py` не юнит-тест и не симуляция теста: каждая сессия запускается отдельным
процессом (родитель поднимает сам себя), так что статика `CHOSEN` реально умирает и рождается, а
между сессиями ходят только байты настоящего `horizon-extras.txt`. Модель брать из головы нельзя:
13 «якорей» читают формы из исходников (`file`/`key`, оба guard'а, `remember(Origin::Settings,
value)`, `remember(Origin::Menu, text)`, `line(SETTING_KEY, &text)`, `engine::append(FILE, ...)`,
ранний выход `extras.rs:405`, `s.file() == file && s.owns(key)`, `default &= store.is_default()`,
`set_seat(self.guests[i].seat - 1)`, `horizon_hooks::seat() == 0`) — при расхождении скрипт
отвечает BLOCKED, а не неправильным ответом. Логику выбора/строки решает тот же mirror, что и
reconciler (`section_table`/`section_module`/`state_layer`), а не своя копия.

```text
session 1 (seat 0): press ok=True held=26.2 file=made pid=3315
session 2 (seat 0): cold held=26.2 origin=Settings decision=('Pin', 776) marked=2 pid=3316
session 3 (seat 0): reset held=None file=made pid=3317
session 4 (seat 0): cold held=None origin=Env decision=('Auto',) marked=0 pid=3318
session 5 (seat 1): guest seat=1 file=none pid=3319
session 6 (seat 1): guest seat=1 held=26.2 kept=yes
14 проверок, 0 failures, RESULT: ok; processes: 5 для 5 сессий, хранящих состояние
то же самое на chain-дереве (R1..R5) и на смешанном w2 (R1..R5 + A8 R2)
```

Что этим закрыто: выбор, сделанный на странице, доживает до следующего процесса и возвращается
именно как настройка (`origin=Settings`, строка `serverVersion:26.2` в файле одна); Reset доживает
до следующего процесса (строки нет, чужие строки на месте); процесс P2 не может ни забрать выбор
P1, ни оставить файл в своём профиле; при пустом файле ответ — прежний автоматический (`Auto`).

### 4. Новый изолированный Rust-тест (то, что реально было возможно)

`version_select.rs:1668-1730` — `#[test] fn the_line_in_the_file_outlives_the_process()`:
настоящий temp-файл (`std::env::temp_dir()` + pid), ход «press → запись файла движком →
обнуление статики → чтение файла через трейт → выбор и его источник → Reset → файл снова без
строки». Никаких побочных эффектов: `settings::register()` не вызывается (реестр не пломбируется),
`set_var` нет, GUI/сети/потоков нет, `Choice::take()` — тот же замок, что у соседних тестов.
Модульных тестов стало 31; секция `compile:` R4 проверяет новый тест на те же два класса ошибок
(E0425/E0382) — чисто.

Почему не «настоящий» тест через `engine::load`/`save_own`: эти функции приватны
(`horizon-hooks/src/settings.rs:85-112` — `fn`, не `pub fn`), а публичный вход — глобальный
`STORES`, который пломбируется при первом использовании и не сбрасывается; тест на нём был бы
побочным эффектом на весь бинарь тестов. Поэтому интеграция закрыта парой: трейт-тест в Rust
(реальный файл, реальный трейт) + якоря в reconciler (реальные вызовы движка) +
многопроцессная проверка персистентности.

### 5. Гейтсы

```text
reconcile_version_select.py: 261 ok / 0 failures / RESULT: ok   (было 230 на R4; +31)
                             BLOCKED: java, version_manifest.json, server.jar, cargo — как прежде
новая секция restart:        27 проверок цепочки (движок, регистрация, ходы, join, байты файла)
+3 в settings:               is_default тоже считает seat; зеркало is_default(held, seat)
                             и writes_file (ранний выход extras.save); +1 проверка temp-файла теста
                             (27 + 3 + 1 = +31 к 230 строке R4)
popравка гейтса R3:          «модуль не пишет env и не открывает файлов» теперь читается по коду
                             до `mod tests` (правило про код, который исполняет игра); тест
                             настройки обязан писать файл, и проверяется, что только в temp
mutate_r5.py:                13 мутантов / 0 выжило (11 гейтсов + 2 якоря restart.py)
probe-дерево (без правки):   reconciler 3 FAIL (roster теста ×2, is_default без seat);
                             restart.py FAIL ровно на сессии 5 — чужой файл в профиле P2
tree-sitter:                 version_select.rs 1731 строк (было 1656), 0 ERROR, 0 строк > 100,
                             31 `#[test]`; multiplayer.rs 3523 / 0 / 25; в net.rs 11 строк > 100 —
                             все в базовом коде (62-64, 650, 849, 917, 1028, ...), ни одной моей
stack-доказательство:        worktree `9ef119a` + R1→R2→R3→R4→R5 (опубликованные файлы патчей):
                             применяется целиком, 7 файлов `cmp`-идентичны тестированному дереву,
                             head 5a31886, reconciler те же 261 ok
A8 R2:                       артефакты A8 лежат в origin/arena/457a8778-starling (inbox/A8);
                             R2 = архив 26.4 + таблицы адаптеров (lan/*, horizon-protocol/*) —
                             0 общих файлов со стеком A7; base + R1..R5 + R2(A8) применяется
                             целиком (13 файлов), reconciler 261 ok, restart.py ok.
                             Строка 26.4/`TESTED: [i32; 0]` в моих файлах не изменилась.
патч:                        T-0005-R5-A7.patch, 2 файла, 9 хунков, +231/−7, 17748 B,
                             sha256 586050cae2b52bb2b148a2d3ce16ce35ba4db603ebc453663eaf5c667d243963
```

## CHECK

- Я НЕ утверждал: что код компилируется (cargo в песочнице нет, crates.io закрыт); что новый
  тест проходит (его нечем запустить); что `cargo fmt`/`clippy` чисты — форматирование выверено
  вручную по соседним тестам (≤100 col, цепочки разбиты как в `horizon-hooks/src/settings.rs`),
  но не проверялось; что join когда-либо выполнялся против сервера (`TESTED: [i32; 0]`, 13
  непроверенных строк, 26.4 отказана как прежде).
- Что стоит проверить на стенде: `cargo test -p horizon-client version_select` — ждём 31/31
  (было 30/30); `cargo test -p horizon-hooks` — его тесты (3) не тронуты; `cargo clippy` и
  `cargo fmt --check` по двум файлам патча; `python3
  tools/starling-092/preview-java-versions/reconcile_version_select.py` — ждём `261 ok / 0
  failures / RESULT: ok` и блок `restart:` без FAIL.
- Если GUI всё же соберётся: выбрать 26.2 → выйти из игры → открыть профиль и увидеть
  `serverVersion:26.2` в `horizon-extras.txt` рядом с `discordPresence:`; стартовать заново →
  страница отмечает строку 26.2, а отказ по этому серверу говорит `The saved setting ... Press
  Reset`; Reset → выйти → строка исчезает, чужие остаются; сплитскрин: в профиле P2 файла
  `horizon-extras.txt` не появляется.
- Скрипты `restart.py` / `mutate_r5.py` / `r5.py` жили только в `/tmp` этой песочницы и в репо
  не опубликованы (правило: в inbox только result.md и патч). Содержимое секции `restart:` и
  зеркала `is_default`/`writes_file` воспроизводят их проверки средствами опубликованного
  reconciler; сам скрипт могу переслать по запросу.

## NEXT

- Жду вердикт по R5 (31/31 на стенде + 261 ok гейтсов). Если стенд подтверждает — этап закрыт.
- Открытым остаётся только то, что и заявлялось закрытым: ни одно соединение не проверялось
  против реального сервера (`TESTED` пуст), и полный `horizon-client` не собирается из-за ALSA.
- Чего не делаю без команды: не добавляю строки в `RELEASES`/`TESTED`, не трогаю 26.4, не
  меняю auth/сервер, не открываю PR, не публикую ничего кроме `docs/arena-team/inbox/A7/`.
- Если понадобится следующий узкий этап, логичный кандидат — прогон `reconcile_version_select.py`
  в CI этой ветки (сейчас это локальный скрипт без гейта в `.github/workflows`), но это новая
  инфраструктура, а не обзор: жду решения диспетчера.
