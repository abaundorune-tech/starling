# T-0008-A23 — 1.19.4: инвентарь, открытие контейнеров, штатный item/NBT layout, fixtures

## Статус

```text
agent: A23
task: T-0008
state: done
summary: Конкретные data/test-only fixtures для 1.19.4: packet IDs инвентаря/контейнеров, field layouts, штатный item/NBT layout, enums. Все данные кросс-верифицированы двумя независимыми публичными источниками.
tests: python3 -m unittest tests.test_protocol_1_19_4_inventory — 10/10 OK (в отдельной временной копии)
blocker: нет
next: Фикстуры готовы к независимой проверке диспетчером; активная поддержка 1.19.4 не добавлялась.
```

## Что сделано

В области A23 (1.19.4: инвентарь, открытие контейнеров, штатный item/NBT layout) произведена
подготовка строго проверяемых **data/test-only fixtures** без изменения активного протокола
(26.3 / protocol 777), без изменения UI, без отката частного Preview41. Не добавлялась активная
поддержка 1.19.4 в ServerVersion.

### Артефакты (на собственной Arena-ветке `arena/4b82ca8b-starling`)

| Файл | Содержание |
| --- | --- |
| `docs/arena-team/inbox/A23/T-0008-A23-result.md` | Этот отчёт |
| `docs/arena-team/inbox/A23/T-0008-A23.patch` | Патч: data-fixture + test-only валидатор |

Исходники фикстур живут **только в отдельной временной копии** (git worktree из `65af189`);
на ветке публикуется только result-документ и патч.

### Патч содержит

1. `tests/fixtures/protocol_1_19_4_inventory.json` — data-only фикстура:
   - `meta`: версия 1.19.4, protocol **762**, data version **3337**, список источников с provenance.
   - `item_stack`: штатный item/NBT layout до 1.20.5 — `present(bool) + item_id(varint) + item_count(i8) + nbt_data(optional_nbt)`, network NBT compound, без data components на проводе.
   - `container_types`: 25 значений enum контейнеров (GENERIC_9X1..9X6, GENERIC_3X3, ANVIL, BEACON, BLAST_FURNACE, BREWING_STAND, CRAFTING, ENCHANTMENT, FURNACE, GRINDSTONE, HOPPER, LECTERN, LOOM, MERCHANT, SHULKER_BOX, LEGACY_SMITHING, SMITHING, SMOKER, CARTOGRAPHY, STONECUTTER).
   - `container_action_types`: 7 значений (CLICK_ITEM, SHIFT_CLICK_ITEM, MOVE_TO_HOTBAR_SLOT, CREATIVE_GRAB_MAX_STACK, DROP_ITEM, SPREAD_ITEM, FILL_STACK).
   - `interact_actions`: INTERACT, ATTACK, INTERACT_AT.
   - `packets`: clientbound и serverbound Play-пакеты инвентаря/контейнеров с точными ID и field layouts.

2. `tests/test_protocol_1_19_4_inventory.py` — test-only валидатор (Python, unittest),
   проверяющий фикстуру: уникальность и диапазон ID, порядок layout, enumы, item stack layout,
   наличие источников. Не трогает активный протокол.

### Ключевые packet IDs (1.19.4, Play)

Clientbound:

| ID | Packet | Layout (порядок полей) |
| --- | --- | --- |
| 0x11 | container_close | container_id: u8 |
| 0x12 | container_set_content | container_id: u8, state_id: varint, size: varint, items: array<slot>, carried_item: slot |
| 0x13 | container_set_data | container_id: u8, property: i16, value: i16 |
| 0x14 | container_set_slot | container_id: u8, state_id: varint, slot: i16, item: slot |
| 0x20 | horse_screen_open | container_id: u8, number_of_slots: varint, entity_id: i32 |
| 0x2A | merchant_offers | container_id: varint, trades: array<villager_trade> |
| 0x2F | open_book | hand: varint |
| 0x30 | open_screen | container_id: varint, container_type: varint (enum), title: component |
| 0x31 | open_sign_editor | position: position |

Serverbound:

| ID | Packet | Layout (порядок полей) |
| --- | --- | --- |
| 0x0A | container_button_click | container_id: i8, button_id: i8 |
| 0x0B | container_click | container_id: i8, state_id: varint, slot: i16, button: i8, mode: varint (enum), changed_slots: array<pair>, carried_item: slot |
| 0x0C | container_close | container_id: i8 |
| 0x10 | interact | entity_id: varint, action: varint (enum), [target_x/y/z: f32 если INTERACT_AT], [hand: varint], is_sneaking: bool |
| 0x1A | pick_item | slot: varint |
| 0x1B | place_recipe | container_id: i8, recipe_id: string, make_all: bool |
| 0x23 | rename_item | name: string |
| 0x26 | select_trade | slot: varint |
| 0x27 | set_beacon | primary_effect: optional<varint>, secondary_effect: optional<varint> |
| 0x28 | set_carried_item | slot: varint |
| 0x2B | set_creative_mode_slot | slot: i16, clicked_item: slot |
| 0x31 | use_item_on | hand: varint, position: position, face: varint, cursor_x/y/z: f32, inside_block: bool, sequence: varint |
| 0x32 | use_item | hand: varint, sequence: varint |

### Процесс открытия контейнера (ordinary flow)

Клиент отправляет `interact` (0x10, action=INTERACT) или `use_item_on` (0x31) на блок/объект;
сервер отвечает `open_screen` (0x30) с container_type (enum) и title (component). Далее обмен
`container_set_content` (0x12) / `container_set_slot` (0x14) / `container_set_data` (0x13);
закрытие — `container_close` (0x11 clientbound, 0x0C serverbound). Клиентские действия в
контейнере — `container_click` (0x0B) и `container_button_click` (0x0A).

## Проверки

### Тесты

`python3 -m unittest tests.test_protocol_1_19_4_inventory -v` в отдельной временной копии:
**10/10 OK** (`Ran 10 tests ... OK`). Тест — test-only валидатор фикстуры, сеть, активный
сервер и активный протокол не затрагивались.

### Кросс-верификация источников

Все packet IDs и field layouts кросс-верифицированы **двумя независимыми публичными источниками**:

1. **ViaVersion** (GPL-3.0, `ViaVersion/ViaVersion` master):
   - `ProtocolVersion.java`: `v1_19_4 = register(762, "1.19.4")`.
   - `ClientboundPackets1_19_4.java` / `ServerboundPackets1_19_4.java`: все ID выше совпадают.
   - `ItemType1_13_2.java`: item stack = `bool present + VarInt id + Byte count + CompoundTag`.
   - `ItemPacketRewriter1_19_4` / `ItemPacketRewriter1_20` используют `Types.ITEM1_13_2` для 1.19.4.

2. **MCProtocolLib** (MIT, `GeyserMC/MCProtocolLib` tag `1.19.4-1`):
   - `MinecraftCodec.java`: PLAY registry совпадает с каждым ID выше (0x11..0x31 clientbound, 0x0A..0x32 serverbound).
   - Packet-классы дают точные field layouts (`ClientboundOpenScreenPacket`, `ClientboundContainerSetContentPacket`,
     `ClientboundContainerSetSlotPacket`, `ClientboundContainerSetDataPacket`, `ClientboundContainerClosePacket`,
     `ServerboundContainerClickPacket`, `ServerboundContainerButtonClickPacket`, `ServerboundContainerClosePacket`,
     `ServerboundSetCreativeModeSlotPacket`, `ServerboundRenameItemPacket`, `ServerboundInteractPacket`,
     `ServerboundUseItemOnPacket`, `ServerboundUseItemPacket`, `ClientboundMerchantOffersPacket`,
     `ClientboundOpenBookPacket`, `ClientboundHorseScreenOpenPacket`, `ClientboundOpenSignEditorPacket`).
   - `MinecraftCodecHelper.readItemStack`: `bool present → VarInt item → Byte count → CompoundTag`.
   - `ContainerType.java` (25 значений), `ContainerActionType.java` (7 значений), `InteractAction.java` (3 значения).

3. **minecraft-data** (MIT, `PrismarineJS/minecraft-data` `data/pc/1.19.4`):
   - `version.json`: protocol 762.
   - `proto.yml`: тип `slot` = `present(bool) + itemId(varint) + itemCount(i8) + nbtData(optionalNbt)`;
     `packet_window_click` = windowId u8, stateId varint, slot i16, mouseButton i8, mode varint, changedSlots, cursorItem slot.
   - `protocol.json`: определение типа `slot` совпадает.

4. **Minecraft Wiki** (CC-BY-SA): 1.19.4 — protocol 762, data version 3337.

### Ограничения и честные границы

- Это **data/test-only фикстуры и документированная карта**, не активная реализация. Активная
  поддержка 1.19.4 в ServerVersion/UI **не добавлялась**; частный Preview41 не откатывался.
- Не запускались реальные серверы/клиенты 1.19.4, не было сети. Все факты — из публичных
  источников с provenance, без непроверенных packet IDs.
- Не выполнялось сравнение с 1.20.1 (это область A19/A21); фикстура охватывает только 1.19.4.
- Тонкости enum container types между релизами (например, смена SMITHING/LEGACY_SMITHING)
  зафиксированы как есть в 1.19.4 по публичным источникам.

## Итог

Подготовлены конкретные, проверяемые data/test-only fixtures для 1.19.4 инвентаря, открытия
контейнеров и штатного item/NBT layout со точным provenance. 10/10 test-only тестов пройдены.
Блокеров нет. Ожидаю проверку диспетчером и дальнейшие команды.
