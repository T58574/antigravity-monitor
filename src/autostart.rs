use winreg::enums::*;
use winreg::RegKey;

pub const REG_VALUE_NAME: &str = "AntigravityReleaseMonitor";

pub fn install_autostart() -> Result<String, String> {
    let exe_path = std::env::current_exe()
        .map_err(|e| format!("Не удалось определить путь к исполняемому файлу: {}", e))?;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .map_err(|e| format!("Не удалось открыть ключ автозагрузки в реестре: {}", e))?;

    let run_cmd = format!("\"{}\"", exe_path.to_string_lossy());
    key.set_value(REG_VALUE_NAME, &run_cmd)
        .map_err(|e| format!("Не удалось записать в реестр: {}", e))?;

    Ok(run_cmd)
}

pub fn uninstall_autostart() -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Run", KEY_SET_VALUE) {
        let _ = key.delete_value(REG_VALUE_NAME);
    }
    Ok(())
}

pub fn is_autostart_enabled() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run") {
        return key.get_value::<String, _>(REG_VALUE_NAME).is_ok();
    }
    false
}
