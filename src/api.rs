use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::AsyncWriteExt;

use crate::log;
use crate::model::{DownloadSource, VersionEntry};
use crate::paths::Paths;

pub const USER_AGENT: &str = "Konserva/1.0";
pub const MC_MANIFEST_URL: &str =
    "https://launchermeta.mojang.com/mc/game/version_manifest.json";
pub const MC_MANIFEST_BMCL_URL: &str =
    "https://bmclapi2.bangbang93.com/mc/game/version_manifest.json";
pub const FABRIC_META: &str = "https://meta.fabricmc.net/v2";
pub const FABRIC_META_BMCL: &str = "https://bmclapi2.bangbang93.com/fabric-meta/v2";
pub const QUILT_META: &str = "https://meta.quiltmc.org/v3";
pub const FORGE_MAVEN: &str = "https://maven.minecraftforge.net";
pub const FORGE_MAVEN_FALLBACK: &str = "https://files.minecraftforge.net/maven";
pub const FORGE_PROMOS_URL: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
pub const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases";
pub const BMCL_API: &str = "https://bmclapi2.bangbang93.com";
pub const PAPER_API: &str = "https://fill.papermc.io/v3";
pub const MODRINTH_API: &str = "https://api.modrinth.com/v2";
pub const UPDATE_VERSION_URL: &str =
    "https://raw.githubusercontent.com/vanja-san/Konserva/master/.github/version.json";

pub fn build_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

pub async fn get_text(client: &reqwest::Client, url: &str) -> Result<String, String> {
    let mut last_err = String::from("request failed");
    for attempt in 0..3 {
        match client.get(url).send().await {
            Ok(resp) if resp.status().is_success() => match resp.text().await {
                Ok(text) => return Ok(text),
                Err(e) => last_err = e.to_string(),
            },
            Ok(resp) => last_err = format!("HTTP {}", resp.status()),
            Err(e) => last_err = e.to_string(),
        }
        if attempt < 2 {
            tokio::time::sleep(Duration::from_millis(400 * (attempt + 1) as u64)).await;
        }
    }
    Err(last_err)
}

pub async fn get_json<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    url: &str,
) -> Result<T, String> {
    let text = get_text(client, url).await?;
    serde_json::from_str(&text).map_err(|e| format!("invalid JSON from {url}: {e}"))
}

// ---------- Minecraft versions ----------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct VersionsCache {
    #[serde(default)]
    mc_versions: Vec<VersionEntry>,
    #[serde(default)]
    updated: i64,
}

pub fn load_cached_mc_versions() -> Option<Vec<VersionEntry>> {
    let path = Paths::get().versions_cache_file();
    let text = std::fs::read_to_string(path).ok()?;
    let cache: VersionsCache = serde_json::from_str(&text).ok()?;
    let age = chrono::Utc::now().timestamp() - cache.updated;
    if !cache.mc_versions.is_empty() && age >= 0 && age < 24 * 3600 {
        Some(cache.mc_versions)
    } else {
        None
    }
}

pub fn save_cached_mc_versions(versions: &[VersionEntry]) {
    let cache = VersionsCache {
        mc_versions: versions.to_vec(),
        updated: chrono::Utc::now().timestamp(),
    };
    if let Err(e) = crate::store::write_json_atomic(&Paths::get().versions_cache_file(), &cache) {
        log::warn("api", format!("failed to save versions cache: {e}"));
    }
}

pub async fn fetch_mc_versions(
    client: &reqwest::Client,
    source: DownloadSource,
) -> Result<Vec<VersionEntry>, String> {
    let primary = match source {
        DownloadSource::VanillaApi => MC_MANIFEST_URL,
        DownloadSource::Bmclapi => MC_MANIFEST_BMCL_URL,
    };
    let fallback = match source {
        DownloadSource::VanillaApi => MC_MANIFEST_BMCL_URL,
        DownloadSource::Bmclapi => MC_MANIFEST_URL,
    };
    let value: Value = match get_json(client, primary).await {
        Ok(v) => v,
        Err(e) => {
            log::warn("api", format!("manifest primary failed: {e}"));
            get_json(client, fallback).await?
        }
    };
    let list = value
        .get("versions")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "manifest has no versions".to_string())?;
    let mut out = Vec::with_capacity(list.len());
    for item in list {
        let entry = VersionEntry {
            id: item.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            kind: item.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            url: item.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            release_time: item
                .get("releaseTime")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
        };
        if !entry.id.is_empty() && !entry.url.is_empty() {
            out.push(entry);
        }
    }
    Ok(out)
}

/// Returns the `downloads.server.url` from a version JSON document.
pub async fn fetch_vanilla_server_url(
    client: &reqwest::Client,
    version_url: &str,
) -> Result<String, String> {
    let value: Value = get_json(client, version_url).await?;
    value
        .pointer("/downloads/server/url")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "version JSON has no server download".to_string())
}

// ---------- Fabric / Quilt ----------

pub async fn fetch_fabric_loaders(
    client: &reqwest::Client,
    mc: &str,
) -> Result<Vec<String>, String> {
    let url = format!("{FABRIC_META}/versions/loader/{mc}");
    let value: Value = get_json(client, &url).await?;
    let mut out = Vec::new();
    if let Some(list) = value.as_array() {
        for item in list {
            if let Some(v) = item.pointer("/loader/version").and_then(|v| v.as_str()) {
                if !v.is_empty() && !out.contains(&v.to_string()) {
                    out.push(v.to_string());
                }
            }
        }
    }
    Ok(out)
}

pub async fn fetch_fabric_installer(client: &reqwest::Client) -> Result<String, String> {
    let url = format!("{FABRIC_META}/versions/installer");
    let value: Value = get_json(client, &url).await?;
    value
        .get(0)
        .and_then(|v| v.get("version"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "no fabric installer version".to_string())
}

pub fn fabric_server_jar_url(mc: &str, loader: &str, installer: &str) -> String {
    format!("{FABRIC_META}/versions/loader/{mc}/{loader}/{installer}/server/jar")
}

pub fn fabric_server_jar_url_bmcl(mc: &str, loader: &str, installer: &str) -> String {
    format!("{FABRIC_META_BMCL}/versions/loader/{mc}/{loader}/{installer}/server/jar")
}

pub async fn fetch_quilt_loaders(
    client: &reqwest::Client,
    mc: &str,
) -> Result<Vec<String>, String> {
    let url = format!("{QUILT_META}/versions/loader/{mc}");
    let value: Value = get_json(client, &url).await?;
    let mut stable = Vec::new();
    let mut beta = Vec::new();
    if let Some(list) = value.as_array() {
        for item in list {
            if let Some(v) = item.pointer("/loader/version").and_then(|v| v.as_str()) {
                if v.is_empty() {
                    continue;
                }
                let entry = v.to_string();
                if entry.contains("-beta") || entry.contains("-alpha") {
                    if !beta.contains(&entry) {
                        beta.push(entry);
                    }
                } else if !stable.contains(&entry) {
                    stable.push(entry);
                }
            }
        }
    }
    stable.extend(beta);
    Ok(stable)
}

pub async fn fetch_quilt_installer(client: &reqwest::Client) -> Result<(String, String), String> {
    let url = format!("{QUILT_META}/versions/installer");
    let value: Value = get_json(client, &url).await?;
    let first = value
        .get(0)
        .ok_or_else(|| "no quilt installer".to_string())?;
    let url = first
        .get("url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let version = first
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if url.is_empty() {
        return Err("quilt installer has no url".to_string());
    }
    Ok((url, version))
}

// ---------- Forge / NeoForge ----------

fn xml_versions(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<version>") {
        let after = &rest[start + "<version>".len()..];
        let Some(end) = after.find("</version>") else {
            break;
        };
        out.push(after[..end].trim().to_string());
        rest = &after[end + "</version>".len()..];
    }
    out
}

pub async fn fetch_forge_versions(
    client: &reqwest::Client,
    mc: &str,
) -> Result<Vec<String>, String> {
    let xml_url = format!("{FORGE_MAVEN}/net/minecraftforge/forge/maven-metadata.xml");
    if let Ok(xml) = get_text(client, &xml_url).await {
        let prefix = format!("{mc}-");
        let mut out: Vec<String> = xml_versions(&xml)
            .into_iter()
            .filter_map(|v| v.strip_prefix(&prefix).map(|s| s.to_string()))
            .collect();
        out.truncate(50);
        if !out.is_empty() {
            return Ok(out);
        }
    }
    let url = format!("{BMCL_API}/forge/minecraft/{mc}");
    let value: Value = get_json(client, &url).await?;
    let mut out = Vec::new();
    if let Some(list) = value.as_array() {
        for item in list {
            if let Some(v) = item.get("version").and_then(|v| v.as_str()) {
                if !v.is_empty() {
                    out.push(v.to_string());
                }
            }
        }
    }
    Ok(out)
}

pub async fn fetch_forge_promo(
    client: &reqwest::Client,
    mc: &str,
    recommended: bool,
) -> Option<String> {
    let value: Value = get_json(client, FORGE_PROMOS_URL).await.ok()?;
    let key = format!("{mc}-{}", if recommended { "recommended" } else { "latest" });
    value
        .get("promos")
        .and_then(|p| p.get(&key))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

pub fn neoforge_prefix(mc: &str) -> Option<String> {
    // 1.21.1 -> 21.1. ; 1.20.4 -> 20.4.
    let rest = mc.strip_prefix("1.")?;
    let mut parts = rest.split('.');
    let minor = parts.next()?;
    let patch = parts.next().unwrap_or("0");
    Some(format!("{minor}.{patch}."))
}

pub async fn fetch_neoforge_versions(
    client: &reqwest::Client,
    mc: &str,
) -> Result<Vec<String>, String> {
    let url = format!("{BMCL_API}/neoforge/list/{mc}");
    if let Ok(value) = get_json::<Value>(client, &url).await {
        let mut out = Vec::new();
        if let Some(list) = value.as_array() {
            for item in list {
                if let Some(v) = item.get("version").and_then(|v| v.as_str()) {
                    if !v.is_empty() {
                        out.push(v.to_string());
                    }
                }
            }
        }
        if !out.is_empty() {
            return Ok(out);
        }
    }
    let xml_url = format!("{NEOFORGE_MAVEN}/net/neoforged/neoforge/maven-metadata.xml");
    let xml = get_text(client, &xml_url).await?;
    let prefix = neoforge_prefix(mc).ok_or_else(|| "unsupported NeoForge version".to_string())?;
    let mut out: Vec<String> = xml_versions(&xml)
        .into_iter()
        .filter(|v| v.starts_with(&prefix))
        .collect();
    out.truncate(50);
    Ok(out)
}

pub fn forge_installer_urls(mc: &str, ver: &str) -> [String; 2] {
    [
        format!("{FORGE_MAVEN}/net/minecraftforge/forge/{mc}-{ver}/forge-{mc}-{ver}-installer.jar"),
        format!("{FORGE_MAVEN_FALLBACK}/net/minecraftforge/forge/{mc}-{ver}/forge-{mc}-{ver}-installer.jar"),
    ]
}

pub fn neoforge_installer_urls(mc: &str, ver: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut artifacts = vec!["neoforge"];
    // Before MC 1.21 NeoForge artifacts were published under the `forge` name.
    let mc_numeric: Vec<u32> = mc
        .split('.')
        .filter_map(|p| p.parse::<u32>().ok())
        .collect();
    if mc_numeric.len() >= 2 && (mc_numeric[0] < 1 || (mc_numeric[0] == 1 && mc_numeric[1] < 21)) {
        artifacts.push("forge");
    }
    for artifact in artifacts {
        urls.push(format!(
            "{NEOFORGE_MAVEN}/net/neoforged/{artifact}/{ver}/{artifact}-{ver}-installer.jar"
        ));
    }
    urls.push(format!("{NEOFORGE_MAVEN}/api/v1/installer/{mc}-{ver}"));
    urls
}

// ---------- Paper ----------

#[derive(Debug, Clone)]
pub struct PaperBuild {
    pub id: String,
    pub channel: String,
    pub url: String,
}

pub async fn fetch_paper_builds(
    client: &reqwest::Client,
    mc: &str,
) -> Result<Vec<PaperBuild>, String> {
    let url = format!("{PAPER_API}/projects/paper/versions/{mc}/builds");
    let value: Value = get_json(client, &url).await?;
    let list = value
        .as_array()
        .or_else(|| value.get("builds").and_then(|v| v.as_array()))
        .ok_or_else(|| "unexpected Paper builds response".to_string())?;
    let mut out = Vec::new();
    for item in list {
        let id = match item.get("id") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            _ => continue,
        };
        let channel = item
            .get("channel")
            .and_then(|v| v.as_str())
            .unwrap_or("STABLE")
            .to_string();
        let url = item
            .pointer("/downloads/server:default/url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if !url.is_empty() {
            out.push(PaperBuild { id, channel, url });
        }
    }
    Ok(out)
}

// ---------- Download ----------

/// Downloads `url` to `dest` through `<dest>.part`; removes the partial file on error/cancel.
pub async fn download_file<F: FnMut(u64, Option<u64>)>(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    mut progress: F,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("err_install_cancelled".to_string());
    }
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let part = part_path(dest);
    let result: Result<(), String> = async {
        let resp = client
            .get(url)
            .send()
            .await
            .map_err(|e| format!("download failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {} for {url}", resp.status()));
        }
        let total = resp.content_length();
        let mut file = tokio::fs::File::create(&part)
            .await
            .map_err(|e| format!("cannot create {}: {e}", part.display()))?;
        let mut stream = resp.bytes_stream();
        let mut downloaded: u64 = 0;
        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::Relaxed) {
                return Err("err_install_cancelled".to_string());
            }
            let chunk = chunk.map_err(|e| format!("download stream failed: {e}"))?;
            file.write_all(&chunk)
                .await
                .map_err(|e| format!("write failed: {e}"))?;
            downloaded += chunk.len() as u64;
            progress(downloaded, total);
        }
        file.flush().await.map_err(|e| format!("flush failed: {e}"))?;
        drop(file);
        tokio::fs::rename(&part, dest)
            .await
            .map_err(|e| format!("rename failed: {e}"))?;
        Ok(())
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&part).await;
    }
    result
}

fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.as_os_str().to_os_string();
    name.push(".part");
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_version_parsing() {
        let xml = "<metadata><versioning><versions><version>1.21.1-52.0.1</version><version>1.21.1-52.0.0</version></versions></versioning></metadata>";
        assert_eq!(xml_versions(xml), vec!["1.21.1-52.0.1", "1.21.1-52.0.0"]);
    }

    #[test]
    fn neoforge_prefix_from_mc() {
        assert_eq!(neoforge_prefix("1.21.1").as_deref(), Some("21.1."));
        assert_eq!(neoforge_prefix("1.20.4").as_deref(), Some("20.4."));
        assert_eq!(neoforge_prefix("1.21").as_deref(), Some("21.0."));
    }

    #[test]
    fn neoforge_urls_include_fallback_for_old_mc() {
        let old = neoforge_installer_urls("1.20.4", "20.4.237");
        assert!(old.iter().any(|u| u.contains("/neoforge/")));
        assert!(old.iter().any(|u| u.contains("/forge/")));
        assert!(old.iter().any(|u| u.contains("/api/v1/installer/1.20.4-20.4.237")));
        let new = neoforge_installer_urls("1.21.1", "21.1.72");
        assert!(!new.iter().any(|u| u.contains("/net/neoforged/forge/")));
    }

    #[test]
    fn fabric_urls() {
        assert!(fabric_server_jar_url("1.21.1", "0.16.0", "1.0.1")
            .ends_with("/v2/versions/loader/1.21.1/0.16.0/1.0.1/server/jar"));
        assert!(fabric_server_jar_url_bmcl("1.21.1", "0.16.0", "1.0.1")
            .starts_with("https://bmclapi2.bangbang93.com/fabric-meta/"));
    }
}
