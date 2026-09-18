use notify_rust::Notification;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static LAST_ERROR: Mutex<Option<(String, Instant)>> = Mutex::new(None);

pub fn notify_windows_error(title: &str, message: &str) {
    // Rate limit duplicate error notifications within 10 minutes (600s)
    if let Ok(mut lock) = LAST_ERROR.lock() {
        if let Some((prev_msg, prev_time)) = &*lock {
            if prev_msg == message && prev_time.elapsed() < Duration::from_secs(600) {
                return;
            }
        }
        *lock = Some((message.to_string(), Instant::now()));
    }

    let _ = Notification::new()
        .app_id("Antigravity Monitor")
        .summary(title)
        .body(message)
        .show();
}

pub fn notify_windows_info(title: &str, message: &str) {
    let _ = Notification::new()
        .app_id("Antigravity Monitor")
        .summary(title)
        .body(message)
        .show();
}
