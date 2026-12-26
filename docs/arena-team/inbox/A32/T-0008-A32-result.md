# T-0008 — A32 — 1.16.5: block/item/biome data mapping with provenance (test-only fixtures)

## START

- ID **A32**, задача **T-0008-A32** («1.16.5: block/item/biome data mapping with provenance»).
- База чтения: публичная `9ef119ab186bf094f4e661768e569f784aabb565` (ветка `preview-quarry-java-versions`, «Preview 39: translate legacy visual registries for Java server compatibility») и манифест [T-0005-R5-A11](https://github.com/abaundorune-tech/starling/blob/arena/848a87c7-starling/docs/arena-team/inbox/A11/T-0005-R5-A11-result.md) (blob `d22f68ace2ca8e92d05219d02344b88babdc6fca`). T6/T7 не закончены — от них ничего не зависело и не предполагалось.
- Все работы — в отдельной временной копии базы (`/tmp/sbase`, checkout `9ef119ab`). Исходные файлы в своей ветке не менялись; изменения кода/UI/`ServerVersion` отсутствуют; частный Preview41 не затрагивался; PR/APK не создавались; внешние игровые серверы, auth/античит, квоты, пароли/токены — не использовались.

## COMMANDS (ключевые, воспроизводимые)

```sh
# база чтения
git fetch origin 9ef119ab186bf094f4e661768e569f784aabb565
git clone --no-hardlinks /home/user/starling /tmp/sbase && git -C /tmp/sbase checkout 9ef119ab186bf094f4e661768e569f784aabb565

# источник №1 (числовые данные, редистрибутируется): PrismarineJS/minecraft-data, MIT
git clone --depth 1 --filter=blob:none --sparse https://github.com/PrismarineJS/minecraft-data /tmp/mcdata
#   HEAD = 0472b895985a7be903a86dfd8ce814c1edb8d8d2 (2026-12-17T18:50:37Z)
#   sparse: data/pc/1.16.2, data/pc/1.16.5, data/pc/1.16, data/pc/1.17

# источник №2 (официальные реестры, только перекрёстная проверка, НЕ редистрибутируется)
git clone --depth 1 -b registries --filter=blob:none --sparse https://github.com/misode/mcmeta /tmp/mcmeta
git -C /tmp/mcmeta fetch --unshallow --filter=blob:none origin registries
git -C /tmp/mcmeta checkout 02d5e1ff6f7506bb66200f52935b13cca9adcf29   # "Update registries for 1.16.5", 2021-01-14
git -C /tmp/mcmeta show 2d6cd9fb4bbe5d6cd0f22f9309c9c6eb1fd9b282:block/data.json > /tmp/blocks_1162_names.json
#  (аналогично item/, worldgen/biome/ для 1.16.2)

# генерация fixtures (в отдельной копии базы)
python3 gen.py /tmp/sbase/crates/horizon-protocol/tests/fixtures/java_1_16_5

# валидация
python3 validate.py                                     # структурная самосогласованность
python3 validate.py --check-source /tmp/mcdata          # полная сверка каждого значения с источником

# патч и проверка применения на чистой базе
git -C /tmp/sbase add -N crates/horizon-protocol/tests/fixtures/java_1_16_5
git -C /tmp/sbase diff > T-0008-A32.patch
git -C /tmp/sbase archive 9ef119ab186bf094f4e661768e569f784aabb565 | tar -x -C verify
cd verify && git init -q . && git apply --check ../T-0008-A32.patch && git apply ../T-0008-A32.patch
python3 crates/horizon-protocol/tests/fixtures/java_1_16_5/validate.py --check-source /tmp/mcdata
```

## RESULT

**Артефакт:** [T-0008-A32.patch](T-0008-A32.patch) — 6 новых файлов, +19 320 строк, только добавления (статус `A`), без правки существующих исходников.

| # | Файл (новый) | sha256 | байт |
|---|---|---|---|
| 1 | `crates/horizon-protocol/tests/fixtures/java_1_16_5/README.md` | `5d3610d5b0eecfdda90a31708a216f29eacc14d58d72caf8cac44bb90283cab4` | 4 097 |
| 2 | `…/java_1_16_5/blocks_1_16_5.json` | `bc19a354712da64fa28bcd75076e907566f88eca10140dbb2d4b3a8528c4e3b6` | 233 080 |
| 3 | `…/java_1_16_5/items_1_16_5.json` | `1cf2cccea9b44d39a31dbc07b04c79276fb6aa1e21cef11ac1f52ebc6a74b1a3` | 50 023 |
| 4 | `…/java_1_16_5/biomes_1_16_5.json` | `8f83a68ee53067a6c1ef94f4a610369281aef318a6d94215fadba89e58896622` | 4 441 |
| 5 | `…/java_1_16_5/provenance.json` | `98a4d055196674246fb1d60b37dd92173f6d3601d0b9b590ca0456fa06d8d23d` | 6 421 |
| 6 | `…/java_1_16_5/validate.py` | `256ddaa4ab390205c9ff21f35c89a646a6f8c1d952f27494ad3fe9852041d197` | 9 106 |

- Патч: sha256 `25e1c7ce6fb3abc4fe31b36c69f389ab5c7be107b2c9549c740bed6286eb0a36`, 328 272 байт, git blob `02a5771c9b7fa0c357fbd295dd999ccdc0c9af17`.
- Содержание данных: **блоки** — 763 записи (реестровые id 0..762), глобальная палитра состояний `min_state_id`/`num_states`/`default_state_id` (кумулятивно 0..17111) и свойства состояний (тип, число значений, перечисления `values[]`); **предметы** — 976 записей реестра (`air` = 0, обычные предметы непрерывно 1..975); **биомы** — 79 зарегистрированных имён с протокольными id (несплошное пространство 0..173, как в 1.16.x; реестр `minecraft:worldgen/biome` — динамический, сервер передаёт содержимое в Join Game).
- Provenance (`provenance.json`): два источника с точными коммитами, sha256 всех исходных файлов, лицензией, датой получения и методом выгрузки; 14 проверок генерации записаны в файл.
- Патч **не подключает** 1.16.5 к `ServerVersion`/UI/активным версиям и ничего не включает в рантайм — только test-only данные в `tests/fixtures/`.

## CHECK (реальные доказательства)

Источники:

| Роль | Репозиторий | Коммит | Лицензия |
|---|---|---|---|
| Основной (значения редистрибутируются) | `PrismarineJS/minecraft-data` | `0472b895985a7be903a86dfd8ce814c1edb8d8d2` | MIT (README §License); `dataPaths.json` направляет 1.16.5 blocks/items/biomes → `pc/1.16.2` |
| Перекрёстная проверка (не редистрибутируется) | `misode/mcmeta`, ветка `registries` | `02d5e1ff6f7506bb66200f52935b13cca9adcf29` («Update registries for 1.16.5», 2021-01-14); для инвариантности — `2d6cd9fb4bbe5d6cd0f22f9309c9c6eb1fd9b282` (1.16.2) | лицензии нет — данные используются read-only, в fixtures не копируются |

Результаты проверок (все выполнены фактически, вывод в `provenance.json → verification`; полный прогон валидатора в применённом дереве: 40 OK структурно + 56 OK в режиме сверки с источником):

| Проверка | Результат |
|---|---|
| Официальные имена блоков 1.16.5 (mcmeta, 763) == множество имён fixtures | PASS |
| Официальные имена предметов 1.16.5 (mcmeta, 976, вкл. `air`) == fixtures (975 + `air`) | PASS |
| Официальные имена биомов 1.16.5 (mcmeta `worldgen/biome`, 79) == fixtures | PASS |
| Реестры 1.16.2 ≡ 1.16.5: block/item/worldgen-biome именные списки идентичны бит-в-бит → id 1.16.2 действительны для 1.16.5 | PASS |
| Официальная запись версии: 1.16.5, protocol **754**, data_version **2586**, pack 6/6, release 2021-01-14T16:05:32Z, sha1 клиента `fba9f783…` (записан mcmeta) | PASS |
| Block ids непрерывны 0..762; item ids непрерывны 1..975; `air` = единственный свободный слот 0 (дедукция 976 = 975+1, множество имён совпадает) | PASS |
| Состояния: диапазоны кумулятивны от 0 (`air`=0 … `quartz_bricks` до 17111); для всех 763 блоков `num_states == произведение кардинальностей свойств`; `default_state_id` в диапазоне | PASS |
| `validate.py --check-source` на свежем checkout minecraft-data: sha256 источников совпадают с provenance, каждое значение fixtures == источнику | PASS (56 OK) |
| `git apply --check` + `git apply` патча на чистый архив `9ef119ab` | PASS; валидатор в применённом дереве — оба режима exit 0; дерево идентично сгенерированному |

## Ограничения и блокеры (честно)

1. **Rust-тест не включён в патч**: в песочнице нет cargo/rustc, скомпилировать/прогнать тест невозможно; по правилу «никаких непроверенных тестов» в патч вошли только данные + Python-валидатор (прогнан). В `README.md` зафиксирован конкретный план Rust-интеграционного теста (структуры, инварианты, команда `cargo test -p horizon-protocol --test java_1_16_5_registry`, критерии приёмки; `serde_json` уже зависимость `horizon-protocol`).
2. Прямой дамп Mojang (piston-data) недоступен из песочницы → числовые id взяты из minecraft-data (MIT); смягчения: бит-в-бит совпадение имён с официальным дампом data generator, инвариантность 1.16.2≡1.16.5, арифметические инварианты, режим `--check-source` для переверки по свежему checkout.
3. Сторонние wiki-якоря (архив wiki.vg, minecraft.wiki) недоступны из песочницы (fetch заблокирован) — не сверены.
4. mcmeta не имеет файла лицензии → его данные **не** редистрибутируются (только сверка имён/версий read-only).
5. Компиляция, APK, реальные серверы, auth/античит, квоты — не затрагивались. `ServerVersion`, UI, активные версии, Preview41 — не менялись.

## NEXT

- Жду указания диспетчера. По отдельному заданию возможно: (а) применение патча на стенде и реализация Rust-теста по плану из README; (b) расширение среза 1.16.5 по смежным задачам A31/A33/A34 — без дублирования их областей.
