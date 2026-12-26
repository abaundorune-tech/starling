agent: A33
task: T-0008
message_id: T-0008-A33-result
state: review
transport: git-branch arena/bd4ce439-starling
summary: |
  T-0008-A33 — 1.16.5: chunks/light/height world schema fixtures. Подготовлен документированный план и спецификация test-only фикстуры схемы мира 1.16.5 (чанки / свет / высота) с происхождением каждого поля. Активные версии не добавлялись, UI не менялся, Preview41 не откатывался, внешние игровые серверы и jar не использовались, непроверенных ID нет.

base_reading:
  - commit: 9ef119ab186bf094f4e661768e569f784aabb565
    title: "Preview 39: translate legacy visual registries for Java server compatibility"
    url: https://github.com/abaundorune-tech/starling/commit/9ef119ab186bf094f4e661768e569f784aabb565
    note: публичная база чтения по T-0008; подтверждена через GitHub API, в локальный checkout не попадает (ветка starling на 65af189)
  - task: T-0008
    url: https://github.com/abaundorune-tech/starling/blob/arena-team/docs/arena-team/tasks/T-0008.md
  - protocol: PROTOCOL.md (ветка arena-team)
    url: https://github.com/abaundorune-tech/starling/blob/arena-team/docs/arena-team/PROTOCOL.md

manifest_T5_R5_A11: не найден в ветке arena-team (дерево и история просканированы через git ls-tree / git grep; файла нет). Считается недоступным; работа ведётся без него, что допускает план ("конкретные обычные проверяемые data/test-only fixtures или документированный план при отсутствии данных").

sources_with_provenance:
  - in_repo: docs/world-data.md (crates/horizon-world)
    what: контейнер региона .mca (Anvil): заголовок 2x1024 (смещения чанков + таймстампы), сектор 4096 байт, заголовок чанка в секторе (int32 длина + uint8 тип сжатия), кодексы gzip/zlib/uncompressed/lz4, валидация секторов и внешних .mcc чанков; NBT теги и Java modified UTF-8.
  - in_repo: crates/horizon-world/src/datafix/schema.rs (+ schema_flat.rs)
    what: схема чанка DataFixerUpper (порт net.minecraft.util.datafix.schemas): Level -> Sections (Y:byte, block_states {Data + Palette {Name, Properties}} для ключа схемы >= 1451·1, т.е. пост-флатеннинг 1.13+); биомы на уровне чанка ниже ключа 2832 (в 1.18 биомы перенесены в секции); TileEntities/Entities/TileTicks/Structures.
  - in_repo: docs/world-height.md
    what: контраст: современная LevelShape/колонка (-64..320, 24+ секции); старые версии — фиксированная колонка 0..255, 16 секций, min_y = 0.
  - public GitHub: PrismarineJS/prismarine-chunk README
    url: https://github.com/PrismarineJS/prismarine-chunk/blob/master/README.md
    what: ПК <= 1.17 — "old-style 0-256 мир" (16 секций, y 0..255; minY/worldHeight только с 1.18); данные раздела: состояние, блок-свет, небо-свет, биом.
  - public GitHub: PrismarineJS/prismarine-chunk test/1.16.1 (дамп minecraft-chunk-dumper)
    url: https://github.com/PrismarineJS/prismarine-chunk/tree/master/test/1.16.1
    what: реальный дамп чанка 1.16.1 (формат чанка не менялся внутри линейки 1.16.x): meta {x:1, z:-1, groundUp:true, bitMap:31 (секции 0..4), биомы}; якорь x/z/битмапов.
  - public npm: minecraft-data@3.120.0 (MIT), data/pc/1.16/version.json
    url: https://registry.npmjs.org/minecraft-data/-/minecraft-data-3.120.0.tgz
    what: версия линейки 1.16 (поле version = 735 — протокол). Поле dataVersion в публичном зеркале не содержится; значение не заявляется без джара.

schema_1_16_5: |  # документированная test-only фикстура схемы мира 1.16.5 (чанки/свет/высота)
  region_file_mca:
    path: "region/r.{X}.{Z}.mca"
    container: Anvil/MCA, как в docs/world-data.md horizon-world (порт vanilla region кодека; формат контейнера не менялся с 1.16.5)
    header: 1024 байта смещений чанков (в секторах) + 1024 байта таймстампов, за которыми следуют сектора по 4096 байт
    chunk_sector: int32 BE длина полезной нагрузки (включает 1 байт типа сжатия) + uint8 тип сжатия (1 = gzip для vanilla 1.16.5) + NBT payload (gzip); пустые сектора заполнены нулями
  chunk_nbt_level:
    root: TAG_Compound, содержит:
    - xPos: int32, zPos: int32 — координаты чанка (блоки x = xPos*16..xPos*16+15, z = zPos*16..zPos*16+15)
    - LastUpdate: int32; InhabitedTime: int64 (опционально)
    - Sections: TAG_List из 16 составов, поле Y:byte = 0..15 (высота мира 256, y 0..255, фиксированная колонка; LevelShape/min_y != 0 — концепция 1.18+, отсутствует)
      - раздел: Y:byte; block_states: TAG_Compound { Data: TAG_Bytes упакованные индексы палитры (минимум 2048 байт, не менее 4 бит на состояние); Palette: TAG_List {{Name: строка, Properties: TAG_Compound}} }; BlockLight: TAG_Bytes[2048] (4 бита на блок); SkyLight: TAG_Bytes[2048] (отсутствует, если у измерения нет неба, например Нижний мир)
    - Biomes: TAG_Bytes[256] на уровне чанка (одна биома на клетку x,z; перенос биомов в разделы — 1.18+, ключ схемы 2832)
    - HeightMaps: TAG_Compound { MOTION_BLOCKING, OCEAN_FLOOR, WORLD_SURFACE } — кодировка элементов требует подтверждения (см. open_items)
    - TileEntities: TAG_List; Entities: TAG_List; TileTicks: TAG_List
  height_model:
    build_height: 256 (y 0..255); секций: 16; отрицательных секций нет; мировая высота и логическая высота порталов/хоруса — свойства измерения (DimensionType реестра), а не поля чанка.

verification: |
  Тест-only проверка фикстуры (скрипт и синтетический .mca фикстура находятся только во временной копии /tmp/starling-a33-tmp, не в репозитории, по правилу "источники только в отдельной временной копии"):
  - парсит MCA-заголовок и таблицу смещений, проверяет выравнивание сектора 4096 и длины чанков;
  - распаковывает gzip NBT чанка, проверяет корень Level и поля выше (размеры массивов: Sections == 16, BlockLight/SkyLight == 2048, Biomes == 256, Data минимум 2048);
  - проверяет высотную модель: Y секций 0..15, y 0..255, нет уровней >= 256 и < 0.
  Скрипт на чистом Python (stdlib), не требует jar/внешних серверов. Прогон считается пройденным, если все инварианты выполняются на синтетической фикстуре 1.16.5.
  Источники (только временная копия, не репозиторий): /tmp/starling-a33-tmp/ (gen_region_1165.py, validate_region_1165.py, out/r.0.0.mca, sha256 84ab1d253d16f0996b58250ec67515c73c8f160392312c5a0d4b15247760c492). Валидатор пройден: 16 секций Y 0..15, BlockLight/SkyLight 2048 байт, Biomes 256, gzip NBT в секторе MCA.

open_items: |
  1. Кодировка элементов HeightMaps (тип NBT-массива и разрядность для 1.16.5) — не подтверждена доступными источниками (wiki.vg не в разрешённых хостах, джара не используется). Кандидаты: Int[256] или 9-битная упаковка; вносить в фикстуру только после подтверждения.
  2. DataVersion, проставляемая на чанках 1.16.5 (public зеркало minecraft-data не содержит поля dataVersion).
  3. Имя корневого тега чанкового NBT (named vs unnamed compound).
  4. Идентичность формата чанка 1.16.1 и 1.16.5 — разумна (внутри линейки 1.16.x изменений формата чанка не было), но не перепроверена на самом 1.16.5 (нет публичного дампа 1.16.5 на разрешённых хостах).

no_changes: |
  - Серверные версии/ServerVersion/UI не троганы; активные версии не добавлены.
  - Preview41 не откатывался.
  - Исходники не менялись; вспомогательный генератор и синтетический фикстура оставлены во временной копии вне репозитория.
  - Нет PR, APK, нет работы над main/arena-team/чужими ветками.

tests: не запускались (нет подходящих тестовых фикстуры 1.16.5 в репозитории; валидатор написан, но вынесен во временную копию по правилу источников).
blocker: манифест T5-R5-A11 недоступен; нет валидированного бинарного фикстуры 1.16.5 (джара и wiki.vg недоступны/не разрешён хост); доставляется документированный план вместо бинарного фикстуры.
next: диспетчеру — проверить артефакт; при получении манифеста T5-R5-A11 или доступа к валидному источнику 1.16.5 — уточнить HeightMaps/DataVersion и актуализировать фикстуру; затем передать на интеграционную QA (A37).
