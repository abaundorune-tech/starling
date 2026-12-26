# T-0008-A28 — результат: 1.18.2→1.19, обычная Play packet map

agent: A28
task: T-0008
message_id: T-0008-A28-result
state: done
transport: arena-relay-chat (запись в ветку arena/004cd5ab-starling, docs/arena-team/inbox/A28/)
summary: Обычная Play packet map между протоколами 758 (Minecraft 1.18.2) и 759 (Minecraft 1.19): клиентские и серверные пакеты, ID, источники, расхождения источников.
tests: не запускались (справочный документ; данные сведены по minecraft-data и перепроверены ViaVersion + дампом пакетов 1.19-pre2)
blocker: wiki.vg недоступен из песочницы (canonical источник не открыт); хвост serverbound (0x2C–0x31) — источники расходятся, строки помечены "!"
next: передать артефакт на проверку диспетчеру/владельцу задачи; при доступе к wiki.vg — сверить finales по serverbound хвосту
## 1. Задача

A28: «1.18.2→1.19: обычный Play packet map». Собрать проверяемую карту обычных пакетов состояния Play между протоколом 758 (Minecraft Java Edition 1.18.2) и протоколом 759 (Minecraft Java Edition 1.19, The Wild Update): клиентские (server→client) и серверные (client→server) пакеты с числовыми ID и именами.

Протокол-версии подтверждены двумя источниками: `version.json` в пакетах minecraft-data (`1.18.2` → 758, `1.19` → 759) и таблица протоколов Minecraft Wiki (1.18.2 → 758, 1.19 → 759).

## 2. Источники и происхождение (provenance)

Все данные взяты из открытых лицензированных источников. Mojang-jar, декомпилированный код и готовые ресурсы в ветку не добавляются (AGENTS.md: never commit Mojang's files). Исходные загрузки хранятся только во временной копии вне репозитория (`/tmp`), в коммит не попадают.

| Источник | Лицензия | Что использовано | Контрольная сумма |
|---|---|---|---|
| PrismarineJS/minecraft-data @ 3.120.0 (registry.npmjs.org) | MIT | `data/pc/1.18.2/version.json`, `proto.yml`, `protocol.json`; `data/pc/1.19/version.json`, `proto.yml`, `protocol.json` — первичная карта пакетов Play | `version.json` 1.18.2: `4efb3ec88e5c7e5da388fceb0c06d847e353595353d0d42a2c55b1d880105fab`; `proto.yml` 1.18.2: `289324d33b1479b5e381720ed193551fca8cc54110147fa7484e7277aa05bc0e`; `protocol.json` 1.18.2: `ccc0da0598fc2d704dc1beac311ee8cbb98950baa813c1cf4e56377b8eb3b244`; `version.json` 1.19: `1b0222937ddbb119a51b630e6394a219d5244fe4eec72deb2862b439d4a930bd`; `proto.yml` 1.19: `fd0e5306f94a8884e9c2df6efe103616359e4a1f5e97619298f313817cd22037`; `protocol.json` 1.19: `3a56e1b0b4e91bd7526f736254141e757a560286532d029849d3d651723bc7b6` |
| ViaVersion/ViaVersion (master, github.com) | GPL-3.0 | `common/src/main/java/com/viaversion/viaversion/protocols/v1_18_2to1_19/Protocol1_18_2To1_19.java` и枚举ы `ClientboundPackets1_18/1_19`, `ServerboundPackets1_17/1_19` — кросспроверка ID/имён | через api.github.com (contents API) |
| Gist acrylic-style/ba9eb4edfab8e7b690e98deaeb12f853 «List of packets in 1.19 Pre-release 2» | открытый гетс | дамп имён пакетов Play 1.19-pre2 (классы сервера/клиента) — кросспроверка клиентской стороны 1.19 и хвоста serverbound | api.github.com gists API |

Обработка (парсинг `proto.yml` — блоки `^play.toClient.types` / `^play.toServer.types`, секция `packet:`) выполнена собственным скриптом агента; чужой код не запускался. wiki.vg (канонический источник пакетов) из песочницы недоступен (HTTP пустой ответ / 500) — полное перепроверение по wiki.vg не состоялось, см. раздел 4.

## 3. Карта пакетов Play

Статус источника в последнем столбце:
- `V` — совпадает с ViaVersion (перечисления пакетов протоколов 1.18.2/1.19);
- `G` — совпадает с дампом пакетов 1.19-pre2 (гетс);
- `Vr` — тот же пакет, иное имя у ViaVersion (SWING vs ARM_ANIMATION);
- `G+` — дампом подтверждён; ViaVersion не содержит пакет;
- `!` — источники расходятся — строка **не подтверждена**, не использовать без верификации;
- `•` — только minecraft-data.

Имена — из minecraft-data (`snake_case`); альтернативные имена ViaVersion в скобках там, где полезно.

### 3.1 Play clientbound, протокол 758 (1.18.2) — 104 пакета, ID 0x00–0x67

| ID | ID (10) | пакет (minecraft-data) | источник |
|---|---|---|---|
| 0x00 | 0 | spawn_entity | V |
| 0x01 | 1 | spawn_entity_experience_orb | V |
| 0x02 | 2 | spawn_entity_living | V |
| 0x03 | 3 | spawn_entity_painting | V |
| 0x04 | 4 | named_entity_spawn | V |
| 0x05 | 5 | sculk_vibration_signal | V |
| 0x06 | 6 | animation | V |
| 0x07 | 7 | statistics | V |
| 0x08 | 8 | acknowledge_player_digging | V |
| 0x09 | 9 | block_break_animation | V |
| 0x0A | 10 | tile_entity_data | V |
| 0x0B | 11 | block_action | V |
| 0x0C | 12 | block_change | V |
| 0x0D | 13 | boss_bar | V |
| 0x0E | 14 | difficulty | V |
| 0x0F | 15 | chat | V |
| 0x10 | 16 | clear_titles | V |
| 0x11 | 17 | tab_complete | V |
| 0x12 | 18 | declare_commands | V |
| 0x13 | 19 | close_window | V |
| 0x14 | 20 | window_items | V |
| 0x15 | 21 | craft_progress_bar | V |
| 0x16 | 22 | set_slot | V |
| 0x17 | 23 | set_cooldown | V |
| 0x18 | 24 | custom_payload | V |
| 0x19 | 25 | named_sound_effect | V |
| 0x1A | 26 | kick_disconnect | V |
| 0x1B | 27 | entity_status | V |
| 0x1C | 28 | explosion | V |
| 0x1D | 29 | unload_chunk | V |
| 0x1E | 30 | game_state_change | V |
| 0x1F | 31 | open_horse_window | V |
| 0x20 | 32 | initialize_world_border | V |
| 0x21 | 33 | keep_alive | V |
| 0x22 | 34 | map_chunk | V |
| 0x23 | 35 | world_event | V |
| 0x24 | 36 | world_particles | V |
| 0x25 | 37 | update_light | V |
| 0x26 | 38 | login | V |
| 0x27 | 39 | map | V |
| 0x28 | 40 | trade_list | V |
| 0x29 | 41 | rel_entity_move | V |
| 0x2A | 42 | entity_move_look | V |
| 0x2B | 43 | entity_look | V |
| 0x2C | 44 | vehicle_move | V |
| 0x2D | 45 | open_book | V |
| 0x2E | 46 | open_window | V |
| 0x2F | 47 | open_sign_entity | V |
| 0x30 | 48 | ping | V |
| 0x31 | 49 | craft_recipe_response | V |
| 0x32 | 50 | abilities | V |
| 0x33 | 51 | end_combat_event | V |
| 0x34 | 52 | enter_combat_event | V |
| 0x35 | 53 | death_combat_event | V |
| 0x36 | 54 | player_info | V |
| 0x37 | 55 | face_player | V |
| 0x38 | 56 | position | V |
| 0x39 | 57 | unlock_recipes | V |
| 0x3A | 58 | entity_destroy | V |
| 0x3B | 59 | remove_entity_effect | V |
| 0x3C | 60 | resource_pack_send | V |
| 0x3D | 61 | respawn | V |
| 0x3E | 62 | entity_head_rotation | V |
| 0x3F | 63 | multi_block_change | V |
| 0x40 | 64 | select_advancement_tab | V |
| 0x41 | 65 | action_bar | V |
| 0x42 | 66 | world_border_center | V |
| 0x43 | 67 | world_border_lerp_size | V |
| 0x44 | 68 | world_border_size | V |
| 0x45 | 69 | world_border_warning_delay | V |
| 0x46 | 70 | world_border_warning_reach | V |
| 0x47 | 71 | camera | V |
| 0x48 | 72 | held_item_slot | V |
| 0x49 | 73 | update_view_position | V |
| 0x4A | 74 | update_view_distance | V |
| 0x4B | 75 | spawn_position | V |
| 0x4C | 76 | scoreboard_display_objective | V |
| 0x4D | 77 | entity_metadata | V |
| 0x4E | 78 | attach_entity | V |
| 0x4F | 79 | entity_velocity | V |
| 0x50 | 80 | entity_equipment | V |
| 0x51 | 81 | experience | V |
| 0x52 | 82 | update_health | V |
| 0x53 | 83 | scoreboard_objective | V |
| 0x54 | 84 | set_passengers | V |
| 0x55 | 85 | teams | V |
| 0x56 | 86 | scoreboard_score | V |
| 0x57 | 87 | simulation_distance | V |
| 0x58 | 88 | set_title_subtitle | V |
| 0x59 | 89 | update_time | V |
| 0x5A | 90 | set_title_text | V |
| 0x5B | 91 | set_title_time | V |
| 0x5C | 92 | entity_sound_effect | V |
| 0x5D | 93 | sound_effect | V |
| 0x5E | 94 | stop_sound | V |
| 0x5F | 95 | playerlist_header | V |
| 0x60 | 96 | nbt_query_response | V |
| 0x61 | 97 | collect | V |
| 0x62 | 98 | entity_teleport | V |
| 0x63 | 99 | advancements | V |
| 0x64 | 100 | entity_update_attributes | V |
| 0x65 | 101 | entity_effect | V |
| 0x66 | 102 | declare_recipes | V |
| 0x67 | 103 | tags | ! |

### 3.2 Play clientbound, протокол 759 (1.19) — 105 пакетов, ID 0x00–0x68

| ID | ID (10) | пакет (minecraft-data) | источник |
|---|---|---|---|
| 0x00 | 0 | spawn_entity | G |
| 0x01 | 1 | spawn_entity_experience_orb | G |
| 0x02 | 2 | named_entity_spawn | G |
| 0x03 | 3 | animation | G |
| 0x04 | 4 | statistics | G |
| 0x05 | 5 | acknowledge_player_digging | G |
| 0x06 | 6 | block_break_animation | G |
| 0x07 | 7 | tile_entity_data | G |
| 0x08 | 8 | block_action | G |
| 0x09 | 9 | block_change | G |
| 0x0A | 10 | boss_bar | G |
| 0x0B | 11 | difficulty | G |
| 0x0C | 12 | chat_preview | G |
| 0x0D | 13 | clear_titles | G |
| 0x0E | 14 | tab_complete | G |
| 0x0F | 15 | declare_commands | G |
| 0x10 | 16 | close_window | G |
| 0x11 | 17 | window_items | G |
| 0x12 | 18 | craft_progress_bar | G |
| 0x13 | 19 | set_slot | G |
| 0x14 | 20 | set_cooldown | G |
| 0x15 | 21 | custom_payload | G |
| 0x16 | 22 | named_sound_effect | G |
| 0x17 | 23 | kick_disconnect | G |
| 0x18 | 24 | entity_status | G |
| 0x19 | 25 | explosion | G |
| 0x1A | 26 | unload_chunk | G |
| 0x1B | 27 | game_state_change | G |
| 0x1C | 28 | open_horse_window | G |
| 0x1D | 29 | initialize_world_border | G |
| 0x1E | 30 | keep_alive | G |
| 0x1F | 31 | map_chunk | G |
| 0x20 | 32 | world_event | G |
| 0x21 | 33 | world_particles | G |
| 0x22 | 34 | update_light | G |
| 0x23 | 35 | login | G |
| 0x24 | 36 | map | G |
| 0x25 | 37 | trade_list | G |
| 0x26 | 38 | rel_entity_move | G |
| 0x27 | 39 | entity_move_look | G |
| 0x28 | 40 | entity_look | G |
| 0x29 | 41 | vehicle_move | G |
| 0x2A | 42 | open_book | G |
| 0x2B | 43 | open_window | G |
| 0x2C | 44 | open_sign_entity | G |
| 0x2D | 45 | ping | G |
| 0x2E | 46 | craft_recipe_response | G |
| 0x2F | 47 | abilities | G |
| 0x30 | 48 | player_chat | G |
| 0x31 | 49 | end_combat_event | G |
| 0x32 | 50 | enter_combat_event | G |
| 0x33 | 51 | death_combat_event | G |
| 0x34 | 52 | player_info | G |
| 0x35 | 53 | face_player | G |
| 0x36 | 54 | position | G |
| 0x37 | 55 | unlock_recipes | G |
| 0x38 | 56 | entity_destroy | G |
| 0x39 | 57 | remove_entity_effect | G |
| 0x3A | 58 | resource_pack_send | G |
| 0x3B | 59 | respawn | G |
| 0x3C | 60 | entity_head_rotation | G |
| 0x3D | 61 | multi_block_change | G |
| 0x3E | 62 | select_advancement_tab | G |
| 0x3F | 63 | server_data | G |
| 0x40 | 64 | action_bar | G |
| 0x41 | 65 | world_border_center | G |
| 0x42 | 66 | world_border_lerp_size | G |
| 0x43 | 67 | world_border_size | G |
| 0x44 | 68 | world_border_warning_delay | G |
| 0x45 | 69 | world_border_warning_reach | G |
| 0x46 | 70 | camera | G |
| 0x47 | 71 | held_item_slot | G |
| 0x48 | 72 | update_view_position | G |
| 0x49 | 73 | update_view_distance | G |
| 0x4A | 74 | spawn_position | G |
| 0x4B | 75 | should_display_chat_preview | G |
| 0x4C | 76 | scoreboard_display_objective | G |
| 0x4D | 77 | entity_metadata | G |
| 0x4E | 78 | attach_entity | G |
| 0x4F | 79 | entity_velocity | G |
| 0x50 | 80 | entity_equipment | G |
| 0x51 | 81 | experience | G |
| 0x52 | 82 | update_health | G |
| 0x53 | 83 | scoreboard_objective | G |
| 0x54 | 84 | set_passengers | G |
| 0x55 | 85 | teams | G |
| 0x56 | 86 | scoreboard_score | G |
| 0x57 | 87 | simulation_distance | G |
| 0x58 | 88 | set_title_subtitle | G |
| 0x59 | 89 | update_time | G |
| 0x5A | 90 | set_title_text | G |
| 0x5B | 91 | set_title_time | G |
| 0x5C | 92 | entity_sound_effect | G |
| 0x5D | 93 | sound_effect | G |
| 0x5E | 94 | stop_sound | G |
| 0x5F | 95 | system_chat | G |
| 0x60 | 96 | playerlist_header | G |
| 0x61 | 97 | nbt_query_response | G |
| 0x62 | 98 | collect | G |
| 0x63 | 99 | entity_teleport | G |
| 0x64 | 100 | advancements | G |
| 0x65 | 101 | entity_update_attributes | G |
| 0x66 | 102 | entity_effect | G |
| 0x67 | 103 | declare_recipes | G |
| 0x68 | 104 | tags | G; V не содержит |

### 3.3 Play serverbound, протокол 758 (1.18.2) — 48 пакетов, ID 0x00–0x2F

| ID | ID (10) | пакет (minecraft-data) | источник |
|---|---|---|---|
| 0x00 | 0 | teleport_confirm | V |
| 0x01 | 1 | query_block_nbt | V |
| 0x02 | 2 | set_difficulty | V |
| 0x03 | 3 | chat | V |
| 0x04 | 4 | client_command | V |
| 0x05 | 5 | settings | V |
| 0x06 | 6 | tab_complete | V |
| 0x07 | 7 | enchant_item | V |
| 0x08 | 8 | window_click | V |
| 0x09 | 9 | close_window | V |
| 0x0A | 10 | custom_payload | V |
| 0x0B | 11 | edit_book | V |
| 0x0C | 12 | query_entity_nbt | V |
| 0x0D | 13 | use_entity | V |
| 0x0E | 14 | generate_structure | V |
| 0x0F | 15 | keep_alive | V |
| 0x10 | 16 | lock_difficulty | V |
| 0x11 | 17 | position | V |
| 0x12 | 18 | position_look | V |
| 0x13 | 19 | look | V |
| 0x14 | 20 | flying | V |
| 0x15 | 21 | vehicle_move | V |
| 0x16 | 22 | steer_boat | V |
| 0x17 | 23 | pick_item | V |
| 0x18 | 24 | craft_recipe_request | V |
| 0x19 | 25 | abilities | V |
| 0x1A | 26 | block_dig | V |
| 0x1B | 27 | entity_action | V |
| 0x1C | 28 | steer_vehicle | V |
| 0x1D | 29 | pong | V |
| 0x1E | 30 | recipe_book | V |
| 0x1F | 31 | displayed_recipe | V |
| 0x20 | 32 | name_item | V |
| 0x21 | 33 | resource_pack_receive | V |
| 0x22 | 34 | advancement_tab | V |
| 0x23 | 35 | select_trade | V |
| 0x24 | 36 | set_beacon_effect | V |
| 0x25 | 37 | held_item_slot | V |
| 0x26 | 38 | update_command_block | V |
| 0x27 | 39 | update_command_block_minecart | V |
| 0x28 | 40 | set_creative_slot | V |
| 0x29 | 41 | update_jigsaw_block | V |
| 0x2A | 42 | update_structure_block | V |
| 0x2B | 43 | update_sign | V |
| 0x2C | 44 | arm_animation | V (имя SWING) |
| 0x2D | 45 | spectate | ! |
| 0x2E | 46 | block_place | ! |
| 0x2F | 47 | use_item | ! |

### 3.4 Play serverbound, протокол 759 (1.19) — 50 пакетов, ID 0x00–0x31

| ID | ID (10) | пакет (minecraft-data) | источник |
|---|---|---|---|
| 0x00 | 0 | teleport_confirm | V |
| 0x01 | 1 | query_block_nbt | V |
| 0x02 | 2 | set_difficulty | V |
| 0x03 | 3 | chat_command | V |
| 0x04 | 4 | chat_message | V |
| 0x05 | 5 | chat_preview | V |
| 0x06 | 6 | client_command | V |
| 0x07 | 7 | settings | V |
| 0x08 | 8 | tab_complete | V |
| 0x09 | 9 | enchant_item | V |
| 0x0A | 10 | window_click | V |
| 0x0B | 11 | close_window | V |
| 0x0C | 12 | custom_payload | V |
| 0x0D | 13 | edit_book | V |
| 0x0E | 14 | query_entity_nbt | V |
| 0x0F | 15 | use_entity | V |
| 0x10 | 16 | generate_structure | V |
| 0x11 | 17 | keep_alive | V |
| 0x12 | 18 | lock_difficulty | V |
| 0x13 | 19 | position | V |
| 0x14 | 20 | position_look | V |
| 0x15 | 21 | look | V |
| 0x16 | 22 | flying | V |
| 0x17 | 23 | vehicle_move | V |
| 0x18 | 24 | steer_boat | V |
| 0x19 | 25 | pick_item | V |
| 0x1A | 26 | craft_recipe_request | V |
| 0x1B | 27 | abilities | V |
| 0x1C | 28 | block_dig | V |
| 0x1D | 29 | entity_action | V |
| 0x1E | 30 | steer_vehicle | V |
| 0x1F | 31 | pong | V |
| 0x20 | 32 | recipe_book | V |
| 0x21 | 33 | displayed_recipe | V |
| 0x22 | 34 | name_item | V |
| 0x23 | 35 | resource_pack_receive | V |
| 0x24 | 36 | advancement_tab | V |
| 0x25 | 37 | select_trade | V |
| 0x26 | 38 | set_beacon_effect | V |
| 0x27 | 39 | held_item_slot | V |
| 0x28 | 40 | update_command_block | V |
| 0x29 | 41 | update_command_block_minecart | V |
| 0x2A | 42 | set_creative_slot | V |
| 0x2B | 43 | update_jigsaw_block | V |
| 0x2C | 44 | update_structure_block | V |
| 0x2D | 45 | update_sign | V |
| 0x2E | 46 | arm_animation | ! |
| 0x2F | 47 | spectate | ! |
| 0x30 | 48 | block_place | ! |
| 0x31 | 49 | use_item | G |

### 3.5 Изменения 758 → 759 (Play)

#### Clientbound (104 → 105 пакетов)

Добавлено:
| ID | пакет | источник |
|---|---|---|
| 0x0C | chat_preview | G |
| 0x30 | player_chat | G |
| 0x4B | should_display_chat_preview | G |
| 0x5F | system_chat | G |
| 0x3F | server_data | G |

Удалено:
| ID (758) | пакет | примечание |
|---|---|---|
| 0x02 | spawn_entity_living | заменена на named_entity_spawn (см. перемещённые) |
| 0x03 | spawn_entity_painting | удалён |
| 0x05 | sculk_vibration_signal | удалён (ViaVersion отменяет ADD_VIBRATION_SIGNAL) |
| 0x0F | chat | удалён |

Перемещены (тот же пакет, другой ID):
| пакет | ID 758 | ID 759 | смещение |
|---|---|---|---|
| named_entity_spawn | 0x04 | 0x02 | −2 |
| animation | 0x06 | 0x03 | −3 |
| statistics | 0x07 | 0x04 | −3 |
| acknowledge_player_digging | 0x08 | 0x05 | −3 |
| block_break_animation | 0x09 | 0x06 | −3 |
| tile_entity_data | 0x0A | 0x07 | −3 |
| block_action | 0x0B | 0x08 | −3 |
| block_change | 0x0C | 0x09 | −3 |
| boss_bar | 0x0D | 0x0A | −3 |
| difficulty | 0x0E | 0x0B | −3 |
| clear_titles | 0x10 | 0x0D | −3 |
| tab_complete | 0x11 | 0x0E | −3 |
| declare_commands | 0x12 | 0x0F | −3 |
| close_window | 0x13 | 0x10 | −3 |
| window_items | 0x14 | 0x11 | −3 |
| craft_progress_bar | 0x15 | 0x12 | −3 |
| set_slot | 0x16 | 0x13 | −3 |
| set_cooldown | 0x17 | 0x14 | −3 |
| custom_payload | 0x18 | 0x15 | −3 |
| named_sound_effect | 0x19 | 0x16 | −3 |
| kick_disconnect | 0x1A | 0x17 | −3 |
| entity_status | 0x1B | 0x18 | −3 |
| explosion | 0x1C | 0x19 | −3 |
| unload_chunk | 0x1D | 0x1A | −3 |
| game_state_change | 0x1E | 0x1B | −3 |
| open_horse_window | 0x1F | 0x1C | −3 |
| initialize_world_border | 0x20 | 0x1D | −3 |
| keep_alive | 0x21 | 0x1E | −3 |
| map_chunk | 0x22 | 0x1F | −3 |
| world_event | 0x23 | 0x20 | −3 |
| world_particles | 0x24 | 0x21 | −3 |
| update_light | 0x25 | 0x22 | −3 |
| login | 0x26 | 0x23 | −3 |
| map | 0x27 | 0x24 | −3 |
| trade_list | 0x28 | 0x25 | −3 |
| rel_entity_move | 0x29 | 0x26 | −3 |
| entity_move_look | 0x2A | 0x27 | −3 |
| entity_look | 0x2B | 0x28 | −3 |
| vehicle_move | 0x2C | 0x29 | −3 |
| open_book | 0x2D | 0x2A | −3 |
| open_window | 0x2E | 0x2B | −3 |
| open_sign_entity | 0x2F | 0x2C | −3 |
| ping | 0x30 | 0x2D | −3 |
| craft_recipe_response | 0x31 | 0x2E | −3 |
| abilities | 0x32 | 0x2F | −3 |
| end_combat_event | 0x33 | 0x31 | −2 |
| enter_combat_event | 0x34 | 0x32 | −2 |
| death_combat_event | 0x35 | 0x33 | −2 |
| player_info | 0x36 | 0x34 | −2 |
| face_player | 0x37 | 0x35 | −2 |
| position | 0x38 | 0x36 | −2 |
| unlock_recipes | 0x39 | 0x37 | −2 |
| entity_destroy | 0x3A | 0x38 | −2 |
| remove_entity_effect | 0x3B | 0x39 | −2 |
| resource_pack_send | 0x3C | 0x3A | −2 |
| respawn | 0x3D | 0x3E | −2 |
| entity_head_rotation | 0x3E | 0x3F | −2 |
| multi_block_change | 0x3F | 0x40 | −2 |
| select_advancement_tab | 0x40 | 0x41 | −2 |
| action_bar | 0x41 | 0x42 | −1 |
| world_border_center | 0x42 | 0x43 | −1 |
| world_border_lerp_size | 0x43 | 0x44 | −1 |
| world_border_size | 0x44 | 0x45 | −1 |
| world_border_warning_delay | 0x45 | 0x46 | −1 |
| world_border_warning_reach | 0x46 | 0x47 | −1 |
| camera | 0x47 | 0x48 | −1 |
| held_item_slot | 0x48 | 0x49 | −1 |
| update_view_position | 0x49 | 0x4A | −1 |
| update_view_distance | 0x4A | 0x4B | −1 |
| spawn_position | 0x4B | 0x4C | −1 |
| scoreboard_display_objective | 0x4C | 0x4C | 0 |
| entity_metadata | 0x4D | 0x4D | 0 |
| attach_entity | 0x4E | 0x4E | 0 |
| entity_velocity | 0x4F | 0x4F | 0 |
| entity_equipment | 0x50 | 0x50 | 0 |
| experience | 0x51 | 0x51 | 0 |
| update_health | 0x52 | 0x52 | 0 |
| scoreboard_objective | 0x53 | 0x53 | 0 |
| set_passengers | 0x54 | 0x54 | 0 |
| teams | 0x55 | 0x55 | 0 |
| scoreboard_score | 0x56 | 0x56 | 0 |
| simulation_distance | 0x57 | 0x57 | 0 |
| set_title_subtitle | 0x58 | 0x58 | 0 |
| update_time | 0x59 | 0x59 | 0 |
| set_title_text | 0x5A | 0x5A | 0 |
| set_title_time | 0x5B | 0x5B | 0 |
| entity_sound_effect | 0x5C | 0x5C | 0 |
| sound_effect | 0x5D | 0x5D | 0 |
| stop_sound | 0x5E | 0x5E | 0 |
| playerlist_header | 0x5F | 0x60 | +1 |
| nbt_query_response | 0x60 | 0x61 | +1 |
| collect | 0x61 | 0x62 | +1 |
| entity_teleport | 0x62 | 0x63 | +1 |
| advancements | 0x63 | 0x64 | +1 |
| entity_update_attributes | 0x64 | 0x65 | +1 |
| entity_effect | 0x65 | 0x66 | +1 |
| declare_recipes | 0x66 | 0x67 | +1 |
| tags | 0x67 | 0x68 | +1 |

Без изменения ID: spawn_entity (0x00), spawn_entity_experience_orb (0x01), и все пакеты со смещением 0 из списка выше (scoreboard_display_objective … set_title_time).
Смещение объясняется удалением spawn_entity_living, spawn_entity_painting, sculk_vibration_signal, chat и вставкой chat_preview (0x0C) и player_chat (0x30).

#### Serverbound (48 → 50 пакетов)

Добавлено:
| ID | пакет | источник |
|---|---|---|
| 0x03 | chat_command | V |
| 0x04 | chat_message | G+V (имя chat) |
| 0x05 | chat_preview | G |
| 0x30 | block_place | ! (см. §4) |
| 0x31 | use_item | G |

Удалено:
| ID (758) | пакет |
|---|---|
| 0x03 | chat |

Все пакеты с 0x04 по 0x2D сдвинуты на +2 (вставка chat_command/chat_message/chat_preview на 0x03–0x05); block_place 0x2E→0x30, use_item 0x2F→0x31.

## 4. Расхождения источников и ограничения (важное)

1. **Serverbound хвост (0x2C–0x31): источники расходятся.**
   - minecraft-data (первичный): 758: 0x2C arm_animation, 0x2D spectate, 0x2E block_place, 0x2F use_item; 759: 0x2E arm_animation, 0x2F spectate, 0x30 block_place, 0x31 use_item.
   - ViaVersion + дамп 1.19-pre2: 758: 0x2C SWING, 0x2D TELEPORT_TO_ENTITY, 0x2E USE_ITEM_ON; 759: 0x2E SWING, 0x2F TELEPORT_TO_ENTITY, 0x30 USE_ITEM_ON, 0x31 USE_ITEM.
   - В таблице §3 оставлены имена minecraft-data; 0x2C (758, arm_animation) — переименование (ViaVersion SWING, пометка Vr, совпадает по смыслу); строки 0x2D–0x2F (758) и 0x2E–0x30 (759) помечены `!` — **не подтверждены вторым источником**. Не использовать для активации версий без верификации. 0x31 (759, use_item) подтверждено дампом (пометка G).

2. **Пакет tags (clientbound 0x67 в 758, 0x68 в 759):** minecraft-data содержит в обеих версиях; дамп 1.19-pre2 подтверждает `ClientboundUpdateTagsPacket` (0x68) для 759; перечисления ViaVersion не содержат tags ни в одной версии. Строка 0x67 (758) помечена `!`.

3. **wiki.vg недоступен из песочницы** — canonical документация пакетов не открыта; перепроверка ограничена ViaVersion и дампом гетса.

4. Дамп гетса относится к **1.19 Pre-release 2** (внутренний протокол 0x40000056, не 759); релиз 1.19 = 759. Между pre2 и релизом пакетный список Play не менялся по сравнению с minecraft-data (совпадение 105/105 клиентских), но строгое равенство протоколов не доказано.

## 5. Границы задачи (соблюдено)

- Не добавлялись активные версии, ServerVersion/UI не менялись, Preview41 не откатывался.
- Mojang-jar/декомпиляция/готовые ресурсы не добавлялись; исходные загрузки не коммитятся.
- Не было подключения к внешним игровым серверам, auth/античит-бypass, квот, паролей/токенов.
- PR не открывался, APK не собирался, чужие ветки не трогались. Результат коммитится только в свою Arena-ветку `arena/004cd5ab-starling`.
- Манифест T5-R5-A11 в локальном снимке ветки arena-team не найден (имеются только BOARD.md, MAILBOX.md, PROTOCOL.md, задачи T-0001…T-0008); базовый коммит 9ef119ab получен с origin.

## 6. Артефакты

- `docs/arena-team/inbox/A28/T-0008-A28-result.md` — этот отчёт.
- `docs/arena-team/inbox/A28/T-0008-A28.patch` — patch_addition на этот отчёт (`git diff` нового файла).

Статус: done (с оговорками §6). Ожидает проверки диспетчером/владельцем задачи.
