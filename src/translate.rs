use serde_json::Value;

pub fn url_encode(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len() * 3);
    for b in input.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(b as char);
            }
            b' ' => encoded.push_str("%20"),
            _ => {
                encoded.push_str(&format!("%{:02X}", b));
            }
        }
    }
    encoded
}

fn translate_chunk_google(text: &str) -> Result<String, String> {
    let encoded = url_encode(text);
    let url = format!(
        "https://clients5.google.com/translate_a/t?client=dict-chrome-ex&sl=en&tl=ru&q={}",
        encoded
    );

    let agent = ureq::Agent::new_with_config(ureq::config::Config::default());
    let mut response = agent.get(&url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .call()
        .map_err(|e| format!("Google Translate HTTP error: {}", e))?;

    let body = response.body_mut().read_to_string()
        .map_err(|e| format!("Google Translate read error: {}", e))?;

    let json: Value = serde_json::from_str(&body)
        .map_err(|e| format!("Google Translate JSON parse error: {}", e))?;

    if let Some(arr) = json.as_array() {
        let mut result = String::new();
        for item in arr {
            if let Some(s) = item.as_str() {
                result.push_str(s);
            }
        }
        if !result.trim().is_empty() {
            return Ok(result);
        }
    } else if let Some(s) = json.as_str() {
        return Ok(s.to_string());
    }

    Err("Не удалось распарсить ответ Google Translate".to_string())
}

fn translate_chunk_mymemory(text: &str) -> Result<String, String> {
    let encoded = url_encode(text);
    let url = format!(
        "https://api.mymemory.translated.net/get?q={}&langpair=en|ru",
        encoded
    );

    let agent = ureq::Agent::new_with_config(ureq::config::Config::default());
    let mut response = agent.get(&url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .call()
        .map_err(|e| format!("MyMemory HTTP error: {}", e))?;

    let body = response.body_mut().read_to_string()
        .map_err(|e| format!("MyMemory read error: {}", e))?;

    let json: Value = serde_json::from_str(&body)
        .map_err(|e| format!("MyMemory JSON parse error: {}", e))?;

    if let Some(translated) = json["responseData"]["translatedText"].as_str() {
        if !translated.trim().is_empty() {
            return Ok(translated.to_string());
        }
    }

    Err("Не удалось распарсить ответ MyMemory".to_string())
}

fn translate_single_chunk(text: &str) -> String {
    if text.trim().is_empty() {
        return text.to_string();
    }

    // Try Google Translate first
    if let Ok(res) = translate_chunk_google(text) {
        return res;
    }

    // Try MyMemory fallback
    if let Ok(res) = translate_chunk_mymemory(text) {
        return res;
    }

    // If both fail, return original text
    text.to_string()
}

pub fn translate_to_russian(text: &str) -> String {
    if text.trim().is_empty() {
        return text.to_string();
    }

    let lines: Vec<&str> = text.lines().collect();
    let mut translated_lines = Vec::with_capacity(lines.len());
    let mut current_chunk = String::new();

    for line in lines {
        // If line is empty or markdown separator, flush chunk and add line as is
        if line.trim().is_empty() || line.starts_with("---") || line.starts_with("***") {
            if !current_chunk.is_empty() {
                translated_lines.push(translate_single_chunk(&current_chunk));
                current_chunk.clear();
            }
            translated_lines.push(line.to_string());
            continue;
        }

        // If accumulating makes chunk too long (> 1200 chars), flush
        if current_chunk.len() + line.len() > 1200 {
            translated_lines.push(translate_single_chunk(&current_chunk));
            current_chunk.clear();
        }

        if !current_chunk.is_empty() {
            current_chunk.push('\n');
        }
        current_chunk.push_str(line);
    }

    if !current_chunk.is_empty() {
        translated_lines.push(translate_single_chunk(&current_chunk));
    }

    translated_lines.join("\n")
}
