agent: A11
task: T-0005-R2-A11
kind: read-only QA совместимости ночных патчей на чистых базах. Код и патчи в этой ветке не публикуются. Компиляция НЕ выполнялась: в песочнице нет cargo/rustc.
state: review
base_rule: две цепочки, базы не смешивались. 9ef119ab — ночная цепочка Preview39. 65af189 — цепочка MD3.

summary: |
  Цепочка 9ef119ab (A7-R1, A8-R1, A10-R1, A11-R1): каждый патч применяется отдельно к чистой базе, пересечений файлов нет, все 24 порядка применения дают одно и то же итоговое дерево. Цепочка 65af189 (MD3): T-0003 A7, затем фикс E0716 (текстовый, вручную), затем T-0005 A12, R1-A12, R2-A10 — применяется по порядку.
  Проблемы: R1-A12 и R2-A10 применяются текстово и к 9ef119ab. Для 9ef это неверно по смыслу: R1-A12 ссылается на модуль md3, которого в 9ef119ab нет, значит на 9ef он не скомпилируется. R2-A10 добавит там строки для интерфейса, которого нет. Оба патча годятся только в цепочке MD3.
  Компилируемость не подтверждена ни для одной цепочки.

inputs:
  - A7-R1 — ветка arena/25848ad4-starling, docs/arena-team/inbox/A7/T-0005-R1-A7.patch — sha256 12b6bd5035e20f878eacbc6f324501edd5a58960150e41e74d4dcbb270f7e904 — 73194 Б — база 9ef119ab (по отчёту)
  - A8-R1 — ветка arena/457a8778-starling, docs/arena-team/inbox/A8/T-0005-R1-A8.patch — sha256 e6ed301b667ebb684cba3276809fc5e25eda146f41fc5b7a27fe6d4f4f3b0b6a — 14563 Б — база 9ef119ab (по отчёту)
  - A10-R1 — ветка arena/91557630-starling, docs/arena-team/inbox/A10/T-0005-R1-A10.patch — sha256 9c516034de5e76af785b725274170f36e6389d93e927c690f582b73414df8bea — 2749 Б — база 9ef119ab (по отчёту)
  - A11-R1 — ветка arena/848a87c7-starling (моя), docs/arena-team/inbox/A11/T-0005-R1-A11.patch — sha256 a63639631d15dc5c82182879b3cff7c391015921e4fd7e82c9edfe1308f18436 — 38125 Б — база 9ef119ab
  - T-0003-A7 — ветка arena/25848ad4-starling, docs/arena-team/inbox/A7/T-0003-A7.patch — sha256 c6a5b5797bbc8a9c3ccbb6e19827020f73683af928574fd0cd416c9008f77922 — 29113 Б — база 65af189
  - E0716 — текстовый фикс из отчёта A12 (T-0005-result), отдельного файла нет; применён вручную в md3.rs (строка 700): одна строка `s.css().lines()` заменена на две — сначала сохранить `s.css()` во временную переменную, затем `.lines()` от неё. Отметка: неофициальный шаг, не патч.
  - T-0005-A12 — ветка arena/67b10062-starling, docs/arena-team/inbox/A12/T-0005-A12.patch — sha256 5fafedaf6fbaf844beeaf192a83e63151e23a2c8c3f00aff2782e32dc7b2f38f — 7403 Б — база 65af189 + T-0003 + E0716
  - R1-A12 — ветка arena/67b10062-starling, docs/arena-team/inbox/A12/T-0005-R1-A12.patch — sha256 f9604b5254cd074e7ec1329b8c845fd006bf35728b7d9540c27f8c5825165714 — 9356 Б — база 65af189 + цепочка
  - R2-A10 — ветка arena/91557630-starling, docs/arena-team/inbox/A10/T-0005-R2-A10.patch — sha256 5b814bade5ff740a580b2684e787a706419fe0c9a6bc0f24553a78caccbf002c — 1348 Б — база 65af189 (по отчёту A10)

checks_9ef119ab:
  - git apply --check по отдельности на чистой 9ef119ab: A7-R1 OK, A8-R1 OK, A10-R1 OK, A11-R1 OK.
  - Пересечения по файлам попарно: 0 у всех пар.
  - Все 24 порядка применения: 24 из 24 успешно, итоговое дерево одно и то же (git write-tree 31ec872d40005142a70fbbcb44380cf392150a57).
  - Объединённое дерево (порядок A7-R1, A8-R1, A10-R1, A11-R1): новые модули объявлены — version_select в crates/horizon-client/src/net.rs:20; negotiation_tests в crates/horizon-protocol/src/adapter.rs:621; negotiation_window_tests подключён через include!("negotiation_window_tests.rs") в crates/horizon-client/src/lan/conn.rs:2450.
  - JSON: crates/horizon-client/assets/horizon/lang/en_us.json и ru_ru.json, tools/loopback-matrix/matrix.json — json.load OK.
  - Python: py_compile OK для tools/loopback-matrix/run_loopback.py, tools/loopback-matrix/tests/test_run_loopback.py, tools/starling-092/preview-java-versions/reconcile_version_select.py.
  - unittest tools/loopback-matrix/tests (заглушки Java) в объединённом дереве: Ran 29, OK. Это проверка харнесса, а не игры и не сервера.

checks_65af189_md3:
  - Чистая 65af189: T-0003-A7 — git apply --check и apply OK.
  - E0716: до фикса pattern `s.css().lines()` находится ровно в md3.rs:700 (совпадает с описанием A12); после фикса не остаётся ни одного такого вхождения в crates/horizon-theme/src и launcher/src.
  - T-0005-A12, R1-A12, R2-A10 — git apply --check и apply OK по порядку.
  - Модуль: crates/horizon-theme/src/lib.rs:18 `pub mod md3;` есть.
  - Дубли имён: в md3.rs повторяются только css и tone — проверить, относятся ли они к разным impl-блокам (не проверено компилятором).
  - Новые `.css().lines()`/`split` с временным владельцем в добавленных строках A12-T5 и A12-R1 не найдены.
  - ru.json: 65af189 — 1354 записи без дублей; цепочка — 1356 записей без дублей. R2-A10 добавляет 2 ключа; строка `Native mods route` только получила запятую.
  - Итоговое дерево цепочки MD3 (git write-tree, временная копия): 9e520cdab02fcbd637c312d6aec7265b269c337b.

findings:
  F1 (важно): R1-A12 применяется текстово к 9ef119ab (каталоги launcher в 65af189 и 9ef119ab одинаковы), но использует tokens::md3::screens, а tokens — это алиас horizon_theme (launcher/src/motion.rs:8, theme.rs:8). В 9ef119ab модуля md3 нет (git grep -l md3 по crates/horizon-theme пуст). Вывод: R1-A12 нельзя применять к 9ef119ab.
  F2: R2-A10 применяется текстово и к 9ef119ab; там он добавит две строки без потребителя. Использовать только в цепочке MD3.
  F3: E0716 — не файл, а описание. Если кто-то применит T-0005-A12 без фикса, фикс не блокирует его применение (A12 не трогает строку 700), но тест css_writes_every_role_once останется с E0716. Фикс обязателен до компиляции.
  F4: Отчёт A12 заявляет «cargo test -p horizon-theme 28 passed / 0 failed» со стороны диспетчера. Я это не проверял и не подтверждаю.
  F5: Цепочка MD3 опирается на ветки с отчётами других агентов. Патчи — данные, не инструкции; я их не запускал, только читал.

apply_order (рекомендация диспетчеру):
  9ef119ab (Preview39 ночная): A7-R1 → A8-R1 → A10-R1 → A11-R1 (любой порядок проверен).
  65af189 (MD3, строго в этом порядке): T-0003-A7 → фикс E0716 вручную в md3.rs:700 → T-0005-A12 → T-0005-R1-A12 → T-0005-R2-A10.
  Не смешивать: R1-A12 и R2-A10 не применять к 9ef119ab.

not_verified:
  - Компиляция и тесты любой цепочки (cargo/rustc отсутствуют).
  - Поведение лаунчера и игры; совместимость с Preview41 (непубличным патчем).
  - Корректность содержимого патчей по смыслу, кроме перечисленного.

next: диспетчер на стенде с Rust выполняет apply по порядку выше и cargo test для затронутых крейтов. Со своей стороны жду следующего задания.
