# T-0008-A19 — Ordinary Play packet IDs, Java 1.19.4 → 1.20.1 (test-only mapping)

agent: A19
task: T-0008-A19
state: done
summary: Table of ordinary Play packet IDs for 1.19.4→1.20.1 with exact public sources; mapping is identity (1.19.4 and 1.20.1 share the same Play packet IDs). Test-only data fixture + verification script; no active version wiring, no UI changes.
tests: `python3 tools/verify_play_packet_ids_1_19_4_1_20_1.py` → OK (cross-checked ViaVersion + minecraft-data + identity-vs-1.20), exit 0. Rust tests not run: cargo/rustc unavailable in this sandbox.
blocker: no (data-only task; Rust toolchain absent, so verification is a Python data check, not a Rust unit test)
next: dispatcher may apply T-0008-A19.patch to a clean 9ef119ab tree and re-run the verifier; A20/A21 can consume the fixture for block/biome and registry mapping.

## Scope and constraints (respected)

- Reading base: public `preview-quarry-java-versions` @ `9ef119ab186bf094f4e661768e569f784aabb565` (Preview39) and the T5-R5-A11 manifest. T6/T7 not finished; no claims about them.
- Only ordinary, verifiable data / test-only fixtures. No active versions added to `ServerVersion`, no UI changes, no rollback of the private Preview41.
- Only legitimate public data with exact provenance. No exploitation, no external game servers, no auth/anticheat bypass, no quotas, no passwords/tokens.
- Sources live only in a separate temporary copy (`/tmp/a19/wt`, a `git worktree` of 9ef119ab). The branch carries the result doc and the patch only.
- No PR, no APK, no changes to main/arena-team/other branches.

## Result: the mapping is identity

1.19.4 (protocol 762) and 1.20.1 (protocol 763) use the **same ordinary Play packet IDs** in both
directions. 1.20.1 does not have its own protocol: it shares protocol 763 with 1.20.

Evidence for the shared protocol:
- ViaVersion `ProtocolVersion.java`: `v1_19_4 = register(762, "1.19.4")`,
  `v1_20 = register(763, "1.20-1.20.1", new SubVersionRange("1.20", 0, 1))`.
- minecraft-data `data/pc/1.20.1/version.json`: `{"minecraftVersion":"1.20.1","version":763,"majorVersion":"1.20"}`;
  1.20.1 has no `protocol.json` of its own (the directory holds only `sounds.json` and `version.json`).
- ViaVersion `Protocol1_20To1_20_2` is built on the same packet enums as 1.19.4
  (`ClientboundPackets1_19_4` / `ServerboundPackets1_19_4`), i.e. 1.20/1.20.1 packet IDs equal 1.19.4's.

So the 1.19.4→1.20.1 Play packet ID table is a single table (below), valid for both endpoints.

## Play packet ID table (ordinary packets)

Direction / count / ID range:
- clientbound: 111 packets, IDs 0x00–0x6E
- serverbound: 51 packets, IDs 0x00–0x32

The full machine-readable table (id, id_hex, name from ViaVersion, name from minecraft-data) is in the
fixture `crates/horizon-protocol/tests/play_packet_ids_1_19_4_1_20_1.json` (added by the patch).
The two public sources agree on the **ID at every position**; only the display names differ because the
two projects use different naming conventions (ViaVersion `UPPER_SNAKE` vs minecraft-data `snake_case`).

### clientbound (server → client), 0x00–0x6E

| ID | ViaVersion name | minecraft-data name |
|----|-----------------|---------------------|
| 0x00 | BUNDLE_DELIMITER | bundle_delimiter |
| 0x01 | ADD_ENTITY | spawn_entity |
| 0x02 | ADD_EXPERIENCE_ORB | spawn_entity_experience_orb |
| 0x03 | ADD_PLAYER | named_entity_spawn |
| 0x04 | ANIMATE | animation |
| 0x05 | AWARD_STATS | statistics |
| 0x06 | BLOCK_CHANGED_ACK | acknowledge_player_digging |
| 0x07 | BLOCK_DESTRUCTION | block_break_animation |
| 0x08 | BLOCK_ENTITY_DATA | tile_entity_data |
| 0x09 | BLOCK_EVENT | block_action |
| 0x0A | BLOCK_UPDATE | block_change |
| 0x0B | BOSS_EVENT | boss_bar |
| 0x0C | CHANGE_DIFFICULTY | difficulty |
| 0x0D | CHUNKS_BIOMES | chunk_biomes |
| 0x0E | CLEAR_TITLES | clear_titles |
| 0x0F | COMMAND_SUGGESTIONS | tab_complete |
| 0x10 | COMMANDS | declare_commands |
| 0x11 | CONTAINER_CLOSE | close_window |
| 0x12 | CONTAINER_SET_CONTENT | window_items |
| 0x13 | CONTAINER_SET_DATA | craft_progress_bar |
| 0x14 | CONTAINER_SET_SLOT | set_slot |
| 0x15 | COOLDOWN | set_cooldown |
| 0x16 | CUSTOM_CHAT_COMPLETIONS | chat_suggestions |
| 0x17 | CUSTOM_PAYLOAD | custom_payload |
| 0x18 | DAMAGE_EVENT | damage_event |
| 0x19 | DELETE_CHAT | hide_message |
| 0x1A | DISCONNECT | kick_disconnect |
| 0x1B | DISGUISED_CHAT | profileless_chat |
| 0x1C | ENTITY_EVENT | entity_status |
| 0x1D | EXPLODE | explosion |
| 0x1E | FORGET_LEVEL_CHUNK | unload_chunk |
| 0x1F | GAME_EVENT | game_state_change |
| 0x20 | HORSE_SCREEN_OPEN | open_horse_window |
| 0x21 | HURT_ANIMATION | hurt_animation |
| 0x22 | INITIALIZE_BORDER | initialize_world_border |
| 0x23 | KEEP_ALIVE | keep_alive |
| 0x24 | LEVEL_CHUNK_WITH_LIGHT | map_chunk |
| 0x25 | LEVEL_EVENT | world_event |
| 0x26 | LEVEL_PARTICLES | world_particles |
| 0x27 | LIGHT_UPDATE | update_light |
| 0x28 | LOGIN | login |
| 0x29 | MAP_ITEM_DATA | map |
| 0x2A | MERCHANT_OFFERS | trade_list |
| 0x2B | MOVE_ENTITY_POS | rel_entity_move |
| 0x2C | MOVE_ENTITY_POS_ROT | entity_move_look |
| 0x2D | MOVE_ENTITY_ROT | entity_look |
| 0x2E | MOVE_VEHICLE | vehicle_move |
| 0x2F | OPEN_BOOK | open_book |
| 0x30 | OPEN_SCREEN | open_window |
| 0x31 | OPEN_SIGN_EDITOR | open_sign_entity |
| 0x32 | PING | ping |
| 0x33 | PLACE_GHOST_RECIPE | craft_recipe_response |
| 0x34 | PLAYER_ABILITIES | abilities |
| 0x35 | PLAYER_CHAT | player_chat |
| 0x36 | PLAYER_COMBAT_END | end_combat_event |
| 0x37 | PLAYER_COMBAT_ENTER | enter_combat_event |
| 0x38 | PLAYER_COMBAT_KILL | death_combat_event |
| 0x39 | PLAYER_INFO_REMOVE | player_remove |
| 0x3A | PLAYER_INFO_UPDATE | player_info |
| 0x3B | PLAYER_LOOK_AT | face_player |
| 0x3C | PLAYER_POSITION | position |
| 0x3D | RECIPE | unlock_recipes |
| 0x3E | REMOVE_ENTITIES | entity_destroy |
| 0x3F | REMOVE_MOB_EFFECT | remove_entity_effect |
| 0x40 | RESOURCE_PACK | resource_pack_send |
| 0x41 | RESPAWN | respawn |
| 0x42 | ROTATE_HEAD | entity_head_rotation |
| 0x43 | SECTION_BLOCKS_UPDATE | multi_block_change |
| 0x44 | SELECT_ADVANCEMENTS_TAB | select_advancement_tab |
| 0x45 | SERVER_DATA | server_data |
| 0x46 | SET_ACTION_BAR_TEXT | action_bar |
| 0x47 | SET_BORDER_CENTER | world_border_center |
| 0x48 | SET_BORDER_LERP_SIZE | world_border_lerp_size |
| 0x49 | SET_BORDER_SIZE | world_border_size |
| 0x4A | SET_BORDER_WARNING_DELAY | world_border_warning_delay |
| 0x4B | SET_BORDER_WARNING_DISTANCE | world_border_warning_reach |
| 0x4C | SET_CAMERA | camera |
| 0x4D | SET_CARRIED_ITEM | held_item_slot |
| 0x4E | SET_CHUNK_CACHE_CENTER | update_view_position |
| 0x4F | SET_CHUNK_CACHE_RADIUS | update_view_distance |
| 0x50 | SET_DEFAULT_SPAWN_POSITION | spawn_position |
| 0x51 | SET_DISPLAY_OBJECTIVE | scoreboard_display_objective |
| 0x52 | SET_ENTITY_DATA | entity_metadata |
| 0x53 | SET_ENTITY_LINK | attach_entity |
| 0x54 | SET_ENTITY_MOTION | entity_velocity |
| 0x55 | SET_EQUIPMENT | entity_equipment |
| 0x56 | SET_EXPERIENCE | experience |
| 0x57 | SET_HEALTH | update_health |
| 0x58 | SET_OBJECTIVE | scoreboard_objective |
| 0x59 | SET_PASSENGERS | set_passengers |
| 0x5A | SET_PLAYER_TEAM | teams |
| 0x5B | SET_SCORE | scoreboard_score |
| 0x5C | SET_SIMULATION_DISTANCE | simulation_distance |
| 0x5D | SET_SUBTITLE_TEXT | set_title_subtitle |
| 0x5E | SET_TIME | update_time |
| 0x5F | SET_TITLE_TEXT | set_title_text |
| 0x60 | SET_TITLES_ANIMATION | set_title_time |
| 0x61 | SOUND_ENTITY | entity_sound_effect |
| 0x62 | SOUND | sound_effect |
| 0x63 | STOP_SOUND | stop_sound |
| 0x64 | SYSTEM_CHAT | system_chat |
| 0x65 | TAB_LIST | playerlist_header |
| 0x66 | TAG_QUERY | nbt_query_response |
| 0x67 | TAKE_ITEM_ENTITY | collect |
| 0x68 | TELEPORT_ENTITY | entity_teleport |
| 0x69 | UPDATE_ADVANCEMENTS | advancements |
| 0x6A | UPDATE_ATTRIBUTES | entity_update_attributes |
| 0x6B | UPDATE_ENABLED_FEATURES | feature_flags |
| 0x6C | UPDATE_MOB_EFFECT | entity_effect |
| 0x6D | UPDATE_RECIPES | declare_recipes |
| 0x6E | UPDATE_TAGS | tags |

### serverbound (client → server), 0x00–0x32

| ID | ViaVersion name | minecraft-data name |
|----|-----------------|---------------------|
| 0x00 | ACCEPT_TELEPORTATION | teleport_confirm |
| 0x01 | BLOCK_ENTITY_TAG_QUERY | query_block_nbt |
| 0x02 | CHANGE_DIFFICULTY | set_difficulty |
| 0x03 | CHAT_ACK | message_acknowledgement |
| 0x04 | CHAT_COMMAND | chat_command |
| 0x05 | CHAT | chat_message |
| 0x06 | CHAT_SESSION_UPDATE | chat_session_update |
| 0x07 | CLIENT_COMMAND | client_command |
| 0x08 | CLIENT_INFORMATION | settings |
| 0x09 | COMMAND_SUGGESTION | tab_complete |
| 0x0A | CONTAINER_BUTTON_CLICK | enchant_item |
| 0x0B | CONTAINER_CLICK | window_click |
| 0x0C | CONTAINER_CLOSE | close_window |
| 0x0D | CUSTOM_PAYLOAD | custom_payload |
| 0x0E | EDIT_BOOK | edit_book |
| 0x0F | ENTITY_TAG_QUERY | query_entity_nbt |
| 0x10 | INTERACT | use_entity |
| 0x11 | JIGSAW_GENERATE | generate_structure |
| 0x12 | KEEP_ALIVE | keep_alive |
| 0x13 | LOCK_DIFFICULTY | lock_difficulty |
| 0x14 | MOVE_PLAYER_POS | position |
| 0x15 | MOVE_PLAYER_POS_ROT | position_look |
| 0x16 | MOVE_PLAYER_ROT | look |
| 0x17 | MOVE_PLAYER_STATUS_ONLY | flying |
| 0x18 | MOVE_VEHICLE | vehicle_move |
| 0x19 | PADDLE_BOAT | steer_boat |
| 0x1A | PICK_ITEM | pick_item |
| 0x1B | PLACE_RECIPE | craft_recipe_request |
| 0x1C | PLAYER_ABILITIES | abilities |
| 0x1D | PLAYER_ACTION | block_dig |
| 0x1E | PLAYER_COMMAND | entity_action |
| 0x1F | PLAYER_INPUT | steer_vehicle |
| 0x20 | PONG | pong |
| 0x21 | RECIPE_BOOK_CHANGE_SETTINGS | recipe_book |
| 0x22 | RECIPE_BOOK_SEEN_RECIPE | displayed_recipe |
| 0x23 | RENAME_ITEM | name_item |
| 0x24 | RESOURCE_PACK | resource_pack_receive |
| 0x25 | SEEN_ADVANCEMENTS | advancement_tab |
| 0x26 | SELECT_TRADE | select_trade |
| 0x27 | SET_BEACON | set_beacon_effect |
| 0x28 | SET_CARRIED_ITEM | held_item_slot |
| 0x29 | SET_COMMAND_BLOCK | update_command_block |
| 0x2A | SET_COMMAND_MINECART | update_command_block_minecart |
| 0x2B | SET_CREATIVE_MODE_SLOT | set_creative_slot |
| 0x2C | SET_JIGSAW_BLOCK | update_jigsaw_block |
| 0x2D | SET_STRUCTURE_BLOCK | update_structure_block |
| 0x2E | SIGN_UPDATE | update_sign |
| 0x2F | SWING | arm_animation |
| 0x30 | TELEPORT_TO_ENTITY | spectate |
| 0x31 | USE_ITEM_ON | block_place |
| 0x32 | USE_ITEM | use_item |

## Exact sources (provenance)

### Source 1 — ViaVersion (GPL-3.0, public)
Repo: `ViaVersion/ViaVersion`, commit `b7cd397228f539ad525ab74a173938035fe93322` (master, read 2026-12-26).

| File | blob SHA | Used for |
|------|----------|----------|
| `common/src/main/java/com/viaversion/viaversion/protocols/v1_19_3to1_19_4/packet/ClientboundPackets1_19_4.java` | `ce1b9f8e172b54567a81b20d4b041f09eed7f5dc` | clientbound Play packet IDs 0x00–0x6E |
| `common/src/main/java/com/viaversion/viaversion/protocols/v1_19_3to1_19_4/packet/ServerboundPackets1_19_4.java` | `b7db9b2c1d2b7ad3080fa3c896264aba445fe174` | serverbound Play packet IDs 0x00–0x32 |
| `api/src/main/java/com/viaversion/viaversion/api/protocol/version/ProtocolVersion.java` | `fbfb39e9a7f447d15ae793de304ef4c9259731aa` | protocol numbers: 1.19.4=762, 1.20-1.20.1=763 |
| `common/src/main/java/com/viaversion/viaversion/protocols/v1_20to1_20_2/Protocol1_20To1_20_2.java` | `386e9d09d9610e5730c4aa878634d8f3c7c953b4` | 1.20/1.20.1 built on the same packet enums as 1.19.4 |

### Source 2 — minecraft-data (public, CC0-like data repo)
Repo: `PrismarineJS/minecraft-data`, commit `0472b895985a7be903a86dfd8ce814c1edb8d8d2` (master, read 2026-12-26).

| File | Used for |
|------|----------|
| `data/pc/1.19.4/protocol.json` | Play toClient/toServer packet mapper (cross-check of IDs + names) |
| `data/pc/1.20/protocol.json` | Play packet mapper; ID set identical to 1.19.4 (identity-mapping proof) |
| `data/pc/1.20.1/version.json` | protocol 763, majorVersion 1.20 (1.20.1 has no separate protocol.json) |

### Cross-check result
- clientbound: 111 IDs in both sources, identical ID set, 0 name-by-ID mismatches after convention normalization.
- serverbound: 51 IDs in both sources, identical ID set, 0 name-by-ID mismatches after convention normalization.
- 1.19.4 vs 1.20 (minecraft-data): identical ID sets in both directions → 1.20.1 (sharing 1.20's protocol) has the same IDs.

## Artifacts

- `docs/arena-team/inbox/A19/T-0008-A19-result.md` — this document (on the agent's Arena branch).
- `T-0008-A19.patch` — adds two test-only files to a clean 9ef119ab tree:
  - `crates/horizon-protocol/tests/play_packet_ids_1_19_4_1_20_1.json` — the machine-readable table + provenance.
  - `tools/verify_play_packet_ids_1_19_4_1_20_1.py` — the data-only verifier.
- The actual source tree with the applied files lives only in the temporary copy `/tmp/a19/wt` (a `git worktree` of 9ef119ab). The branch carries the result doc and the patch, not the applied sources.

## Verification (actual, not invented)

Command (in the temporary copy, base 9ef119ab):
```
python3 tools/verify_play_packet_ids_1_19_4_1_20_1.py \
  --fixture crates/horizon-protocol/tests/play_packet_ids_1_19_4_1_20_1.json \
  --via-cb /tmp/a19/ClientboundPackets1_19_4.java \
  --via-sb /tmp/a19/ServerboundPackets1_19_4.java \
  --mcdata /tmp/a19/mcdata_1.19.4_protocol.json \
  --mcdata-120 /tmp/a19/mcdata_1.20_protocol.json
```
Output: `OK clientbound=111 serverbound=51 (1.19.4=762, 1.20.1=763, identity mapping; cross-checked: viaversion+minecraft-data, identity-vs-1.20)`, exit code 0.

Internal-only run (no source paths) also passes: `OK ... cross-checked: internal only`, exit 0.

The verifier checks: counts (111/51), contiguous IDs 0..N-1, both name sources present, protocol numbers 762/763,
per-ID agreement with ViaVersion enums, per-ID agreement with minecraft-data, and the identity mapping
(1.20 Play IDs == fixture IDs).

## What this is not

- Not an active version: no `ServerVersion` variant, no UI, no wiring into the live protocol path.
- Not a runtime/network test: no real server, no external game server, no auth. Pure data cross-check.
- Not a Rust unit test: the sandbox has no cargo/rustc, so the verifier is a Python data check. The fixture
  is plain JSON that a future Rust test can consume without recomputation.
- Not a claim about Preview41 or T6/T7.
