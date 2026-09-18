# Antigravity Release Monitor 🚀

[![Language: Rust](https://img.shields.io/badge/Language-Rust-orange.svg)](https://www.rust-lang.org/)
[![Platform: Windows](https://img.shields.io/badge/Platform-Windows-blue.svg)]()
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

[English version (README_EN.md)](README_EN.md) | [Русская версия](README.md)

Фоновый нативный сервис для Windows, который каждые 30 минут проверяет появление новых релизов в репозитории [google-antigravity/antigravity-cli](https://github.com/google-antigravity/antigravity-cli/releases), переводит список изменений на русский язык и отправляет структурированные уведомления в Telegram.

---

## 💡 Что умеет программа

- 🕒 **Фоновый мониторинг**: Каждые 30 минут опрашивает GitHub Releases API в бесшумном режиме.
- 🪟 **Собственное имя процесса**: В Диспетчере задач Windows (Task Manager) отображается как `antigravity-monitor.exe` (а не `python.exe` или командная строка).
- 👻 **Без мигающих окон**: Скомпилирован под подсистему `windows` (`#![windows_subsystem = "windows"]`) — окно терминала не открывается ни при автозагрузке, ни во время работы.
- ⚡ **Легковесность**: Написан на чистом Rust. Бинарник весит меньше 2 МБ, потребляет ~8 МБ оперативной памяти и 0% CPU.
- 🚀 **Умный первый запуск**: При первом старте вычитывает и отправляет **последние 5 версий** в хронологическом порядке.
- 🌐 **Автоматический перевод**: Английские заметки к релизу (Release Notes) автоматически переводятся на русский язык с сохранением структуры списков.
- 📱 **Telegram MarkdownV2**: Сообщения форматируются в актуальном стандарте Telegram с полным экранированием спецсимволов и автоматической разбивкой длинных текстов на части.
- 🔔 **Уведомления Windows при ошибках**: Если пропал интернет, GitHub недоступен или Telegram вернул ошибку, сервис выводит нативное всплывающее уведомление Windows (Toast Notification) с защитой от спама.
- 🔄 **Автозагрузка**: Включается и выключается одной командой через ключ реестра Windows (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).

---

## 📦 Установка

### Вариант 1: Готовый бинарник (без установки Rust)

1. Скачайте архив `antigravity-monitor-vX.X.X-windows-x64.zip` со страницы [Releases](../../releases).
2. Распакуйте архив в любую постоянную папку (например, `C:\Tools\antigravity-monitor` или `Documents\dev\antigravity-monitor`).
3. Скопируйте `config.example.json` в `config.json` и заполните ваши токены (см. раздел [Настройка](#-настройка)).
4. Запустите консоль PowerShell от вашего пользователя и выполните:
   ```powershell
   .\antigravity-monitor.exe --install
   ```

---

### Вариант 2: Сборка из исходников

Требуется установленный компилятор Rust (`cargo`).

```powershell
# 1. Клонируйте репозиторий
git clone https://github.com/ВАШ_АККАУНТ/antigravity-monitor.git
cd antigravity-monitor

# 2. Соберите оптимизированную версию
cargo build --release

# Бинарник будет находиться в: target\release\antigravity-monitor.exe
```

---

## ⚙️ Настройка

Создайте файл `config.json` рядом с исполняемым файлом `antigravity-monitor.exe`:

```json
{
  "telegram_bot_token": "123456789:ABCdefGhIJKlmNoPQRstuVWXyz",
  "telegram_chat_id": "123456789",
  "github_repo": "google-antigravity/antigravity-cli",
  "check_interval_seconds": 1800,
  "initial_releases_count": 5,
  "translate_to_ru": true,
  "github_token": null
}
```

### Параметры:
| Параметр | Описание | По умолчанию |
| :--- | :--- | :--- |
| `telegram_bot_token` | Токен бота, полученный у [@BotFather](https://t.me/BotFather) | **Обязательно** |
| `telegram_chat_id` | Ваш Telegram ID (узнать у [@userinfobot](https://t.me/userinfobot)) | **Обязательно** |
| `github_repo` | Репозиторий GitHub для отслеживания | `google-antigravity/antigravity-cli` |
| `check_interval_seconds`| Период проверки в секундах (1800 = 30 минут) | `1800` |
| `initial_releases_count`| Сколько последних версий обработать при первом старте | `5` |
| `translate_to_ru` | Включить перевод описания на русский | `true` |
| `github_token` | Персональный токен GitHub (опционально, для снятия лимитов) | `null` |

> [!IMPORTANT]
> Перед запуском обязательно отправьте команду `/start` вашему боту в Telegram, чтобы открыть диалог и разрешить боту присылать вам сообщения!

---

## 🎮 Команды управления

Вы можете управлять монитором через командную строку:

```powershell
# Тестовая разовая проверка с выводом всех шагов в консоль
.\antigravity-monitor.exe --run-once

# Регистрация в автозагрузке Windows и запуск фонового процесса
.\antigravity-monitor.exe --install

# Проверка текущего статуса сервиса и времени последней проверки
.\antigravity-monitor.exe --status

# Остановка фонового процесса
.\antigravity-monitor.exe --kill

# Удаление из автозагрузки Windows
.\antigravity-monitor.exe --uninstall

# Сброс истории релизов (чтобы заново получить последние 5 версий)
.\antigravity-monitor.exe --reset-state

# Справка по всем флагам
.\antigravity-monitor.exe --help
```

---

## 📄 Лицензия

Распространяется под лицензией [MIT](LICENSE).
