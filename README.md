# Service Watchdog

Monitoring of Windows services with automatic restart on failure. Web interface on localhost, pure Python with no dependencies.

## Features
- service search, adding to the watch list (the list is saved between runs);
- check every 5 seconds, auto-restart of failed services, event log;
- manual actions: start / stop / restart;
- **auto-shutdown**: close the tab — the process exits on its own after ~15 seconds.

## Run
`Запуск.bat` or double-click `service_watchdog.py` → http://localhost:5021. Administrator rights are required to control services.

---

# Service Watchdog

Мониторинг служб Windows с автоперезапуском при падении. Веб-интерфейс на localhost, чистый Python без зависимостей.

## Возможности
- поиск служб, добавление под наблюдение (список сохраняется между запусками);
- проверка каждые 5 секунд, автоперезапуск упавших, журнал событий;
- ручные действия: старт / стоп / рестарт;
- **автовыключение**: закрыли вкладку — процесс сам завершается через ~15 секунд.

## Запуск
`Запуск.bat` или двойной клик по `service_watchdog.py` → http://localhost:5021. Для управления службами нужны права администратора.
