use serde::{Deserialize, Serialize};
use crate::config::Config;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubRelease {
    pub tag_name: String,
    pub name: Option<String>,
    pub body: Option<String>,
    pub html_url: String,
    pub published_at: Option<String>,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
}

pub fn fetch_releases(config: &Config) -> Result<Vec<GitHubRelease>, String> {
    let url = format!("https://api.github.com/repos/{}/releases?per_page=30", config.github_repo);
    let agent = ureq::Agent::new_with_config(ureq::config::Config::default());

    let mut request = agent.get(&url)
        .header("User-Agent", "Antigravity-Release-Monitor/1.0")
        .header("Accept", "application/vnd.github.v3+json");

    if let Some(token) = &config.github_token {
        if !token.trim().is_empty() {
            request = request.header("Authorization", &format!("Bearer {}", token.trim()));
        }
    }

    let mut response = request.call()
        .map_err(|e| format!("Ошибка HTTP-запроса к GitHub: {}", e))?;

    let status = response.status();
    if !status.is_success() {
        let err_body = response.body_mut().read_to_string().unwrap_or_default();
        return Err(format!("GitHub API вернул статус {}: {}", status.as_u16(), err_body));
    }

    let body_text = response.body_mut().read_to_string()
        .map_err(|e| format!("Ошибка чтения ответа от GitHub: {}", e))?;

    let releases: Vec<GitHubRelease> = serde_json::from_str(&body_text)
        .map_err(|e| format!("Ошибка десериализации релизов GitHub: {}", e))?;

    // Filter out drafts
    let active_releases = releases.into_iter().filter(|r| !r.draft).collect();

    Ok(active_releases)
}
