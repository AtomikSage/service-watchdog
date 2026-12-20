# Service Watchdog

Monitoring of Windows services with automatic restart on failure. Web interface on localhost, pure Python with no dependencies.

Two implementations in one repo: **Python** (`python/`) and **Rust** single-exe (`rust/` - prebuilt `.exe` in [Releases](https://github.com/AtomikSage/service-watchdog/releases)).

## Features

- service search, adding to the watch list (the list is saved between runs);
- check every 5 seconds, auto-restart of failed services, event log;
- manual actions: start / stop / restart;
- **auto-shutdown**: close the tab — the process exits on its own after ~15 seconds.

## Run - Python (`python/`)

Requires Python 3.10+. Double-click the `.py` file (or `Запуск.bat`) - the web UI opens at http://localhost:5021

## Run - Rust (`rust/`)

Download the `.exe` from [Releases](https://github.com/AtomikSage/service-watchdog/releases) and run it - the web UI opens at http://localhost:5024 (no console window, auto-shutdown when the tab is closed).

Build from source:

```powershell
cd rust
cargo build --release --target x86_64-pc-windows-gnu
```

---

# Service Watchdog

Мониторинг служб Windows с автоперезапуском при падении. Веб-интерфейс на localhost, чистый Python без зависимостей.

Две реализации в одном репо: **Python** (`python/`) и **Rust** — один `.exe` (`rust/`, готовый файл в [Releases](https://github.com/AtomikSage/service-watchdog/releases)).

## Возможности

- поиск служб, добавление под наблюдение (список сохраняется между запусками);
- проверка каждые 5 секунд, автоперезапуск упавших, журнал событий;
- ручные действия: старт / стоп / рестарт;
- **автовыключение**: закрыли вкладку — процесс сам завершается через ~15 секунд.

## Запуск — Python (`python/`)

Требуется Python 3.10+. Дважды кликните по `.py`-файлу (или `Запуск.bat`) — веб-интерфейс откроется на http://localhost:5021

## Запуск — Rust (`rust/`)

Скачайте `.exe` из [Releases](https://github.com/AtomikSage/service-watchdog/releases) и запустите — веб-интерфейс откроется на http://localhost:5024 (без консольного окна, авто-выключение при закрытии вкладки).

Сборка из исходников:

```powershell
cd rust
cargo build --release --target x86_64-pc-windows-gnu
```
