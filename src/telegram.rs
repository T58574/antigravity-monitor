use serde::Serialize;
use serde_json::Value;
use crate::config::Config;
use crate::github::GitHubRelease;

#[derive(Serialize)]
struct SendMessagePayload<'a> {
    chat_id: &'a str,
    text: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    parse_mode: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    disable_web_page_preview: Option<bool>,
}

pub fn escape_markdown_v2(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for c in text.chars() {
        match c {
            '_' | '*' | '[' | ']' | '(' | ')' | '~' | '`' | '>' | '#' | '+' | '-' | '=' | '|'
            | '{' | '}' | '.' | '!' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

pub fn format_release_message(release: &GitHubRelease, translated_body: &str) -> String {
    let tag_escaped = escape_markdown_v2(&release.tag_name);
    let name_escaped = escape_markdown_v2(release.name.as_deref().unwrap_or(&release.tag_name));
    let date_raw = release.published_at.as_deref().unwrap_or("не указана");
    let date_escaped = escape_markdown_v2(date_raw);
    let url_escaped = release.html_url.replace('\\', "\\\\").replace(')', "\\)");

    let body_trimmed = translated_body.trim();
    let body_escaped = if body_trimmed.is_empty() {
        escape_markdown_v2("Описание отсутствует.")
    } else {
        escape_markdown_v2(body_trimmed)
    };

    format!(
        "🚀 *Вышел новый релиз Google Antigravity CLI\\!*\n\n\
        🏷️ *Версия:* `{}`\n\
        📌 *Название:* {}\n\
        📅 *Дата:* {}\n\
        🔗 [Открыть на GitHub]({})\n\n\
        📋 *Что нового (перевод):*\n\
        {}",
        tag_escaped, name_escaped, date_escaped, url_escaped, body_escaped
    )
}

pub fn send_telegram_raw(
    bot_token: &str,
    chat_id: &str,
    text: &str,
    parse_mode: Option<&str>,
) -> Result<(), String> {
    let url = format!("https://api.telegram.org/bot{}/sendMessage", bot_token.trim());
    let payload = SendMessagePayload {
        chat_id: chat_id.trim(),
        text,
        parse_mode,
        disable_web_page_preview: Some(false),
    };

    let json_bytes = serde_json::to_vec(&payload)
        .map_err(|e| format!("Ошибка сериализации Telegram payload: {}", e))?;

    let agent = ureq::Agent::new_with_config(ureq::config::Config::default());
    let mut response = agent.post(&url)
        .header("Content-Type", "application/json")
        .send(json_bytes.as_slice())
        .map_err(|e| format!("Сетевая ошибка при отправке в Telegram: {}", e))?;

    let body = response.body_mut().read_to_string()
        .map_err(|e| format!("Ошибка чтения ответа Telegram: {}", e))?;

    let json: Value = serde_json::from_str(&body)
        .map_err(|e| format!("Ошибка разбора JSON ответа Telegram: {}", e))?;

    if json["ok"].as_bool() == Some(true) {
        Ok(())
    } else {
        let desc = json["description"].as_str().unwrap_or("Неизвестная ошибка");
        let code = json["error_code"].as_i64().unwrap_or(0);
        Err(format!("Telegram API вернул ошибку [{}]: {}", code, desc))
    }
}

pub fn send_release_notification(
    config: &Config,
    release: &GitHubRelease,
    translated_body: &str,
) -> Result<(), String> {
    if config.telegram_bot_token.trim().is_empty()
        || config.telegram_bot_token.contains("YOUR_TELEGRAM_BOT_TOKEN")
    {
        return Err("Telegram Bot Token не настроен в config.json".to_string());
    }

    let full_message = format_release_message(release, translated_body);

    // If message is within Telegram limit (4096 chars, we use 4000 safe margin)
    if full_message.chars().count() <= 4000 {
        match send_telegram_raw(&config.telegram_bot_token, &config.telegram_chat_id, &full_message, Some("MarkdownV2")) {
            Ok(_) => return Ok(()),
            Err(e) => {
                // If markdown formatting failed, fallback to plain text to not lose notification
                let plain_fallback = format!(
                    "🚀 Вышел новый релиз Google Antigravity CLI!\n\n\
                    Версия: {}\n\
                    Название: {}\n\
                    Дата: {}\n\
                    Ссылка: {}\n\n\
                    Что нового:\n\
                    {}",
                    release.tag_name,
                    release.name.as_deref().unwrap_or(&release.tag_name),
                    release.published_at.as_deref().unwrap_or(""),
                    release.html_url,
                    translated_body
                );
                return send_telegram_raw(&config.telegram_bot_token, &config.telegram_chat_id, &plain_fallback, None)
                    .map_err(|e2| format!("Ошибка отправки (Markdown: {}, Plain: {})", e, e2));
            }
        }
    }

    // Split long messages by paragraphs or characters
    let chunks = split_long_message(&full_message, 3800);
    let total = chunks.len();
    for (i, chunk) in chunks.iter().enumerate() {
        let header = escape_markdown_v2(&format!("*(Часть {}/{})*\n\n", i + 1, total));
        let chunk_with_header = format!("{}{}", header, chunk);
        send_telegram_raw(
            &config.telegram_bot_token,
            &config.telegram_chat_id,
            &chunk_with_header,
            Some("MarkdownV2"),
        )?;
        std::thread::sleep(std::time::Duration::from_millis(500));
    }

    Ok(())
}

fn split_long_message(text: &str, max_len: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();

    for line in text.lines() {
        if current.len() + line.len() + 1 > max_len && !current.is_empty() {
            chunks.push(current);
            current = String::new();
        }
        if !current.is_empty() {
            current.push('\n');
        }
        current.push_str(line);
    }

    if !current.is_empty() {
        chunks.push(current);
    }

    chunks
}
