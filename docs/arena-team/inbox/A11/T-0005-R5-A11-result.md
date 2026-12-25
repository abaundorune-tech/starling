# T-0005-R5 — A11 — релизный манифест двух деревьев (только чтение)

Две отдельные цепочки, деревья не смешивались. Каждая проверялась в своей временной копии из `git archive` чистого базового коммита. Исходный репозиторий и чужие ветки не менялись.

Важно:
- Мои результаты: применение патчей (`git apply --check` + `git apply`), итоговые деревья, воспроизводимость (два независимых прогона дали одинаковые деревья), и 29 stub-тестов A11 в дереве «девять патчей» (`Ran 29 tests … OK`, локальные stub-серверы, не реальная сеть).
- Результаты диспетчера, НЕ перепроверенные мной: A7 30 модульных тестов, A8 10 протокольных тестов, A9 2 протокольных теста.
- Компиляция не выполнялась. Полный client/launcher не собирался и не запускался. Реальной сети не было. Никаких утверждений о сборке нет.

## Дерево 1: 9ef119ab186bf094f4e661768e569f784aabb565 (Preview39, девять патчей по порядку)

Исключены по решению владельца: A9 R1 и A10 R2.

| # | Патч | Ветка | Путь в ветке | blob | sha256 | байт |
|---|---|---|---|---|---|---|
| 1 | A7 R1 | arena/25848ad4 | docs/arena-team/inbox/A7/T-0005-R1-A7.patch | 60395a37 | 12b6bd5035e20f878eacbc6f324501edd5a58960150e41e74d4dcbb270f7e904 | 73194 |
| 2 | A7 R2 | arena/25848ad4 | docs/arena-team/inbox/A7/T-0005-R2-A7.patch | 2c9fe8ca | 930755f2abcbd28a21b441af905f09e1858ec9b00157c9e07d9da277956381f7 | 100855 |
| 3 | A7 R3 | arena/25848ad4 | docs/arena-team/inbox/A7/T-0005-R3-A7.patch | e9d5ad14 | 6b2d27527f2c07d46fbc3c85762d4598f3a2fdf3b2142ac5d2708eb329fc62a2 | 42435 |
| 4 | A7 R4 | arena/25848ad4 | docs/arena-team/inbox/A7/T-0005-R4-A7.patch | a2539e45 | 10118dd9bc5b9f307d4700f6adda8684811849b1ec690c0c9a970f02a0697a37 | 6215 |
| 5 | A8 R2 | arena/457a8778 | docs/arena-team/inbox/A8/T-0005-R2-A8.patch | c33af057 | 57e120a9f8d849d34dacf287b63a134f946f0db62dcc4e9045726cb51227ef19 | 27008 |
| 6 | A9 R3 (только тесты) | arena/2e8b9a17 | docs/arena-team/inbox/A9/T-0005-R3-A9.patch | ff81904f | 58538f22019b42ef6ddfc5f7f82a96bbff344dd067cfa592181cbc9c554d4fb5 | 5476 |
| 7 | A10 R1 | arena/91557630 | docs/arena-team/inbox/A10/T-0005-R1-A10.patch | 911e9acb | 9c516034de5e76af785b725274170f36e6389d93e927c690f582b73414df8bea | 2749 |
| 8 | A10 R4 | arena/91557630 | docs/arena-team/inbox/A10/T-0005-R4-A10.patch | 4eaaa57d | 8bfb00c63a5521fd3c68e12fae7cbeaacb83669a90e7a9480c9c8d22767e561d | 4412 |
| 9 | A11 R1 | arena/848a87c7 | docs/arena-team/inbox/A11/T-0005-R1-A11.patch | 4e157a0c | a63639631d15dc5c82182879b3cff7c391015921e4fd7e82c9edfe1308f18436 | 38125 |

Результат применения (мой):
- Чистая база: 12123 файла.
- Шаги 1–9: все OK, по порядку.
- Итоговое дерево: `ee442952ba746a7bd39f728e2ab2bd32f1b4d8cb`. Повторный прогон дал то же дерево.
- Затронутые пути (20, статус из `git diff --name-status`):
  - M crates/horizon-client/assets/horizon/lang/en_us.json
  - M crates/horizon-client/assets/horizon/lang/ru_ru.json
  - M crates/horizon-client/src/game/interface/player_hooks.rs
  - M crates/horizon-client/src/lan/conn.rs
  - A crates/horizon-client/src/lan/negotiation_window_tests.rs
  - M crates/horizon-client/src/multiplayer.rs
  - M crates/horizon-client/src/net.rs
  - A crates/horizon-client/src/net/version_select.rs
  - M crates/horizon-client/src/title/tests.rs
  - M crates/horizon-protocol/src/adapter.rs
  - A crates/horizon-protocol/src/adapter/negotiation_tests.rs
  - M crates/horizon-protocol/src/adapter/translate.rs
  - A crates/horizon-protocol/src/adapter/v26_4_data.rs
  - A crates/horizon-protocol/src/adapter/v26_4_data_tests.rs
  - M docs/native-client.md
  - A tools/loopback-matrix/README.md
  - A tools/loopback-matrix/matrix.json
  - A tools/loopback-matrix/run_loopback.py
  - A tools/loopback-matrix/tests/test_run_loopback.py
  - A tools/starling-092/preview-java-versions/reconcile_version_select.py
- Мой прогон тестов A11 (29 stub-тестов, `python3 -m unittest discover -s tests`, в дереве девяти патчей): `Ran 29 tests`, `OK`. Это локальные stub-тесты, не реальный сервер.
- A9 R3 по патчу касается только `translate.rs`, добавляет тестовые функции (`fn test_`/`#[test]`) и вспомогательные функции для тестов. Тестовый характер проверен по содержимому патча.
- Тесты A7 (30), A8 (10), A9 (2) — только по сообщению диспетчера, не перепроверены.

## Дерево 2: 65af189eb16a2de92fb3e416c3fd3a0adf6b2fa7 (цепочка MD3, семь патчей по порядку)

| # | Патч | Ветка | Путь в ветке | blob | sha256 | байт |
|---|---|---|---|---|---|---|
| 1 | T-0003 A7 | arena/25848ad4 | docs/arena-team/inbox/A7/T-0003-A7.patch | 5089039d | c6a5b5797bbc8a9c3ccbb6e19827020f73683af928574fd0cd416c9008f77922 | 29113 |
| 2 | T-0005-R3-A11 | arena/848a87c7 | docs/arena-team/inbox/A11/T-0005-R3-A11.patch | b1a0f3ec | 2bb48046592ce25e2065838f5f5d7b0db068e70f2f09a5d54113cae1e8afb4db | 648 |
| 3 | T-0005-A12 | arena/67b10062 | docs/arena-team/inbox/A12/T-0005-A12.patch | 9f4794af | 5fafedaf6fbaf844beeaf192a83e63151e23a2c8c3f00aff2782e32dc7b2f38f | 7403 |
| 4 | R1-A12 | arena/67b10062 | docs/arena-team/inbox/A12/T-0005-R1-A12.patch | ac4f4f76 | f9604b5254cd074e7ec1329b8c845fd006bf35728b7d9540c27f8c5825165714 | 9356 |
| 5 | R2-A12 | arena/67b10062 | docs/arena-team/inbox/A12/T-0005-R2-A12.patch | 9cf9af76 | dc98613414fe8ef891a75e0adfe88ee42bcd262fc1bc4e77b959f7204e927a30 | 4187 |
| 6 | R2-A10 | arena/91557630 | docs/arena-team/inbox/A10/T-0005-R2-A10.patch | 9217c4a4 | 5b814bade5ff740a580b2684e787a706419fe0c9a6bc0f24553a78caccbf002c | 1348 |
| 7 | R3-A12 (новый тест) | arena/67b10062 | docs/arena-team/inbox/A12/T-0005-R3-A12.patch | b9de4d31 | bbffe2a2004122543ea020840dfa656631ec3b3926bfb520b78933c42759e964 | 1990 |

Результат применения (мой): 7/7 применились по порядку, без ручных правок. Чистая база: 11729 файлов. Итоговое дерево: `4270823ff30469be7f7b93ce0bccb1c0e533ec81` (воспроизводимо, второй прогон совпал).

Затронутые пути (7):
- M crates/horizon-theme/src/lib.rs
- A crates/horizon-theme/src/md3.rs
- M launcher/lang/ru.json
- M launcher/src/backend.rs
- M launcher/src/glass_settings.rs
- M launcher/src/theme.rs
- M launcher/src/themes_page.rs

Тесты для цепочки MD3 не запускались. Только применение патчей.

## Ограничения

- Компиляции не было ни в одной цепочке. Утверждений «собирается» или «компилируется» нет.
- Тестов клиента и launcher не запускал. Реальной сети и реальных серверов не было.
- Патчи не применялись к реальному дереву. Чужие ветки и main не менялись. Ни PR, ни APK, ни секретов.
- Сборка двух деревьев раздельна: дерево 1 не содержит A12 и R2-A10; дерево 2 не содержит A7 R2–R4, A8, A9, A10 R1/R4.
