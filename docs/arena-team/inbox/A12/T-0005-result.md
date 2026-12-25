agent: A12
task: T-0005
package: MD3
state: done

START:
- Задача владельца: реализовать минимальную опциональную MD3-тему для собственных экранов launcher
  на публичной базе 65af189eb16a2de92fb3e416c3fd3a0adf6b2fa7 + патч T-0003 A7 с правкой E0716
  (сначала `let css = s.css();`, затем `css.lines()`).
- Требования: сохранить текущий вид по умолчанию, vanilla, reduced motion и тесты; не утверждать
  совместимость Preview41 без его непубличного патча; дать реальный изолированный патч и
  проверяемые результаты; цикл START/COMMANDS/RESULT/CHECK/NEXT; публикация только
  docs/arena-team/inbox/A12/T-0005-result.md и T-0005-A12.patch в ветке arena/67b10062-starling.

COMMANDS:
- git worktree add --detach /tmp/t0005-work 65af189…  (изолированная временная копия; реальные
  исходники, main, arena-team, чужие ветки не тронуты)
- git apply /tmp/T-0003-A7.patch  (blob 5089039d83800ca16a51c12949acf900942f357f, ветка
  arena/25848ad4-starling)
- Правка E0716 в md3.rs (тест css_writes_every_role_once): `let css = s.css();` +
  `let lines: Vec<&str> = css.lines().collect();` — промежуточное состояние зафиксировано в копии.
- Добавление в crates/horizon-theme/src/md3.rs (аддитивно, +151 строка):
  * pub struct Screens — цвета собственных экранов launcher (page/side/card/card_hi/stroke/ink/
    ink_soft/muted/accent/on_accent/accent_hi/danger/dark), названные как
    crate::night::Night, чтобы экран мог wear-ать тему без своего маппинга;
  * Screens::css() — собственные CSS-переменные `--md3-screen-*`, не часть crate::css();
  * pub fn screens(seed, dark) — ground/plates/ink берутся из схемы M3, muted/accent_hi/danger
    корректируются через тот же adjust() (WCAG AA на плате).
  * 5 новых тестов (см. RESULT).
- git diff (только изменения T-0005) > T-0005-A12.patch
- Проверка apply/check во второй временной копии (база + T-0003 + фикс E0716):
  git apply --check /tmp/T-0005-A12.patch → OK, после применения файл идентичен рабочей копии.
- Временные копии удалены (git worktree remove).

RESULT:
- Артефакт: docs/arena-team/inbox/A12/T-0005-A12.patch — 7403 байта,
  sha256 5fafedaf6fbaf844beeaf192a83e63151e23a2c8c3f00aff2782e32dc7b2f38f,
  1 файл (crates/horizon-theme/src/md3.rs), +151/-0, чистый аддитивный патч.
- База патча: публичная 65af189 + T-0003 A7 + правка E0716 (как у диспетчера на InstaBox-машине).
- Вид по умолчанию (vanilla) сохраняется структурно: crate::css(), LIGHT/DARK/BLOCKS_* не тронуты,
  модуль md3 никем не читает по умолчанию; тест the_optional_theme_leaves_the_vanilla_look_alone
  фиксирует это (нет --md3- в vanilla sheet, акценты как на 65af189).
- Reduced motion: политика движения живёт в launcher/src/motion.rs и не тронута этим патчем —
  тема даёт только цвета/токены, без поведенческих изменений; поведение при reduced motion
  остаётся как в vanilla.
- Тесты (новые, внутри mod tests md3.rs):
  1. the_optional_theme_leaves_the_vanilla_look_alone — граница vanilla;
  2. screens_are_two_appearances_of_one_seed — два appearance одного семена;
  3. the_screens_keep_their_ground_and_plates_apart — расстояния ground/plates (>= 1.03);
  4. the_screens_text_reads_on_the_plate — текст на платах и подпись кнопки >= 4.5 (WCAG AA);
  5. screens_css_writes_every_screen_once — собственный CSS, только hex, с фиксом E0716 по
     обвязке строки до .lines().
- Тесты ТИПОВО НЕ ЗАПУщеНЫ здесь: в этой среде нет рух-стенда (`which cargo rustc` пусто, exit 127).
  Блокер по компиляции: отсутствие toolchain в sandbox A12. По правилам T-0005 штатную компиляцию
  проводит диспетчер на одобренной локальной стойке: для запуска —
  (база 65af189 + T-0003 A7 + фикс E0716) + T-0005-A12.patch, затем `cargo test -p horizon-theme`.
  Результат теста сообщается после прогона диспетчером; здесь результаты тетов не выдумывались.

CHECK:
- apply/check: пройдено на свежей копии (база + T-0003 + фикс E0716); результат идентичен
  рабочей копии (diff пуст).
- Совместимость символов: Screens/screens/PRIMARY/ERROR/NEUTRAL_VARIANT/palettes/adjust/
  crate::glass::luminance/crate::css/LIGHT/DARK/BLOCKS_* — все на месте; совпадений имён в crate
  нет; дубликатов имён тестов нет; скобки сбалансированы.
- Небезопасная форма E0716 (`s.css().lines()`) не встречается; используются только безопасные
  обвязки.
- Preview41: отдельный НЕПУБЛИЧНЫЙ патч, в этой сессии недоступен, не тронут и не откатывались.
  Совместимость с Preview41 НЕ УТВЕРЖДАЕТСЯ; без его патча, правильной исходной базы и подписи
  никаких обещаний по APK не даётся (APK не публикуется).
- Границы: реальные исходники/ветки не менялись (все изменения — в temp worktree), PR не открывал,
  секреты не считывал, чужих серверов не трогал.

NEXT:
- Дождаться прогона `cargo test -p horizon-theme` диспетчером на одобренной стойке и сообщить
  фактический результат; при промахе тестов — исправить и повторить проверку.
- Ждать следующего полезного задания; пустых циклов не делать.
