# T-0010-L02-P4 — A14 — результат

## START
Задача из `T-0010.md` (секция `T-0010-L02-P4`, read-only): найти точные функции и типы Rust, которые получают registry codec в JoinGame (763) и в Configuration (764); описать жизненный цикл динамической карты, сброс и безопасную передачу; сравнить точную нативную базу `9ef119ab` и P3; дать машинно-читаемый якорь с blob SHA файлов. Без изменений runtime, без допущений о числовых biome ID, без auth, без публикации исходников. Тестовый отчёт.

Запись очереди `T-0010-L02-P4`: состояние `assigned`, `patch: null`, поэтому патч не создавался. Результат записан в inbox A14.

Итог: в нативной базе **нет пути 763 вообще** (`ServerVersion` начинается с `V1_20_2`). Путь 764 через Configuration `REGISTRY_DATA` реализован и связан с картой имён. Путь registry codec в Play Join Game для ≤1.20.3 не разбирает кодек: Join Game читает только имя типа измерения и ищет его в карте, которая заполняется только Configuration. Для 763 нужен новый путь, описанный ниже. Ни одна часть не активирована.

## COMMANDS
Чтение очереди и задания через `gh api ... ?ref=arena-team` (raw). Нативная база: `git archive 9ef119ab186bf094f4e661768e569f784aabb565` во временную папку (tree `50d8fce7…`, совпадает с деревом коммита базы). Blob SHA: `git ls-tree` в базовом коммите.

Точки поиска (grep по Rust-крейтам, без сборки):
```
registry codec / dimensionCodec / registry_data / RegistryData / next_incoming / legacy_registries / read_named / read_network / ServerVersion
```
Проверка якоря (выполнено):
```
python3 check_anchors_p4.py <base_dir> anchors.json <P3 fixture>   # exit 0, RESULT: PASS (37 проверок)
mutation: неверный blob для A01 -> exit 1, FAIL A01
```
Сравнение с P3: коммит `a8a8ea81`, фикстура `registry_dynamic_p3.json` (sha256 `bcaed369…`).

Не выполнялось: `cargo build`/тесты Rust, запуск сервера, вход клиента, сеть за пределами allowlist, изменение исходников.

## RESULT

### 1. Точные места в нативной базе (`9ef119ab`)
Все строки и blob SHA — в JSON-якоре ниже (30 записей, проверены скриптом).

**Configuration, 764 (`registry_data`):**
- `translate.rs:97` (A05): на `(Configuration, REGISTRY_DATA)` при `≤1.20.3` тело читается `r.nbt()` (сетевой NBT **без имени корня**) и разбивается `legacy::split_registry_data` (A01) на `RegistryData` по реестрам. Нарушение порядка ID или непрерывности отклоняется (A04).
- `translate.rs:101` (A06): сбрасывается только кэш предметов. Карта реестров **не сбрасывается**.
- `translate.rs:104` (A07): `legacy::remember` (A02) записывает каждый реестр в карту сессии. Затем первый пакет возвращается, остальные уходят в очередь `incoming` (A17).

**Play Join Game (763 нет, ≤1.20.3 есть частично):**
- `translate.rs:700` (A08) `spawn_info`: для ≤1.20.3 имя типа измерения ищется по карте `minecraft:dimension_type` (`ids.rs:272`, A20). Отсутствие имени: жёсткая ошибка (`translate.rs:704`, A09). Кодек в Join Game 1.20.2 не разбирается.

**Нативная карта:**
- `session.rs:55` (A10) — поле на сессию, одно на подключение (`session.rs:80–90`, `connection.rs:339`, `Session::new`).
- `session.rs:85` (A11) — начальное значение `legacy::registries(version)` (A03). Это **статические таблицы** `v1_20_2_ids as before` (импорт `legacy.rs:3`) и `v1_20_3_ids as old`. Биомов и `dimension_type` в них нет.
- Перед каждым вызовом `clientbound`/`serverbound` карта ставится как thread-local снимок (`session.rs:130`, A12; `ids.rs:240`, A18; RAII-восстановление `ids.rs:261`, A19).

**Фазы чтения и записи:**
- `session.rs:157` (A13): `LOGIN_FINISHED` переводит чтение в Configuration **для всех версий**, без гейта по версии.
- `session.rs:163` (A14): `START_CONFIGURATION` (повторная конфигурация) сбрасывает только флаг безопасного чата. Карта не сбрасывается.
- `session.rs:222` (A16): клиентский `LOGIN_ACKNOWLEDGED` переводит запись в Configuration (только 764).

**Передача пакетов (handoff):**
- `connection.rs:442` (A28): `recv` сначала вычерпывает `next_incoming()`, затем читает следующий кадр. Порядок сохраняется.
- `session.rs:178` (A15): при ошибке трансляции пакет **пропускается без изменений** с предупреждением (`log::warn`). Это тихий откат.

**Биомы (764):**
- `biomes.rs:19` (A21): перенумерация биомов есть только для 26.2 (`removed()`), для 764 `BiomeMap` не строится, числовые ID пропускаются как есть (закреплённая нумерация, без проверки).
- `biomes.rs:41` (A22): `BiomeMap.down` возвращает ID без изменений, если он вне диапазона.
- `biomes.rs:122` (A23): если заменяющий биом отсутствует, подставляется `0` (тихий fallback).

**NBT-чтение:**
- Протокольный путь: `Reader::nbt` (`buf.rs:285`, A24) → `read_network` (`nbt.rs:835`, A26), **без имени корня**. Это соответствует 764 `anonymousNbt`.
- `read_named` (`nbt.rs:743`, A25) существует, но **не используется на сетевом пути протокола** (только файлы и сервера). Для 763 `nbt` (named) понадобится подключить его или новый ридер. Правило имени корня в pinned-источниках не описано (см. P3).

**Версии:**
- `adapter.rs:54` и `:77` (A29, A30): `ServerVersion` начинается с `V1_20_2`. Варианта `V1_20_1` / 763 нет.

### 2. Сравнение: нативная база и P3
| Вопрос | Нативная база (`9ef119ab`) | P3 (`a8a8ea81`, синтетика) | Вывод |
|---|---|---|---|
| Корень реестра для 764 | nameless (`read_network`, A24/A26) | nameless (`encode_root` «nameless») | совпадает |
| Для 763 (Join Game) | нет пути; `read_named` не подключён | named (`encode_root` «named») | **разрыв**: 763 нужен новый ридер |
| Форма записи (`name`, `id`, `element`; `value` — список) | `split_registry_data` читает именно так (A01) | та же форма | совпадает |
| Непрерывность ID 0..N-1 | требуется (A04) | ID 0..7, перестановка | совпадает |
| Порядок 764: login → ack → Configuration → finish → Play | `session.rs:157`, `:222`, `:163` | те же шаги | совпадает |
| Порядок 763: login → Play (без Configuration) | **нарушено**: `:157` всегда ставит Configuration | шаги без Configuration | **разрыв**: нужен гейт по версии |
| Фиксированные таблицы | `v1_20_2_ids` (для 764) | не используются | для 763 их нельзя переиспользовать без отдельной проверки |

### 3. Жизненный цикл динамической карты (по коду)
- Создание: при `Session::new` (одно подключение). Начальное значение — статические таблицы (`A11`, `A03`).
- Обновление: по каждому реестру из REGISTRY_DATA (`remember`, copy-on-write `Arc::make_mut`).
- Сброс: **нет** при повторной конфигурации (`START_CONFIGURATION`) и **нет** при новом Join Game. Ключи, которых нет в новом пакете, остаются со старыми значениями.
- Снимок на вызов: thread-local (`ids.rs:240–272`), восстанавливается по RAII.

### 4. Безопасная передача: найденные риски (чтение кода, не тесты)
1. **Тихий откат при ошибке** (`session.rs:178`, A15): если трансляция REGISTRY_DATA или Join Game падает, сырой пакет уходит клиенту, а карта могла остаться частично обновлённой (A07: `remember` идёт до `?` на следующем пакете). Для 763 это недопустимо.
2. **Частичная запись** (A07): ошибка на k-м пакете оставляет реестры `< k` записанными, без отката.
3. **Тихие fallback в биомах** (A22, A23): неизвестный ID или отсутствующий заменяющий биом подменяются молча.
4. **Нет сброса карты** (A06, A14): устаревшие реестры переживают повторную конфигурацию.
5. **Фиксированная нумерация биомов для 764** (A21): не проверяется; это та же проблема, что в R2 (UNVERIFIED).

### 5. Проектные требования для моста 763 (только описание, не реализация)
- Гейт версии: в `session.rs:157` `LOGIN_FINISHED` для 763 должен переводить чтение в Play, а не в Configuration. Для 764 поведение сохранить.
- Новый ридер Join Game для 763: `dimensionCodec` (`nbt`, named по P3 — **не подтверждено** pinned-источником) через `read_named`, затем тот же `split_registry_data` + `remember` до `spawn_info`.
- Карта: при каждом Join Game (и каждом START_CONFIGURATION) — **замена**, не слияние. Все реестры должны быть записаны до первого возврата пакета (сохраняется текущий порядок `translate.rs:101–112`).
- Ошибка трансляции в критичных путях (REGISTRY_DATA, Join Game 763): явный отказ соединения вместо `session.rs:178` passthrough.
- Биомы 763: не брать ID из фиксированных таблиц; строить из полученного реестра (как P3), без допущений о числах (R2: UNVERIFIED).
- Аутентификация и runtime не трогать; 763 не активировать.

## CHECK
Выполнено (exit 0):
- `check_anchors_p4.py`: 30 якорей (blob SHA + текст строки) — OK; N1 (текст якоря не совпадает с соседней строкой) — OK; P1–P6 (сравнение с P3) — OK. **RESULT: PASS.**
- Мутация: неверный blob для A01 → exit 1.
- Проверка порядка в цикле `translate.rs:101–112` чтением строк.

Статический анализ (не выполнение):
- Вывод о тихом откате (A15), частичной записи (A07), отсутствии сброса (A06/A14), тихих fallback (A22/A23), отсутствии пути 763 (A29/A30), гейте `LOGIN_FINISHED` (A13).
- Проектные требования раздела 5 — рекомендации, не проверены сборкой и тестами.

Не выполнялось: `cargo`-сборка, unit-тесты crate, запуск сервера/клиента, живой вход. Ограничения R1 и R2 не менялись.

Файлы и хэши:
- Blob SHA — в якоре ниже (все 10 файлов базы).
- `anchors.json` sha256 `34bb04fe…`, `check_anchors_p4.py` sha256 `34401373…`, `run_p4.log` sha256 `5be5e5b6…`.

## NEXT
1. Для моста 763 — отдельное задание: реализация за гейтом версии с тестами fixture (named/nameless, ошибка при отсутствии реестра, замена карты, отказ вместо passthrough). Не в этой записи.
2. Исправить тихие откаты (A15, A22, A23) — отдельным заданием, с тестами на отказ.
3. Подтвердить по официальному источнику правило корня `nbt` для 763 (server `--reports` вне песочницы).
4. Ждём следующего задания от диспетчера.

## Якорь (machine-readable, JSON)
```json
{
 "task": "T-0010-L02-P4",
 "base_commit": "9ef119ab186bf094f4e661768e569f784aabb565",
 "base_tree": "50d8fce7d6fabae0e820551e216cfeb4eb2358e8",
 "anchors": [
  {"id":"A01","path":"crates/horizon-protocol/src/adapter/legacy.rs","blob":"bbb4850844c81dcb2f5d3a525249f21a75ca8a85","line":87,"text":"pub(super) fn split_registry_data(tag: &Tag)","role":"764 Configuration codec compound -> per-registry RegistryData packets"},
  {"id":"A02","path":"crates/horizon-protocol/src/adapter/legacy.rs","blob":"bbb4850844c81dcb2f5d3a525249f21a75ca8a85","line":129,"text":"pub(super) fn remember(session: &super::Session","role":"writes one registry into the connection map (copy-on-write)"},
  {"id":"A03","path":"crates/horizon-protocol/src/adapter/legacy.rs","blob":"bbb4850844c81dcb2f5d3a525249f21a75ca8a85","line":7,"text":"pub(super) fn registries(version: ServerVersion)","role":"initial static tables (fixed identity), no biome and no dimension_type"},
  {"id":"A04","path":"crates/horizon-protocol/src/adapter/legacy.rs","blob":"bbb4850844c81dcb2f5d3a525249f21a75ca8a85","line":123,"text":"non-contiguous legacy registry ids","role":"ids must be contiguous 0..N-1 per registry"},
  {"id":"A05","path":"crates/horizon-protocol/src/adapter/translate.rs","blob":"369e338c6da1511d8ca1517749655d52244896c2","line":97,"text":"let packets = super::legacy::split_registry_data(&r.nbt()?)?;","role":"caller on (Configuration, REGISTRY_DATA) for <=1.20.3, nameless network NBT"},
  {"id":"A06","path":"crates/horizon-protocol/src/adapter/translate.rs","blob":"369e338c6da1511d8ca1517749655d52244896c2","line":101,"text":"*session.legacy_items.lock().unwrap() = Default::default();","role":"resets item cache only; legacy_registries is NOT reset here"},
  {"id":"A07","path":"crates/horizon-protocol/src/adapter/translate.rs","blob":"369e338c6da1511d8ca1517749655d52244896c2","line":104,"text":"super::legacy::remember(session, &packet);","role":"remember per packet inside loop; a later error leaves earlier registries stored"},
  {"id":"A08","path":"crates/horizon-protocol/src/adapter/translate.rs","blob":"369e338c6da1511d8ca1517749655d52244896c2","line":700,"text":"pub(super) fn spawn_info(r: &mut Reader, version: ServerVersion)","role":"Play login <=1.20.3: dimension type by NAME from the map"},
  {"id":"A09","path":"crates/horizon-protocol/src/adapter/translate.rs","blob":"369e338c6da1511d8ca1517749655d52244896c2","line":704,"text":"unknown legacy dimension type","role":"hard error when the name is not in the map"},
  {"id":"A10","path":"crates/horizon-protocol/src/adapter/session.rs","blob":"d9be459ff75156857eca3cd3bdf6685d79ea6835","line":55,"text":"pub(super) legacy_registries: Mutex<Arc<super::ids::LegacyRegistries>>,","role":"per-connection (per Session) dynamic map"},
  {"id":"A11","path":"crates/horizon-protocol/src/adapter/session.rs","blob":"d9be459ff75156857eca3cd3bdf6685d79ea6835","line":85,"text":"legacy_registries: Mutex::new(Arc::new(super::legacy::registries(version))),","role":"initial value = static fixed tables"},
  {"id":"A12","path":"crates/horizon-protocol/src/adapter/session.rs","blob":"d9be459ff75156857eca3cd3bdf6685d79ea6835","line":130,"text":"pub fn clientbound(&self, id: i32, payload: Vec<u8>)","role":"installs the map snapshot for the call (thread-local guard)"},
  {"id":"A13","path":"crates/horizon-protocol/src/adapter/session.rs","blob":"d9be459ff75156857eca3cd3bdf6685d79ea6835","line":157,"text":"(State::Login, ids::login::clientbound::LOGIN_FINISHED) => {","role":"login success moves reading to Configuration for EVERY version (no 763 gate)"},
  {"id":"A14","path":"crates/horizon-protocol/src/adapter/session.rs","blob":"d9be459ff75156857eca3cd3bdf6685d79ea6835","line":163,"text":"(State::Play, ids::play::clientbound::START_CONFIGURATION) => {","role":"re-configuration: resets secure-chat flag only, not the registry map"},
  {"id":"A15","path":"crates/horizon-protocol/src/adapter/session.rs","blob":"d9be459ff75156857eca3cd3bdf6685d79ea6835","line":178,"text":"Err(e) => {","role":"translation error: warn and pass the original packet through (fallback)"},
  {"id":"A16","path":"crates/horizon-protocol/src/adapter/session.rs","blob":"d9be459ff75156857eca3cd3bdf6685d79ea6835","line":222,"text":"(State::Login, ids::login::serverbound::LOGIN_ACKNOWLEDGED) => {","role":"writing state -> Configuration (764 only)"},
  {"id":"A17","path":"crates/horizon-protocol/src/adapter/session.rs","blob":"d9be459ff75156857eca3cd3bdf6685d79ea6835","line":243,"text":"pub fn next_incoming(&self)","role":"FIFO of translated packets queued for Horizon to read next"},
  {"id":"A18","path":"crates/horizon-protocol/src/adapter/ids.rs","blob":"7ffd8773599964888a09cd66159b2d546d6a37fe","line":240,"text":"static LEGACY_REGISTRIES: RefCell<Option<Arc<LegacyRegistries>>>","role":"thread-local snapshot used by name lookups"},
  {"id":"A19","path":"crates/horizon-protocol/src/adapter/ids.rs","blob":"7ffd8773599964888a09cd66159b2d546d6a37fe","line":261,"text":"pub(crate) fn legacy_registries(registries: Arc<LegacyRegistries>)","role":"RAII guard restores the previous snapshot on drop"},
  {"id":"A20","path":"crates/horizon-protocol/src/adapter/ids.rs","blob":"7ffd8773599964888a09cd66159b2d546d6a37fe","line":272,"text":"pub(crate) fn legacy_registry_id(registry: &str, name: &str)","role":"name -> pinned id lookup, None when absent"},
  {"id":"A21","path":"crates/horizon-protocol/src/adapter/client_session/biomes.rs","blob":"ce7d3450774f825d8b3fc33617983ba34e931f27","line":19,"text":"fn removed(version: ServerVersion)","role":"biome renumbering exists only for 26.2 (no 764 entries)"},
  {"id":"A22","path":"crates/horizon-protocol/src/adapter/client_session/biomes.rs","blob":"ce7d3450774f825d8b3fc33617983ba34e931f27","line":41,"text":".unwrap_or(id)","role":"BiomeMap.down: id out of range passes unchanged (silent)"},
  {"id":"A23","path":"crates/horizon-protocol/src/adapter/client_session/biomes.rs","blob":"ce7d3450774f825d8b3fc33617983ba34e931f27","line":122,"text":"Some((_, instead)) => index(instead).unwrap_or(0),","role":"stand-in missing -> first biome (silent)"},
  {"id":"A24","path":"crates/horizon-protocol/src/buf.rs","blob":"6c4f774367d5cd3c9f6b01761f220e303024bd0c","line":285,"text":"pub fn nbt(&mut self) -> Result<Tag>","role":"protocol NBT reader: network form, no root name"},
  {"id":"A25","path":"crates/horizon-core/src/nbt.rs","blob":"cb195d932397b0decb9bee13e1192d307fef334e","line":743,"text":"pub fn read_named(bytes: &[u8], limits: Limits)","role":"named-root reader exists; not on the protocol network path"},
  {"id":"A26","path":"crates/horizon-core/src/nbt.rs","blob":"cb195d932397b0decb9bee13e1192d307fef334e","line":835,"text":"pub fn read_network(bytes: &[u8], limits: Limits)","role":"nameless network reader used by Reader::nbt"},
  {"id":"A27","path":"crates/horizon-protocol/src/packets/configuration.rs","blob":"9ecd2e2497afd6ff22d646dd17cf88d9dd50d5ea","line":27,"text":"packet!(RegistryData { registry: String => Ident, entries: Vec<RegistryEntry>","role":"RegistryData packet shape"},
  {"id":"A28","path":"crates/horizon-protocol/src/connection.rs","blob":"00800cc84c7311689bfa9140170dfc4cea33ea33","line":442,"text":"if let Some(packet) = self.adapter.as_ref().and_then(|a| a.next_incoming()) {","role":"production handoff: recv drains the FIFO before the next frame"},
  {"id":"A29","path":"crates/horizon-protocol/src/adapter.rs","blob":"94100d22c772665162d61da36fbf3a577f1a580e","line":54,"text":"pub enum ServerVersion {","role":"enum starts at V1_20_2 (no 1.20.1 / 763 variant)"},
  {"id":"A30","path":"crates/horizon-protocol/src/adapter.rs","blob":"94100d22c772665162d61da36fbf3a577f1a580e","line":77,"text":"    V1_20_2,","role":"lowest variant in the enum"}
 ]
}

```
