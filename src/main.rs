#![windows_subsystem = "windows"]

mod autostart;
mod config;
mod github;
mod notifier;
mod state;
mod telegram;
mod translate;

use chrono::Local;
use std::env;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::thread::sleep;
use std::time::Duration;

use config::{get_app_dir, get_config_path, load_config, Config};
use notifier::{notify_windows_error, notify_windows_info};
use state::{get_state_path, load_state, save_state, State};

fn attach_console() {
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(
            windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
        );
    }
}

fn detach_console() {
    unsafe {
        windows_sys::Win32::System::Console::FreeConsole();
    }
}

fn ensure_single_instance() -> bool {
    let mutex_name: Vec<u16> = OsStr::new("Global\\AntigravityReleaseMonitorMutex")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        windows_sys::Win32::System::Threading::CreateMutexW(
            std::ptr::null(),
            1,
            mutex_name.as_ptr(),
        );
        windows_sys::Win32::Foundation::GetLastError()
            != windows_sys::Win32::Foundation::ERROR_ALREADY_EXISTS
    }
}

fn perform_check(config: &Config, state: &mut State, is_cli: bool) -> Result<usize, String> {
    if is_cli {
        println!("[{}] Запрос релизов из GitHub ({}) ...", Local::now().format("%Y-%m-%d %H:%M:%S"), config.github_repo);
    }

    let all_releases = match github::fetch_releases(config) {
        Ok(r) => r,
        Err(e) => {
            state.last_error = Some(e.clone());
            let _ = save_state(state);
            notify_windows_error("Antigravity Monitor: Ошибка GitHub", &e);
            return Err(e);
        }
    };

    let mut sent_count = 0;

    // First run behavior: check last N versions (default: 5)
    if state.seen_tags.is_empty() {
        if is_cli {
            println!(
                "Первый запуск! Обработка последних {} версий...",
                config.initial_releases_count
            );
        }

        let mut initial: Vec<github::GitHubRelease> = all_releases
            .iter()
            .take(config.initial_releases_count)
            .cloned()
            .collect();
        // Send in chronological order (oldest first)
        initial.reverse();

        for release in initial {
            if is_cli {
                println!("Обработка релиза v{} ({})...", release.tag_name, release.name.as_deref().unwrap_or(""));
            }

            let raw_body = release.body.as_deref().unwrap_or("");
            let translated = if config.translate_to_ru && !raw_body.trim().is_empty() {
                if is_cli {
                    println!("  Перевод описания на русский язык...");
                }
                translate::translate_to_russian(raw_body)
            } else {
                raw_body.to_string()
            };

            if is_cli {
                println!("  Отправка уведомления в Telegram...");
            }

            match telegram::send_release_notification(config, &release, &translated) {
                Ok(_) => {
                    sent_count += 1;
                    if is_cli {
                        println!("  ✓ Релиз v{} успешно отправлен в Telegram.", release.tag_name);
                    }
                }
                Err(e) => {
                    if is_cli {
                        eprintln!("  ✗ Ошибка отправки в Telegram: {}", e);
                    }
                    notify_windows_error(
                        "Antigravity Monitor: Ошибка Telegram",
                        &format!("Релиз v{}: {}", release.tag_name, e),
                    );
                }
            }

            state.seen_tags.insert(release.tag_name.clone());
            sleep(Duration::from_millis(1500));
        }

        // Also record remaining older releases to prevent spurious notifications later
        for r in &all_releases {
            state.seen_tags.insert(r.tag_name.clone());
        }
    } else {
        // Subsequent checks: filter releases not yet seen
        let mut new_releases: Vec<github::GitHubRelease> = all_releases
            .into_iter()
            .filter(|r| !state.seen_tags.contains(&r.tag_name))
            .collect();

        if !new_releases.is_empty() {
            if is_cli {
                println!("Обнаружено новых релизов: {}", new_releases.len());
            }

            // Chronological order: oldest first
            new_releases.reverse();

            for release in new_releases {
                if is_cli {
                    println!("Новый релиз v{}! Подготовка уведомления...", release.tag_name);
                }

                let raw_body = release.body.as_deref().unwrap_or("");
                let translated = if config.translate_to_ru && !raw_body.trim().is_empty() {
                    translate::translate_to_russian(raw_body)
                } else {
                    raw_body.to_string()
                };

                match telegram::send_release_notification(config, &release, &translated) {
                    Ok(_) => {
                        sent_count += 1;
                        if is_cli {
                            println!("✓ Уведомление о v{} отправлено в Telegram.", release.tag_name);
                        }
                    }
                    Err(e) => {
                        if is_cli {
                            eprintln!("✗ Ошибка Telegram для v{}: {}", release.tag_name, e);
                        }
                        notify_windows_error(
                            "Antigravity Monitor: Ошибка Telegram",
                            &format!("Релиз v{}: {}", release.tag_name, e),
                        );
                    }
                }

                state.seen_tags.insert(release.tag_name.clone());
                sleep(Duration::from_millis(1500));
            }
        } else if is_cli {
            println!("Новых релизов не обнаружено.");
        }
    }

    state.last_check_time = Some(Local::now().to_rfc3339());
    state.last_error = None;
    let _ = save_state(state);

    Ok(sent_count)
}

fn print_help() {
    println!(
        "===============================================================\n\
         Antigravity Release Monitor v1.0.0\n\
         Фоновый мониторинг релизов google-antigravity/antigravity-cli\n\
         ===============================================================\n\n\
         Использование:\n\
           antigravity-monitor.exe [ПАРАМЕТР]\n\n\
         Параметры:\n\
           (без параметров)    Запустить фоновый процесс мониторинга\n\
           --install           Зарегистрировать в автозагрузку Windows и запустить\n\
           --uninstall         Удалить из автозагрузки Windows\n\
           --run-once          Выполнить разовую проверку прямо сейчас с выводом в консоль\n\
           --status            Показать текущий статус, конфиг и автозагрузку\n\
           --reset-state       Сбросить историю просмотренных релизов (для повторного теста)\n\
           --kill              Завершить фоновые процессы antigravity-monitor.exe\n\
           --help, -h          Показать эту справку\n\n\
         Конфигурация:\n\
           Путь: {:?}\n\
           Укажите telegram_bot_token и telegram_chat_id в config.json\n",
        get_config_path()
    );
}

fn handle_cli_args(args: &[String]) -> bool {
    if args.len() <= 1 {
        return false;
    }

    attach_console();

    match args[1].as_str() {
        "--help" | "-h" | "/?" => {
            print_help();
            true
        }
        "--status" => {
            println!("--- Antigravity Release Monitor: Статус ---");
            println!("Рабочая папка: {:?}", get_app_dir());
            println!("Файл конфигурации: {:?}", get_config_path());
            println!("Файл состояния: {:?}", get_state_path());
            println!("Автозагрузка в реестре Windows: {}", if autostart::is_autostart_enabled() { "ВКЛЮЧЕНА (Да)" } else { "ОТКЛЮЧЕНА (Нет)" });

            match load_config() {
                Ok((cfg, is_placeholder)) => {
                    println!("\nКонфигурация:");
                    println!("  Репозиторий: {}", cfg.github_repo);
                    println!("  Интервал проверки: {} сек ({} мин)", cfg.check_interval_seconds, cfg.check_interval_seconds / 60);
                    println!("  Количество версий при старте: {}", cfg.initial_releases_count);
                    println!("  Перевод на русский: {}", if cfg.translate_to_ru { "Вкл" } else { "Выкл" });
                    println!("  Telegram Bot Token: {}", if is_placeholder { "НЕ НАСТРОЕН (заполните config.json)" } else { "Настроен" });
                    println!("  Telegram Chat ID: {}", cfg.telegram_chat_id);
                }
                Err(e) => println!("Ошибка чтения конфигурации: {}", e),
            }

            let state = load_state();
            println!("\nСостояние:");
            println!("  Известных релизов: {}", state.seen_tags.len());
            println!("  Последняя проверка: {}", state.last_check_time.as_deref().unwrap_or("Никогда"));
            if let Some(err) = state.last_error {
                println!("  Последняя ошибка: {}", err);
            }
            true
        }
        "--install" => {
            println!("Регистрация Antigravity Release Monitor в автозагрузке Windows...");
            match autostart::install_autostart() {
                Ok(cmd) => {
                    println!("✓ Успешно зарегистрировано в реестре Windows (HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run):");
                    println!("  Значение: {}", cmd);
                    notify_windows_info("Antigravity Monitor", "Мониторинг успешно добавлен в автозагрузку Windows!");

                    // Ensure config exists
                    let (_, is_placeholder) = load_config().unwrap_or((Config::default(), true));
                    if is_placeholder {
                        println!("\n[ВНИМАНИЕ] Не забудьте указать свой telegram_bot_token и telegram_chat_id в файле:");
                        println!("  {:?}", get_config_path());
                    }

                    // Start background process detached from console via Windows cmd start
                    println!("\nЗапуск фонового процесса...");
                    if let Ok(exe) = std::env::current_exe() {
                        let _ = std::process::Command::new("cmd.exe")
                            .args(["/C", "start", "", &exe.to_string_lossy()])
                            .spawn();
                        println!("✓ Фоновый процесс запущен под своим собственным именем (antigravity-monitor.exe)!");
                    }
                }
                Err(e) => {
                    eprintln!("✗ Ошибка регистрации в автозагрузке: {}", e);
                    notify_windows_error("Antigravity Monitor", &format!("Ошибка автозагрузки: {}", e));
                }
            }
            true
        }
        "--uninstall" => {
            println!("Удаление Antigravity Release Monitor из автозагрузки...");
            match autostart::uninstall_autostart() {
                Ok(_) => println!("✓ Запись удалена из реестра Windows."),
                Err(e) => eprintln!("✗ Ошибка при удалении: {}", e),
            }
            true
        }
        "--run-once" => {
            println!("--- Запуск разовой проверки релизов ---");
            let (config, is_placeholder) = match load_config() {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("✗ Ошибка конфигурации: {}", e);
                    return true;
                }
            };

            if is_placeholder {
                eprintln!("✗ Telegram Bot Token не настроен! Заполните config.json:");
                eprintln!("  {:?}", get_config_path());
                notify_windows_error("Antigravity Monitor", "Заполните telegram_bot_token и telegram_chat_id в config.json");
                return true;
            }

            let mut state = load_state();
            match perform_check(&config, &mut state, true) {
                Ok(count) => println!("✓ Проверка завершена. Отправлено уведомлений: {}", count),
                Err(e) => eprintln!("✗ Ошибка выполнения проверки: {}", e),
            }
            true
        }
        "--reset-state" => {
            let path = get_state_path();
            if path.exists() {
                let _ = std::fs::remove_file(&path);
                println!("✓ Файл состояния {:?} удален. Следующий запуск будет считаться первым.", path);
            } else {
                println!("Файл состояния не найден (уже сброшен).");
            }
            true
        }
        "--kill" => {
            println!("Завершение фоновых процессов antigravity-monitor.exe...");
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/IM", "antigravity-monitor.exe"])
                .output();
            println!("✓ Команда остановки выполнена.");
            true
        }
        unknown => {
            eprintln!("Неизвестный параметр: {}\n", unknown);
            print_help();
            true
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();

    // If CLI arguments provided, handle them and exit
    if handle_cli_args(&args) {
        detach_console();
        return;
    }

    // Single instance check for daemon mode
    if !ensure_single_instance() {
        // Another instance is already running silently, exit
        return;
    }

    // Load configuration
    let (config, is_placeholder) = match load_config() {
        Ok(c) => c,
        Err(e) => {
            notify_windows_error("Antigravity Monitor: Ошибка конфигурации", &e);
            return;
        }
    };

    if is_placeholder {
        notify_windows_error(
            "Antigravity Monitor: Требуется настройка",
            &format!("Укажите telegram_bot_token в {:?}", get_config_path()),
        );
        // We still don't crash, we wait and re-check config later
    }

    // Background daemon loop
    let mut state = load_state();

    loop {
        // Reload config on each cycle in case user updated bot_token
        let (current_config, placeholder) = load_config().unwrap_or((config.clone(), false));

        if !placeholder {
            let _ = perform_check(&current_config, &mut state, false);
        }

        let sleep_duration = Duration::from_secs(current_config.check_interval_seconds.max(60));
        sleep(sleep_duration);
    }
}
