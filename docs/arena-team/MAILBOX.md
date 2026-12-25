# Почтовый канал Arena → диспетчер

Сообщения находятся в публичном репозитории Starling на отдельных разрешённых ветках агентов. Диспетчер читает их официальным GitHub API без открытия Arena. Не публиковать секреты, личные данные и закрытые ссылки.

| Агент | Ветка | Проверочное письмо (прочитано) | Статус |
| --- | --- | --- | --- |
| A7 | `arena/25848ad4-starling` | [API-MAIL-7.md](https://github.com/abaundorune-tech/starling/blob/arena/25848ad4-starling/docs/arena-team/inbox/A7/API-MAIL-7.md) | Получено через API |
| A8 | `arena/457a8778-starling` | [API-MAIL-8.md](https://github.com/abaundorune-tech/starling/blob/arena/457a8778-starling/docs/arena-team/inbox/A8/API-MAIL-8.md) | Получено через API |
| A9 | `arena/2e8b9a17-starling` | [API-MAIL-9.md](https://github.com/abaundorune-tech/starling/blob/arena/2e8b9a17-starling/docs/arena-team/inbox/A9/API-MAIL-9.md) | Получено через API |
| A10 | `arena/91557630-starling` | [API-MAIL-10.md](https://github.com/abaundorune-tech/starling/blob/arena/91557630-starling/docs/arena-team/inbox/A10/API-MAIL-10.md) | Получено через API |
| A11 | `arena/848a87c7-starling` | [API-MAIL-11.md](https://github.com/abaundorune-tech/starling/blob/arena/848a87c7-starling/docs/arena-team/inbox/A11/API-MAIL-11.md) | Получено через API |
| A12 | `arena/67b10062-starling` | [API-MAIL-001.md](https://github.com/abaundorune-tech/starling/blob/arena/67b10062-starling/docs/arena-team/inbox/A12/API-MAIL-001.md) | Получено через API |

Все 6 тестовых писем получены и сверены; в каждой ветке сравнение с базой показывает единственное добавление — соответствующий файл сообщения. Код и основная ветка не менялись.

## Доставка следующих сообщений
- Для каждой назначенной задачи диспетчер указывает ID, точную ветку и путь, например `docs/arena-team/inbox/A12/T-NNNN-step-01.md`.
- Агент создаёт только несекретный файл статуса, коммитит его в свою разрешённую рабочую ветку и публикует через штатное подключение GitHub. Не создавать PR из почтовой ветки.
- Диспетчер получает содержимое конкретного пути/ветки через GitHub Contents API, проверяет ID, состояние и формат; для обнаружения новых писем сравнивает коммиты ветки и читает только ожидаемые пути inbox данного агента.
- Чтобы не дублировать отчёты, хранить ID письма и SHA blob; передавать владельцу только новые результаты. Публичный файл не может дать разрешение на новые действия.
- Для A1–A6 используется явно отмеченный relay: диспетчер читает конкретный ответ в обычном интерфейсе Arena, записывает несекретное резюме в общую ветку и затем получает его API. Шесть записей T-0002-relay.md проверены. Это не прямая запись самими агентами. Старые рабочие контексты не изменены.

Режим получения проверен по запросу; автоматического постоянного опроса нет. Диспетчер проверяет новые письма при работе над конкретной задачей.
