use std::collections::HashMap;
use std::time::Duration;

use chrono::{DateTime, FixedOffset, Utc};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::MODRINTH_API;
use crate::log;
use crate::mods::map_insert_ci;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ModrinthVersion {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub version_number: String,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub date_published: Option<DateTime<FixedOffset>>,
    #[serde(default)]
    pub files: Vec<ModrinthFile>,
}

impl ModrinthVersion {
    /// Primary file of the version, falling back to the first file in the list.
    pub fn primary_file(&self) -> Option<&ModrinthFile> {
        self.files
            .iter()
            .find(|f| f.primary)
            .or_else(|| self.files.first())
    }

    pub fn published_utc(&self) -> DateTime<Utc> {
        self.date_published
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or(DateTime::<Utc>::MIN_UTC)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ModrinthFile {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub hashes: ModrinthHashes,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ModrinthHashes {
    #[serde(default)]
    pub sha512: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ModrinthProject {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
}

/// Percent-encodes like `Uri.EscapeDataString`: only unreserved characters stay literal.
pub fn encode_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn encode_json_array(items: &[&str]) -> String {
    let json = serde_json::to_string(items).unwrap_or_else(|_| "[]".to_string());
    encode_component(&json)
}

async fn send_with_retry<F>(operation: &str, make_req: F) -> Option<reqwest::Response>
where
    F: Fn() -> reqwest::RequestBuilder,
{
    for attempt in 0..2 {
        match make_req().send().await {
            Ok(resp) => {
                if resp.status().is_server_error() && attempt == 0 {
                    log::warn(
                        "modrinth",
                        format!("{operation}: HTTP {}, retrying", resp.status().as_u16()),
                    );
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    continue;
                }
                return Some(resp);
            }
            Err(e) => {
                if attempt == 0 {
                    log::warn("modrinth", format!("{operation}: {e}, retrying"));
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    continue;
                }
                log::warn("modrinth", format!("{operation}: {e}"));
                return None;
            }
        }
    }
    None
}

async fn post_versions(
    client: &reqwest::Client,
    url: &str,
    body: &Value,
    operation: &str,
) -> Result<HashMap<String, ModrinthVersion>, String> {
    let Some(resp) = send_with_retry(operation, || client.post(url).json(body)).await else {
        return Err(format!("{operation}: request failed"));
    };
    let status = resp.status();
    if status == reqwest::StatusCode::GONE {
        log::warn("modrinth", "Modrinth API v2 is unavailable (410 Gone)");
        return Err("Modrinth API v2 is unavailable (410 Gone)".to_string());
    }
    if !status.is_success() {
        log::warn(
            "modrinth",
            format!("{operation}: HTTP {}", status.as_u16()),
        );
        return Err(format!("{operation}: HTTP {}", status.as_u16()));
    }
    match resp.json::<HashMap<String, ModrinthVersion>>().await {
        Ok(map) => Ok(map
            .into_iter()
            .map(|(hash, version)| (hash.to_ascii_lowercase(), version))
            .collect()),
        Err(e) => {
            log::warn("modrinth", format!("{operation}: invalid JSON: {e}"));
            Err(format!("{operation}: invalid JSON: {e}"))
        }
    }
}

pub async fn get_current_versions(
    client: &reqwest::Client,
    hashes: &[String],
) -> Result<HashMap<String, ModrinthVersion>, String> {
    if hashes.is_empty() {
        return Ok(HashMap::new());
    }
    let url = format!("{MODRINTH_API}/version_files");
    let body = json!({ "hashes": hashes, "algorithm": "sha512" });
    post_versions(client, &url, &body, "get_current_versions").await
}

pub async fn get_latest_versions(
    client: &reqwest::Client,
    hashes: &[String],
    loaders: &[&str],
    game_version: &str,
    version_types: &[&str],
) -> Result<HashMap<String, ModrinthVersion>, String> {
    if hashes.is_empty() {
        return Ok(HashMap::new());
    }
    let url = format!("{MODRINTH_API}/version_files/update");
    let body = json!({
        "hashes": hashes,
        "algorithm": "sha512",
        "loaders": loaders,
        "game_versions": [game_version],
        "version_types": version_types,
    });
    post_versions(client, &url, &body, "get_latest_versions").await
}

pub async fn get_projects(
    client: &reqwest::Client,
    project_ids: &[String],
) -> HashMap<String, ModrinthProject> {
    let mut result = HashMap::new();
    if project_ids.is_empty() {
        return result;
    }
    let mut unique: Vec<String> = Vec::new();
    for id in project_ids {
        if !id.is_empty() && !unique.iter().any(|u| u.eq_ignore_ascii_case(id)) {
            unique.push(id.clone());
        }
    }
    for chunk in unique.chunks(100) {
        let refs: Vec<&str> = chunk.iter().map(|s| s.as_str()).collect();
        let url = format!(
            "{MODRINTH_API}/projects?ids={}",
            encode_json_array(&refs)
        );
        let Some(resp) = send_with_retry("get_projects", || client.get(&url)).await else {
            continue;
        };
        let status = resp.status();
        if status == reqwest::StatusCode::GONE {
            log::warn("modrinth", "Modrinth API v2 is unavailable (410 Gone)");
            result.clear();
            break;
        }
        if !status.is_success() {
            log::warn("modrinth", format!("get_projects: HTTP {}", status.as_u16()));
            continue;
        }
        match resp.json::<Vec<ModrinthProject>>().await {
            Ok(projects) => {
                for project in projects {
                    if !project.id.trim().is_empty() {
                        let id = project.id.clone();
                        map_insert_ci(&mut result, &id, project);
                    }
                }
            }
            Err(e) => log::warn("modrinth", format!("get_projects: invalid JSON: {e}")),
        }
    }
    result
}

pub async fn get_project_versions(
    client: &reqwest::Client,
    project_id: &str,
    loaders: &[&str],
    game_versions: &[&str],
    version_types: &[&str],
) -> Vec<ModrinthVersion> {
    let mut query: Vec<String> = Vec::new();
    if !loaders.is_empty() {
        query.push(format!("loaders={}", encode_json_array(loaders)));
    }
    if !game_versions.is_empty() {
        query.push(format!(
            "game_versions={}",
            encode_json_array(game_versions)
        ));
    }
    if !version_types.is_empty() {
        query.push(format!("version_type={}", version_types.join(",")));
    }
    let mut url = format!(
        "{MODRINTH_API}/project/{}/version",
        encode_component(project_id)
    );
    if !query.is_empty() {
        url.push('?');
        url.push_str(&query.join("&"));
    }

    let Some(resp) = send_with_retry("get_project_versions", || client.get(&url)).await else {
        return Vec::new();
    };
    let status = resp.status();
    if status == reqwest::StatusCode::GONE {
        log::warn("modrinth", "Modrinth API v2 is unavailable (410 Gone)");
        return Vec::new();
    }
    if status == reqwest::StatusCode::NOT_FOUND {
        log::info("modrinth", format!("project {project_id} not found (404)"));
        return Vec::new();
    }
    if !status.is_success() {
        log::warn(
            "modrinth",
            format!("get_project_versions: HTTP {}", status.as_u16()),
        );
        return Vec::new();
    }
    match resp.json::<Vec<ModrinthVersion>>().await {
        Ok(versions) => versions,
        Err(e) => {
            log::warn(
                "modrinth",
                format!("get_project_versions: invalid JSON: {e}"),
            );
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_query_components() {
        assert_eq!(encode_component("[\"a\",\"b\"]"), "%5B%22a%22%2C%22b%22%5D");
        assert_eq!(encode_component("abc-_.~"), "abc-_.~");
        assert_eq!(encode_component("a b"), "a%20b");
    }

    #[test]
    fn parses_version_and_picks_primary_file() {
        let json = r#"{
            "id": "v1",
            "project_id": "p1",
            "version_number": "2.0.0",
            "version_type": "release",
            "game_versions": ["1.20.1", "1.20"],
            "date_published": "2025-01-02T03:04:05.000000Z",
            "files": [
                {"url": "https://cdn/a.jar", "filename": "a.jar", "primary": false,
                 "hashes": {"sha1": "aa", "sha512": "bb"}},
                {"url": "https://cdn/b.jar", "filename": "b.jar", "primary": true,
                 "hashes": {"sha1": "cc", "sha512": "dd"}}
            ]
        }"#;
        let version: ModrinthVersion = serde_json::from_str(json).unwrap();
        assert_eq!(version.id, "v1");
        assert_eq!(version.project_id, "p1");
        assert_eq!(version.version_number, "2.0.0");
        assert_eq!(version.game_versions, vec!["1.20.1", "1.20"]);
        assert!(version.date_published.is_some());
        let file = version.primary_file().unwrap();
        assert_eq!(file.filename, "b.jar");
        assert_eq!(file.hashes.sha512.as_deref(), Some("dd"));

        let fallback = ModrinthVersion {
            files: vec![ModrinthFile {
                filename: "only.jar".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(fallback.primary_file().unwrap().filename, "only.jar");
        assert!(ModrinthVersion::default().primary_file().is_none());
        assert_eq!(
            ModrinthVersion::default().published_utc(),
            DateTime::<Utc>::MIN_UTC
        );
    }

    #[test]
    fn parses_project_list() {
        let json = r#"[{"id":"p1","slug":"sodium","title":"Sodium"}]"#;
        let projects: Vec<ModrinthProject> = serde_json::from_str(json).unwrap();
        assert_eq!(projects[0].id, "p1");
        assert_eq!(projects[0].title, "Sodium");
    }
}
