agent: A11
task: T-0005-R3-A11
kind: read-only документ приёмки MD3-цепочки; минимальный отдельный patch только для E0716
state: review
blocker: R2-A12 (blob 9cf9af765c7dbe36c5f8f4ea3fb38c399bf8959e) не найден ни в одной полученной ветке, PR-ссылке или объекте репозитория. Проверка цепочки доведена до T-0005-R1-A12 и отдельно для T-0005-R2-A10. Шаг R2-A12 не проверен: этот blob получен мной не был, а его «apply на стенде» я не могу подтвердить.
patch: docs/arena-team/inbox/A11/T-0005-R3-A11.patch
patch_sha256: 2bb48046592ce25e2065838f5f5d7b0db068e70f2f09a5d54113cae1e8afb4db
patch_bytes: 648
patch_git_blob: b1a0f3ec3870c3f06531c1fb8794a06a3811ea5e (git hash-object; в ветке файл опубликован этим коммитом)
patch_base: 65af189eb16a2de92fb3e416c3fd3a0adf6b2fa7 + T-0003-A7 (blob 5089039d83800ca16a51c12949acf900942f357f). Патч меняет один файл: crates/horizon-theme/src/md3.rs, +2 −1 (тест css_writes_every_role_once).
patch_effect: строка `let lines: Vec<&str> = s.css().lines().collect();` заменяется на две строки — сначала `let css = s.css();`, затем `let lines: Vec<&str> = css.lines().collect();`. Поведение теста не меняется, временный String живёт в переменной.
summary: E0716-патч выделен в отдельный файл. Цепочка 65af189 → T-0003-A7 → T-0005-R3-A11 → T-0005-A12 → T-0005-R1-A12 проверена через git apply --check и apply на чистых копиях; итоговое дерево 3ba08750e7… (промежуточные SHA ниже). T-0005-R2-A10 применяется и независимо к 65af189, и в конце цепочки (итог 9e520cdab0…). Компиляция и cargo test не выполнялись: в песочнице нет Rust.

## START / COMMANDS / RESULT / CHECK / NEXT

[START A11 / T-0005-R3-A11] Цель: вынести E0716 в отдельный воспроизводимый патч, зафиксировать blob SHA и порядок применения, проверить цепочку до R2-A12 (если он доступен).
[COMMANDS] git fetch origin (все ветки arena/* и PR-ссылки, только чтение); поиск R2-A12 по ls-tree, git rev-list --all --objects и по ветвям; git archive 65af189 → /tmp/qa/r3 (чистый git); git apply --check и apply A7-T0003; правка md3.rs:700 и git diff → T-0005-R3-A11.patch; проверка patch на 65af+A7 (OK) и на чистой 65af189 (ожидаемо FAIL: нет md3.rs); пошаговая проверка цепочки во временной копии; git hash-object и git ls-tree для blob SHA; анализ manifest launcher (без установки).
[RESULT] R2-A12 не найден. Патч R3 создан и проверен. Цепочка до R1-A12 и A10-R2 проверена. Blob SHA сверены: все опубликованные патчи совпадают по git hash-object и по git ls-tree своих веток.
[CHECK] См. ниже.
[NEXT] Получить от владельца/стенда R2-A12 в виде опубликованного файла (ветка и путь) с blob SHA; тогда повторить шаг R2-A12 в этой же цепочке. До этого приёмка MD3 — до R1-A12 плюс A10-R2.

## 1. Порядок применения (дизайн-цепочка MD3, база 65af189)

| # | Шаг | Источник (ветка, путь) | Git blob SHA | sha256 | Статус проверки |
|---|---|---|---|---|---|
| 0 | база | публичная 65af189eb16a2de92fb3e416c3fd3a0adf6b2fa7 | — | — | чистая распаковка git archive |
| 1 | T-0003-A7 | arena/25848ad4-starling, docs/arena-team/inbox/A7/T-0003-A7.patch | 5089039d83800ca16a51c12949acf900942f357f | c6a5b5797bbc8a9c3ccbb6e19827020f73683af928574fd0cd416c9008f77922 | apply --check и apply OK |
| 2 | T-0005-R3-A11 (E0716) | arena/848a87c7-starling, docs/arena-team/inbox/A11/T-0005-R3-A11.patch | b1a0f3ec3870c3f06531c1fb8794a06a3811ea5e | 2bb48046592ce25e2065838f5f5d7b0db068e70f2f09a5d54113cae1e8afb4db | apply --check и apply OK (на состоянии после шага 1) |
| 3 | T-0005-A12 | arena/67b10062-starling, docs/arena-team/inbox/A12/T-0005-A12.patch | 9f4794af106705daeb12a13bfab60e2f5e93a196 | 5fafedaf6fbaf844beeaf192a83e63151e23a2c8c3f00aff2782e32dc7b2f38f | apply --check и apply OK |
| 4 | T-0005-R1-A12 | arena/67b10062-starling, docs/arena-team/inbox/A12/T-0005-R1-A12.patch | ac4f4f76ba4d629aeb83651f8113c508c6de58e1 | f9604b5254cd074e7ec1329b8c845fd006bf35728b7d9540c27f8c5825165714 | apply --check и apply OK |
| 5 | T-0005-R2-A12 | не найден ни в одной ветке | не получен (9cf9af76… отсутствует в репозитории) | — | НЕ ПРОВЕРЕН |
| — | T-0005-R2-A10 | arena/91557630-starling, docs/arena-team/inbox/A10/T-0005-R2-A10.patch | 9217c4a453bc70b2fdef2d04ae3a6e98ea3d0f6c | 5b814bade5ff740a580b2684e787a706419fe0c9a6bc0f24553a78caccbf002c | независимо: apply --check OK на чистой 65af189; в конце цепочки (после шага 4) apply OK |

Промежуточные деревья (git write-tree, временная копия): после шага 1 — 9d57635126…; после шага 2 — 32ab897b8a…; после шага 3 — 41c5d721db…; после шага 4 — 3ba08750e7…; после A10-R2 — 9e520cdab0… (совпадает с предыдущей проверкой R2).

Правило порядка: шаги 1 → 2 → 3 → 4 по порядку. Шаг 2 (E0716) должен стоять после шага 1, потому что строка 700 появляется только в T-0003-A7. Шаг 3 (T-0005-A12) по проверке не трогает строку 700, поэтому между 2 и 3 текстовой зависимости нет; но E0716 должен быть устранён до компиляции и до шага 4. A10-R2 — отдельно, независимо от шагов 1–4 (проверено в обе стороны). Шаг 5 (R2-A12) — неизвестен.

## 2. Проверки этого этапа (фактические)

- git fetch origin и PR-ссылок (только чтение).
- Поиск R2-A12: по путям docs/arena-team/inbox/*/R2 и *A12*.patch во всех origin-ветках — найдены только T-0005-A12 и T-0005-R1-A12 (arena/67b10062-starling); по объектам всех ветвей — blob 9cf9af76 не найден.
- Blob SHA опубликованных патчей совпадают: git ls-tree в ветке = git hash-object локальной копии (5 из 5).
- E0716 до фикса: паттерн `s.css().lines()` ровно в одном месте — crates/horizon-theme/src/md3.rs:700. После фикса — ни одного вхождения в crates/horizon-theme/src и launcher/src.
- T-0005-R3-A11.patch: применяется к 65af+A7 (OK); на чистой 65af189 не применяется (нет md3.rs) — ожидаемо.
- lib.rs:18 содержит `pub mod md3;`.
- launcher/lang/ru.json после A10-R2 — валидный JSON.

## 3. Системные зависимости для штатной сборки launcher (из manifest и lock, без установки)

Источник: launcher/Cargo.toml (отдельный workspace: `[workspace]` пустой, т.е. `cargo test -p horizon-theme` из корня его НЕ покрывает), launcher/build.rs, Cargo.lock. Это список по манифестам, не проверенный сборкой.
- Rust stable; C-компилятор и pkg-config (крейты cc и pkg-config есть в Cargo.lock).
- Linux: библиотеки для alsa-sys (ALSA dev, например libasound2-dev); libudev-sys (libudev-dev); Wayland/X11 через gpui_platform с features wayland и x11 (wayland-*, x11rb, x11-dl в lock); font-kit (fontconfig/freetype-зависимости, по крейтам lock, не проверено).
- Linux GPU: wgpu с vulkan и gles (нужны драйверы Vulkan или GLES в системе во время выполнения); oo7 с Secret Service (D-Bus и сервис секретов во время выполнения).
- Windows: build.rs использует winresource (build-dependency) и ресурсы из packaging/icons; MSVC-линковка.
- macOS: keyring с apple-native, security-framework, objc2-app-kit.
- Сетевые TLS: rustls (без системного OpenSSL по features), ureq и reqwest с rustls-tls.
- Прочее: CONTRIBUTING.md для полной среды упоминает Android SDK/NDK и JDK 25 — это для других целей (APK/игра), не для launcher. Для launcher как таковой по manifest JDK не требуется.

## 4. Фактические границы тестов

- Тесты horizon-theme (включая новые md3-тесты) — только при `cargo test -p horizon-theme` из корня; ни один из них здесь не запускался.
- Тесты launcher — отдельный workspace: нужен `cargo test` внутри launcher/. Не запускались. Launcher содержит тест полноты переводов (по dev-dependency syn), поэтому A10-R2 формально затрагивает его; не проверено.
- В цепочке R1-A12 и R2-A10 добавляют код и строки лаунчера; их поведение (включение темы, отсутствие изменений вида по умолчанию) не проверено.
- Preview41 не проверен и не заявляется. APK не собирался и не обещается. Полный UI не обещается: MD3 — опциональная тема для собственных экранов, всё остальное — как было.
- Сборка, clippy и тесты: НЕ выполнялись (нет cargo/rustc).

## 5. Что не сделано и почему

- R2-A12 не проверен: blob 9cf9af765c7dbe36c5f8f4ea3fb38c399bf8959e не найден ни в одной доступной ветке, PR или объекте репозитория. Я не строил его по описанию и не использую чужие непроверенные команды.
- Не публиковались: чужие патчи, PR, APK, секреты, изменения main/arena-team/production-веток.
