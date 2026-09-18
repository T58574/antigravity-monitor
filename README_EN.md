# Antigravity Release Monitor 🚀

[![Language: Rust](https://img.shields.io/badge/Language-Rust-orange.svg)](https://www.rust-lang.org/)
[![Platform: Windows](https://img.shields.io/badge/Platform-Windows-blue.svg)]()
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

[English version](README_EN.md) | [Русская версия (README.md)](README.md)

A lightweight native Windows background daemon that monitors [google-antigravity/antigravity-cli](https://github.com/google-antigravity/antigravity-cli/releases) for new releases every 30 minutes, translates release changelogs into Russian, and sends formatted Telegram notifications.

---

## 💡 Features

- 🕒 **Background Monitoring**: Polls the GitHub Releases API every 30 minutes in silent background mode.
- 🪟 **Dedicated Process Name**: Runs directly as `antigravity-monitor.exe` in Windows Task Manager (no generic `python.exe` or terminal windows).
- 👻 **Windowless Daemon**: Built for the Windows subsystem (`#![windows_subsystem = "windows"]`) — no flashing command prompt windows on system startup or in the background.
- ⚡ **Ultra Lightweight**: Pure Rust implementation. Executable size is under 2 MB, uses ~8 MB RAM, and 0% CPU during idle.
- 🚀 **Initial Sync**: On first run, automatically checks and delivers the **latest 5 versions** in chronological order.
- 🌐 **Changelog Translation**: Release notes are automatically translated into Russian while preserving Markdown list formatting.
- 📱 **Telegram MarkdownV2**: Formatted according to Telegram's latest MarkdownV2 specifications with full character escaping and auto-splitting for long messages.
- 🔔 **Windows Toast Notifications on Errors**: In the event of network drops, GitHub API rate limits, or Telegram communication errors, displays native Windows Toast Notifications (with rate-limiting spam protection).
- 🔄 **Windows Startup Integration**: Seamlessly enables/disables autostart via Windows Registry (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).

---

## 📦 Installation

### Option 1: Standalone Binary (No Rust required)

1. Download the `antigravity-monitor-vX.X.X-windows-x64.zip` from [Releases](../../releases).
2. Extract the archive into a permanent folder (e.g., `C:\Tools\antigravity-monitor` or `Documents\dev\antigravity-monitor`).
3. Copy `config.example.json` to `config.json` and provide your Telegram credentials (see [Configuration](#-configuration)).
4. Run in PowerShell:
   ```powershell
   .\antigravity-monitor.exe --install
   ```

---

### Option 2: Build From Source

Requires the Rust toolchain (`cargo`).

```powershell
# 1. Clone the repository
git clone https://github.com/YOUR_USERNAME/antigravity-monitor.git
cd antigravity-monitor

# 2. Build optimized release binary
cargo build --release

# The compiled binary will be located at: target\release\antigravity-monitor.exe
```

---

## ⚙️ Configuration

Create `config.json` next to `antigravity-monitor.exe`:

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

### Options:
| Parameter | Description | Default |
| :--- | :--- | :--- |
| `telegram_bot_token` | Telegram Bot Token from [@BotFather](https://t.me/BotFather) | **Required** |
| `telegram_chat_id` | Your Telegram Chat ID from [@userinfobot](https://t.me/userinfobot) | **Required** |
| `github_repo` | Target GitHub repository to monitor | `google-antigravity/antigravity-cli` |
| `check_interval_seconds`| Polling interval in seconds (1800 = 30 minutes) | `1800` |
| `initial_releases_count`| Number of recent releases to send on first launch | `5` |
| `translate_to_ru` | Whether to translate release notes to Russian | `true` |
| `github_token` | Optional GitHub Personal Access Token (for rate limits) | `null` |

> [!IMPORTANT]
> Make sure to send `/start` to your Telegram bot before running the monitor so the bot has permission to message you.

---

## 🎮 CLI Commands

You can interact with the daemon using command line flags:

```powershell
# Single test run (outputs progress to console)
.\antigravity-monitor.exe --run-once

# Register in Windows startup and launch background daemon
.\antigravity-monitor.exe --install

# Check current status and last check timestamp
.\antigravity-monitor.exe --status

# Terminate running background daemon
.\antigravity-monitor.exe --kill

# Remove from Windows startup
.\antigravity-monitor.exe --uninstall

# Reset release history (triggers 5-version sync on next run)
.\antigravity-monitor.exe --reset-state

# Show help
.\antigravity-monitor.exe --help
```

---

## 📄 License

Licensed under the [MIT License](LICENSE).
