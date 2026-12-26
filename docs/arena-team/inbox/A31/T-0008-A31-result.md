# T-0008-A31 — карта обычных Play-пакетов 1.16.5 → 1.17

**Статус: частичный результат (документированная карта). Таблица 1.17 проверена по данным протокола 755. Таблица 1.16.5 НЕ проверена для протокола 754 и помечена как предварительная.**

## START
- Агент: A31 (Arena). Задача: T-0008-A31 по публичному плану `docs/arena-team/tasks/T-0008.md` (ветка `arena-team`).
- Область: 1.16.5 → 1.17, только обычные Play-пакеты (clientbound и serverbound). Login/Configuration/Status не рассматривались.
- Ограничения соблюдены: UI не менялся, ServerVersion и активные версии не менялись, исходный код не менялся, частный Preview41 не откатывался, PR/APK не создавались, `main`/`arena-team` и чужие ветки не трогались.

## COMMANDS (что выполнено)
1. Чтение публичного плана T-0008 (fetch) — успешно.
2. `git status` / `git log` в ветке `arena/fe41355b-starling` (база `65af189`) — чисто.
3. Поиск в клоне: манифест T5-R5-A11 и коммит `9ef119ab186bf094f4e661768e569f784aabb565` — **не найдены** (`git cat-file` вернул «could not get object info»; в `docs/` нет `arena-team/`). Опорные данные базы чтения недоступны.
4. Поиск данных по версиям 1.16/1.17 в репозитории (`crates/horizon-protocol/src/adapter/` содержит адаптеры только 1.20.2+) — **готовой карты 1.16.5/1.17 в репозитории нет**.
5. Скачивание `minecraft-data@3.120.0` из `registry.npmjs.org` во временную папку `/tmp/a31` (вне репозитория). SHA-1 архива совпал с `dist.shasum` реестра (`419b01e687d9ed011c198b8286d2dd7c95b615f9`). Пакет не запускался, только читались JSON-файлы.
6. Извлечение таблиц `play.toClient` / `play.toServer` из `protocol.json` (скрипт ниже) и сравнение.
7. Проверка номеров протоколов через поиск (wiki.vg и minecraft.wiki напрямую не открылись: HTTP 500 / ошибка).

## Происхождение данных (provenance)
| Что | Откуда | Проверка |
|---|---|---|
| Данные пакетов | npm `minecraft-data` **3.120.0**, `https://registry.npmjs.org/minecraft-data/-/minecraft-data-3.120.0.tgz` | SHA-1 архива = `dist.shasum` реестра; лицензия MIT (поле `license` в метаданных реестра и README) |
| Происхождение данных внутри пакета | README пакета: «Some of the data was extracted manually or automatically from wiki.vg and minecraft.gamepedia.com. If required by one of the sources the license might change» | Прямо указано в README; лицензионная оговорка по источникам учтена как риск |
| 1.17 (протокол 755) | `data/pc/1.17/protocol.json`; `data/pc/1.17/version.json` = `"minecraftVersion":"1.17","version":755` | Номер 755 совпадает с поиском (Minecraft Wiki «Protocol version»: Java 1.17 = 755) |
| 1.16.5 (протокол 754) | `dataPaths.json` для 1.16.5 указывает `protocol: pc/1.16.2`; **но** `pc/1.16.2/version.json` = **751**; `pc/1.16.5/` содержит только `version.json` (754) | Поиск: Java 1.16.2 = 751, 1.16.3 = 753, 1.16.4 = 754, 1.16.5 = 754 (источник: Minecraft Wiki «Protocol version»). **Вывод: таблица 1.16.5 — это данные протокола 751, а не 754. Для 754 отдельно не проверено.** |
| Номер 1.17.1 | `pc/1.17.1/version.json` = 756 | Поиск: 1.17.1 = 756 (Minecraft Wiki) |

Ссылки, которые использовались как проверка номеров (поисковая выдача, не полная проверка ID):
- Minecraft Wiki, «Protocol version» (minecraft.fandom.com/wiki/Protocol_version) — таблица «Java Edition 1.16.5 | 754», «1.17 | 755», «1.17.1 | 756».
- Minecraft Wiki, «Java Edition 1.17.1» (minecraft.wiki/w/Java_Edition_1.17.1) — «Protocol version: 756».
- wiki.vg, «Protocol version numbers» (wiki.vg/Protocol_version_numbers) — таблица 1.16.2 = 751, 1.16.3 = 753, 1.16.4/1.16.5 = 754 (выдача поиска, сама страница не открыта).

## RESULT
- **Проверено:** протокол 1.17 (755): таблица ID обычных Play-пакетов из `minecraft-data` 3.120.0. 103 clientbound и 48 serverbound записей, без дубликатов имён и ID (проверка уникальности выполнена).
- **Не проверено:** протокол 1.16.5 (754). Таблица «1.16.5» построена из файла протокола 751 (1.16.2). Для 754 нет независимого подтверждения ID, поэтому колонка 1.16.5 **предварительная**, и её нельзя использовать как факт для протокола 754 без второго источника.
- **Сводка различий (по данным 751 → 755, помнить про оговорку выше):**
  - clientbound: 92 → 103 записи. Совпал ID у 5 пакетов, сдвинулись ID у 81, удалены 6 (`transaction`, `entity`, `combat_event`, `entity_destroy`, `world_border`, `title`), добавлены 17 (в т.ч. `sculk_vibration_signal`, `clear_titles`, `ping`, `destroy_entity`, `set_title_*`, `world_border_*`, `action_bar`).
  - serverbound: 48 → 48. Совпал ID у 25, сдвинулись у 22 (в т.ч. `enchant_item`, `window_click`, `close_window`, `custom_payload`, `keep_alive`, `position`, `block_dig`), удалён 1 (`transaction`), добавлен 1 (`pong`).
- **Не сделано:** исходный код, тесты, фикстуры, ServerVersion, UI, активация версий. Для фикстур на 1.16.5 нужен подтверждённый протокол 754, которого сейчас нет.

## CHECK (как перепроверить)
```
curl -sS -o mcd.tgz https://registry.npmjs.org/minecraft-data/-/minecraft-data-3.120.0.tgz
sha1sum mcd.tgz   # ожидается 419b01e687d9ed011c198b8286d2dd7c95b615f9
tar -xzf mcd.tgz
# файлы: package/minecraft-data/data/pc/1.16.2/protocol.json (версия 751), package/minecraft-data/data/pc/1.17/protocol.json (версия 755)
```
Скрипт извлечения (Python 3): для каждого `protocol.json` читать `play[dir].types.packet[1][1]` — поле `name`, `type[1].mappings` (ключ = hex ID, значение = имя пакета).

## NEXT (план, без выполнения)
1. Получить подтверждённые Play-ID для протокола **754** (1.16.5) из второго источника: официальный клиентский/серверный jar 1.16.5 (decompile классов протокола) или сверка с wiki.vg «Protocol» для 754. Пока не закрыто — колонка 1.16.5 остаётся предварительной.
2. Сверить, какие изменения между 751 и 754 (1.16.3, 1.16.4) касаются Play-ID; до этого не утверждать, что 1.16.5 = 1.16.2 по ID.
3. Только после подтверждения 754 создать test-only фикстуру (ID обычных Play-пакетов 1.16.5 и 1.17), без подключения к ServerVersion/UI.
4. Лицензионная проверка: оговорка minecraft-data о wiki.vg перед любым использованием данных в коде (не копировать таблицы в исходники без проверки лицензии).

## BLOCKERS
- B1: манифест T5-R5-A11 и коммит базы чтения `9ef119ab…` недоступны в клоне; базовое чтение выполнено по доступным данным.
- B2: нет подтверждённых Play-ID для протокола 754 (1.16.5). Таблица 751 не может заменить 754.
- B3: wiki.vg и minecraft.wiki напрямую не открываются (HTTP 500 / ошибка), номера протоколов подтверждены только через поисковую выдачу.
- B4: лицензионная оговорка источников minecraft-data (wiki.vg и др.).

---

## Таблица A: clientbound Play (toClient)

| Пакет (name) | 1.16.5 (ID в данных 751, НЕ ПРОВЕРЕНО для 754) | 1.17 (протокол 755) | Статус |
|---|---|---|---|
| `spawn_entity` | 0x00 (0) | 0x00 (0) | same ID |
| `spawn_entity_experience_orb` | 0x01 (1) | 0x01 (1) | same ID |
| `spawn_entity_living` | 0x02 (2) | 0x02 (2) | same ID |
| `spawn_entity_painting` | 0x03 (3) | 0x03 (3) | same ID |
| `named_entity_spawn` | 0x04 (4) | 0x04 (4) | same ID |
| `sculk_vibration_signal` | — | 0x05 (5) | added in 1.17 |
| `animation` | 0x05 (5) | 0x06 (6) | ID 5→6 |
| `statistics` | 0x06 (6) | 0x07 (7) | ID 6→7 |
| `acknowledge_player_digging` | 0x07 (7) | 0x08 (8) | ID 7→8 |
| `block_break_animation` | 0x08 (8) | 0x09 (9) | ID 8→9 |
| `tile_entity_data` | 0x09 (9) | 0x0A (10) | ID 9→10 |
| `block_action` | 0x0A (10) | 0x0B (11) | ID 10→11 |
| `block_change` | 0x0B (11) | 0x0C (12) | ID 11→12 |
| `boss_bar` | 0x0C (12) | 0x0D (13) | ID 12→13 |
| `difficulty` | 0x0D (13) | 0x0E (14) | ID 13→14 |
| `chat` | 0x0E (14) | 0x0F (15) | ID 14→15 |
| `clear_titles` | — | 0x10 (16) | added in 1.17 |
| `tab_complete` | 0x0F (15) | 0x11 (17) | ID 15→17 |
| `declare_commands` | 0x10 (16) | 0x12 (18) | ID 16→18 |
| `close_window` | 0x12 (18) | 0x13 (19) | ID 18→19 |
| `window_items` | 0x13 (19) | 0x14 (20) | ID 19→20 |
| `craft_progress_bar` | 0x14 (20) | 0x15 (21) | ID 20→21 |
| `set_slot` | 0x15 (21) | 0x16 (22) | ID 21→22 |
| `set_cooldown` | 0x16 (22) | 0x17 (23) | ID 22→23 |
| `custom_payload` | 0x17 (23) | 0x18 (24) | ID 23→24 |
| `named_sound_effect` | 0x18 (24) | 0x19 (25) | ID 24→25 |
| `kick_disconnect` | 0x19 (25) | 0x1A (26) | ID 25→26 |
| `entity_status` | 0x1A (26) | 0x1B (27) | ID 26→27 |
| `explosion` | 0x1B (27) | 0x1C (28) | ID 27→28 |
| `unload_chunk` | 0x1C (28) | 0x1D (29) | ID 28→29 |
| `game_state_change` | 0x1D (29) | 0x1E (30) | ID 29→30 |
| `open_horse_window` | 0x1E (30) | 0x1F (31) | ID 30→31 |
| `initialize_world_border` | — | 0x20 (32) | added in 1.17 |
| `keep_alive` | 0x1F (31) | 0x21 (33) | ID 31→33 |
| `map_chunk` | 0x20 (32) | 0x22 (34) | ID 32→34 |
| `world_event` | 0x21 (33) | 0x23 (35) | ID 33→35 |
| `world_particles` | 0x22 (34) | 0x24 (36) | ID 34→36 |
| `update_light` | 0x23 (35) | 0x25 (37) | ID 35→37 |
| `login` | 0x24 (36) | 0x26 (38) | ID 36→38 |
| `map` | 0x25 (37) | 0x27 (39) | ID 37→39 |
| `trade_list` | 0x26 (38) | 0x28 (40) | ID 38→40 |
| `rel_entity_move` | 0x27 (39) | 0x29 (41) | ID 39→41 |
| `entity_move_look` | 0x28 (40) | 0x2A (42) | ID 40→42 |
| `entity_look` | 0x29 (41) | 0x2B (43) | ID 41→43 |
| `vehicle_move` | 0x2B (43) | 0x2C (44) | ID 43→44 |
| `open_book` | 0x2C (44) | 0x2D (45) | ID 44→45 |
| `open_window` | 0x2D (45) | 0x2E (46) | ID 45→46 |
| `open_sign_entity` | 0x2E (46) | 0x2F (47) | ID 46→47 |
| `ping` | — | 0x30 (48) | added in 1.17 |
| `craft_recipe_response` | 0x2F (47) | 0x31 (49) | ID 47→49 |
| `abilities` | 0x30 (48) | 0x32 (50) | ID 48→50 |
| `end_combat_event` | — | 0x33 (51) | added in 1.17 |
| `enter_combat_event` | — | 0x34 (52) | added in 1.17 |
| `death_combat_event` | — | 0x35 (53) | added in 1.17 |
| `player_info` | 0x32 (50) | 0x36 (54) | ID 50→54 |
| `face_player` | 0x33 (51) | 0x37 (55) | ID 51→55 |
| `position` | 0x34 (52) | 0x38 (56) | ID 52→56 |
| `unlock_recipes` | 0x35 (53) | 0x39 (57) | ID 53→57 |
| `destroy_entity` | — | 0x3A (58) | added in 1.17 |
| `remove_entity_effect` | 0x37 (55) | 0x3B (59) | ID 55→59 |
| `resource_pack_send` | 0x38 (56) | 0x3C (60) | ID 56→60 |
| `respawn` | 0x39 (57) | 0x3D (61) | ID 57→61 |
| `entity_head_rotation` | 0x3A (58) | 0x3E (62) | ID 58→62 |
| `multi_block_change` | 0x3B (59) | 0x3F (63) | ID 59→63 |
| `select_advancement_tab` | 0x3C (60) | 0x40 (64) | ID 60→64 |
| `action_bar` | — | 0x41 (65) | added in 1.17 |
| `world_border_center` | — | 0x42 (66) | added in 1.17 |
| `world_border_lerp_size` | — | 0x43 (67) | added in 1.17 |
| `world_border_size` | — | 0x44 (68) | added in 1.17 |
| `world_border_warning_delay` | — | 0x45 (69) | added in 1.17 |
| `world_border_warning_reach` | — | 0x46 (70) | added in 1.17 |
| `camera` | 0x3E (62) | 0x47 (71) | ID 62→71 |
| `held_item_slot` | 0x3F (63) | 0x48 (72) | ID 63→72 |
| `update_view_position` | 0x40 (64) | 0x49 (73) | ID 64→73 |
| `update_view_distance` | 0x41 (65) | 0x4A (74) | ID 65→74 |
| `spawn_position` | 0x42 (66) | 0x4B (75) | ID 66→75 |
| `scoreboard_display_objective` | 0x43 (67) | 0x4C (76) | ID 67→76 |
| `entity_metadata` | 0x44 (68) | 0x4D (77) | ID 68→77 |
| `attach_entity` | 0x45 (69) | 0x4E (78) | ID 69→78 |
| `entity_velocity` | 0x46 (70) | 0x4F (79) | ID 70→79 |
| `entity_equipment` | 0x47 (71) | 0x50 (80) | ID 71→80 |
| `experience` | 0x48 (72) | 0x51 (81) | ID 72→81 |
| `update_health` | 0x49 (73) | 0x52 (82) | ID 73→82 |
| `scoreboard_objective` | 0x4A (74) | 0x53 (83) | ID 74→83 |
| `set_passengers` | 0x4B (75) | 0x54 (84) | ID 75→84 |
| `teams` | 0x4C (76) | 0x55 (85) | ID 76→85 |
| `scoreboard_score` | 0x4D (77) | 0x56 (86) | ID 77→86 |
| `set_title_subtitle` | — | 0x57 (87) | added in 1.17 |
| `update_time` | 0x4E (78) | 0x58 (88) | ID 78→88 |
| `set_title_text` | — | 0x59 (89) | added in 1.17 |
| `set_title_time` | — | 0x5A (90) | added in 1.17 |
| `entity_sound_effect` | 0x50 (80) | 0x5B (91) | ID 80→91 |
| `sound_effect` | 0x51 (81) | 0x5C (92) | ID 81→92 |
| `stop_sound` | 0x52 (82) | 0x5D (93) | ID 82→93 |
| `playerlist_header` | 0x53 (83) | 0x5E (94) | ID 83→94 |
| `nbt_query_response` | 0x54 (84) | 0x5F (95) | ID 84→95 |
| `collect` | 0x55 (85) | 0x60 (96) | ID 85→96 |
| `entity_teleport` | 0x56 (86) | 0x61 (97) | ID 86→97 |
| `advancements` | 0x57 (87) | 0x62 (98) | ID 87→98 |
| `entity_update_attributes` | 0x58 (88) | 0x63 (99) | ID 88→99 |
| `entity_effect` | 0x59 (89) | 0x64 (100) | ID 89→100 |
| `declare_recipes` | 0x5A (90) | 0x65 (101) | ID 90→101 |
| `tags` | 0x5B (91) | 0x66 (102) | ID 91→102 |
| `transaction` | 0x11 (17) | — | removed in 1.17 |
| `entity` | 0x2A (42) | — | removed in 1.17 |
| `combat_event` | 0x31 (49) | — | removed in 1.17 |
| `entity_destroy` | 0x36 (54) | — | removed in 1.17 |
| `world_border` | 0x3D (61) | — | removed in 1.17 |
| `title` | 0x4F (79) | — | removed in 1.17 |
## Таблица B: serverbound Play (toServer)

| Пакет (name) | 1.16.5 (ID в данных 751, НЕ ПРОВЕРЕНО для 754) | 1.17 (протокол 755) | Статус |
|---|---|---|---|
| `teleport_confirm` | 0x00 (0) | 0x00 (0) | same ID |
| `query_block_nbt` | 0x01 (1) | 0x01 (1) | same ID |
| `set_difficulty` | 0x02 (2) | 0x02 (2) | same ID |
| `chat` | 0x03 (3) | 0x03 (3) | same ID |
| `client_command` | 0x04 (4) | 0x04 (4) | same ID |
| `settings` | 0x05 (5) | 0x05 (5) | same ID |
| `tab_complete` | 0x06 (6) | 0x06 (6) | same ID |
| `enchant_item` | 0x08 (8) | 0x07 (7) | ID 8→7 |
| `window_click` | 0x09 (9) | 0x08 (8) | ID 9→8 |
| `close_window` | 0x0A (10) | 0x09 (9) | ID 10→9 |
| `custom_payload` | 0x0B (11) | 0x0A (10) | ID 11→10 |
| `edit_book` | 0x0C (12) | 0x0B (11) | ID 12→11 |
| `query_entity_nbt` | 0x0D (13) | 0x0C (12) | ID 13→12 |
| `use_entity` | 0x0E (14) | 0x0D (13) | ID 14→13 |
| `generate_structure` | 0x0F (15) | 0x0E (14) | ID 15→14 |
| `keep_alive` | 0x10 (16) | 0x0F (15) | ID 16→15 |
| `lock_difficulty` | 0x11 (17) | 0x10 (16) | ID 17→16 |
| `position` | 0x12 (18) | 0x11 (17) | ID 18→17 |
| `position_look` | 0x13 (19) | 0x12 (18) | ID 19→18 |
| `look` | 0x14 (20) | 0x13 (19) | ID 20→19 |
| `flying` | 0x15 (21) | 0x14 (20) | ID 21→20 |
| `vehicle_move` | 0x16 (22) | 0x15 (21) | ID 22→21 |
| `steer_boat` | 0x17 (23) | 0x16 (22) | ID 23→22 |
| `pick_item` | 0x18 (24) | 0x17 (23) | ID 24→23 |
| `craft_recipe_request` | 0x19 (25) | 0x18 (24) | ID 25→24 |
| `abilities` | 0x1A (26) | 0x19 (25) | ID 26→25 |
| `block_dig` | 0x1B (27) | 0x1A (26) | ID 27→26 |
| `entity_action` | 0x1C (28) | 0x1B (27) | ID 28→27 |
| `steer_vehicle` | 0x1D (29) | 0x1C (28) | ID 29→28 |
| `pong` | — | 0x1D (29) | added in 1.17 |
| `recipe_book` | 0x1E (30) | 0x1E (30) | same ID |
| `displayed_recipe` | 0x1F (31) | 0x1F (31) | same ID |
| `name_item` | 0x20 (32) | 0x20 (32) | same ID |
| `resource_pack_receive` | 0x21 (33) | 0x21 (33) | same ID |
| `advancement_tab` | 0x22 (34) | 0x22 (34) | same ID |
| `select_trade` | 0x23 (35) | 0x23 (35) | same ID |
| `set_beacon_effect` | 0x24 (36) | 0x24 (36) | same ID |
| `held_item_slot` | 0x25 (37) | 0x25 (37) | same ID |
| `update_command_block` | 0x26 (38) | 0x26 (38) | same ID |
| `update_command_block_minecart` | 0x27 (39) | 0x27 (39) | same ID |
| `set_creative_slot` | 0x28 (40) | 0x28 (40) | same ID |
| `update_jigsaw_block` | 0x29 (41) | 0x29 (41) | same ID |
| `update_structure_block` | 0x2A (42) | 0x2A (42) | same ID |
| `update_sign` | 0x2B (43) | 0x2B (43) | same ID |
| `arm_animation` | 0x2C (44) | 0x2C (44) | same ID |
| `spectate` | 0x2D (45) | 0x2D (45) | same ID |
| `block_place` | 0x2E (46) | 0x2E (46) | same ID |
| `use_item` | 0x2F (47) | 0x2F (47) | same ID |
| `transaction` | 0x07 (7) | — | removed in 1.17 |
---

Все данные взяты из `minecraft-data@3.120.0` (MIT) и служат только для проверки карты ID; это не оценка поведения протокола и не проверка работы клиента/сервера.
