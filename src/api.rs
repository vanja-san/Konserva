use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::AsyncWriteExt;

use crate::log;
use crate::model::{DownloadSource, VersionEntry};
use crate::paths::Paths;

pub const USER_AGENT: &str = concat!("Konserva/", env!("CARGO_PKG_VERSION"));
const MAX_METADATA_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;
pub const MC_MANIFEST_URL: &str = "https://launchermeta.mojang.com/mc/game/version_manifest.json";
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
/// Placeholder manifest; replace once the Rust release repository is published.
pub const UPDATE_VERSION_URL: &str =
    "https://raw.githubusercontent.com/vanja-san/Konserva.Rust/main/.github/version.json";

/// Rejects plain HTTP and loopback/private/link-local hosts (SSRF guard).
pub fn is_allowed_remote_url(raw: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(raw) else {
        return false;
    };
    if url.scheme() != "https" {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.trim_matches(['[', ']']).trim_end_matches('.');
    if let Ok(ip) = host.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => {
                !(v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.is_broadcast()
                    || v4.is_multicast())
            }
            IpAddr::V6(v6) => {
                if let Some(v4) = v6.to_ipv4_mapped() {
                    return !(v4.is_loopback()
                        || v4.is_private()
                        || v4.is_link_local()
                        || v4.is_unspecified()
                        || v4.is_broadcast()
                        || v4.is_multicast());
                }
                let first = v6.segments()[0];
                !(v6.is_loopback()
                    || v6.is_unspecified()
                    || (first & 0xfe00) == 0xfc00
                    || (first & 0xffc0) == 0xfe80)
            }
        };
    }
    let lower = host.to_ascii_lowercase();
    !(lower == "localhost" || lower.ends_with(".localhost") || lower.ends_with(".local"))
}

pub fn build_client() -> reqwest::Client {
    let redirect = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 {
            return attempt.error("too many redirects");
        }
        if !is_allowed_remote_url(attempt.url().as_str()) {
            return attempt.error("redirect to a disallowed URL");
        }
        attempt.follow()
    });
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .redirect(redirect)
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

async fn read_limited_text(resp: reqwest::Response) -> Result<String, String> {
    let mut body = Vec::new();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("err_network|{e}"))?;
        if body.len().saturating_add(chunk.len()) > MAX_METADATA_BYTES {
            return Err("err_download_too_large|response exceeds size limit".to_string());
        }
        body.extend_from_slice(&chunk);
    }
    String::from_utf8(body).map_err(|e| format!("err_server_response|{e}"))
}

pub async fn get_text(client: &reqwest::Client, url: &str) -> Result<String, String> {
    if !is_allowed_remote_url(url) {
        return Err(format!("err_network|refusing disallowed URL: {url}"));
    }
    let mut last_err = String::from("err_network|request failed");
    for attempt in 0..3 {
        match client.get(url).send().await {
            Ok(resp) if resp.status().is_success() => match read_limited_text(resp).await {
                Ok(text) => return Ok(text),
                Err(e) => last_err = e,
            },
            Ok(resp) => last_err = format!("err_network|HTTP {}", resp.status()),
            Err(e) => last_err = format!("err_network|{e}"),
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
    serde_json::from_str(&text)
        .map_err(|e| format!("err_server_response|invalid JSON from {url}: {e}"))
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
    if !cache.mc_versions.is_empty() && (0..24 * 3600).contains(&age) {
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
        .ok_or_else(|| "err_server_response|manifest has no versions".to_string())?;
    let mut out = Vec::with_capacity(list.len());
    for item in list {
        let entry = VersionEntry {
            id: item
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            kind: item
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            url: item
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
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

#[derive(Debug, Clone)]
pub struct VanillaServerDownload {
    pub url: String,
    pub sha1: String,
    pub size: u64,
}

/// Returns the server download URL plus expected SHA-1 and size.
pub async fn fetch_vanilla_server_download(
    client: &reqwest::Client,
    version_url: &str,
) -> Result<VanillaServerDownload, String> {
    let value: Value = get_json(client, version_url).await?;
    let server = value
        .pointer("/downloads/server")
        .ok_or_else(|| "err_server_response|version JSON has no server download".to_string())?;
    let url = server
        .get("url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let sha1 = server
        .get("sha1")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let size = server.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
    if url.is_empty()
        || sha1.len() != 40
        || !sha1.bytes().all(|b| b.is_ascii_hexdigit())
        || size == 0
    {
        return Err(
            "err_server_response|version JSON has incomplete server download metadata".to_string(),
        );
    }
    Ok(VanillaServerDownload { url, sha1, size })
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
            if let Some(v) = item.pointer("/loader/version").and_then(|v| v.as_str())
                && !v.is_empty()
                && !out.contains(&v.to_string())
            {
                out.push(v.to_string());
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
        .ok_or_else(|| "err_server_response|no fabric installer version".to_string())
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
        .ok_or_else(|| "err_server_response|no quilt installer".to_string())?;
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
        return Err("err_server_response|quilt installer has no url".to_string());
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
        if out.len() > 50 {
            out.drain(..out.len() - 50);
        }
        out.reverse();
        if !out.is_empty() {
            return Ok(out);
        }
    }
    let url = format!("{BMCL_API}/forge/minecraft/{mc}");
    let value: Value = get_json(client, &url).await?;
    let mut out = Vec::new();
    if let Some(list) = value.as_array() {
        for item in list {
            if let Some(v) = item.get("version").and_then(|v| v.as_str())
                && !v.is_empty()
            {
                out.push(v.to_string());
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
    let key = format!(
        "{mc}-{}",
        if recommended { "recommended" } else { "latest" }
    );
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
                if let Some(v) = item.get("version").and_then(|v| v.as_str())
                    && !v.is_empty()
                {
                    out.push(v.to_string());
                }
            }
        }
        if !out.is_empty() {
            return Ok(out);
        }
    }
    let xml_url = format!("{NEOFORGE_MAVEN}/net/neoforged/neoforge/maven-metadata.xml");
    let xml = get_text(client, &xml_url).await?;
    let prefix = neoforge_prefix(mc)
        .ok_or_else(|| "err_server_response|unsupported NeoForge version".to_string())?;
    let mut out: Vec<String> = xml_versions(&xml)
        .into_iter()
        .filter(|v| v.starts_with(&prefix))
        .collect();
    if out.len() > 50 {
        out.drain(..out.len() - 50);
    }
    out.reverse();
    Ok(out)
}

pub fn forge_installer_urls(mc: &str, ver: &str) -> [String; 2] {
    [
        format!("{FORGE_MAVEN}/net/minecraftforge/forge/{mc}-{ver}/forge-{mc}-{ver}-installer.jar"),
        format!(
            "{FORGE_MAVEN_FALLBACK}/net/minecraftforge/forge/{mc}-{ver}/forge-{mc}-{ver}-installer.jar"
        ),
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
    pub sha256: String,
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
        .ok_or_else(|| "err_server_response|unexpected Paper builds response".to_string())?;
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
        let sha256 = item
            .pointer("/downloads/server:default/checksums/sha256")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if !url.is_empty() {
            out.push(PaperBuild {
                id,
                channel,
                url,
                sha256,
            });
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
    if !is_allowed_remote_url(url) {
        return Err(format!(
            "err_network|refusing disallowed download URL: {url}"
        ));
    }
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("err_install_files|cannot create {}: {e}", parent.display()))?;
    }
    let part = part_path(dest);
    let result: Result<(), String> = async {
        let resp = client
            .get(url)
            .send()
            .await
            .map_err(|e| format!("err_network|download failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("err_network|HTTP {} for {url}", resp.status()));
        }
        let total = resp.content_length();
        if total.is_some_and(|t| t > MAX_DOWNLOAD_BYTES) {
            return Err("err_download_too_large|download exceeds size limit".to_string());
        }
        let mut file = tokio::fs::File::create(&part)
            .await
            .map_err(|e| format!("err_install_files|cannot create {}: {e}", part.display()))?;
        let mut stream = resp.bytes_stream();
        let mut downloaded: u64 = 0;
        let mut last_progress = Instant::now() - Duration::from_secs(1);
        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::Relaxed) {
                return Err("err_install_cancelled".to_string());
            }
            let chunk = chunk.map_err(|e| format!("err_network|download stream failed: {e}"))?;
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if downloaded > MAX_DOWNLOAD_BYTES {
                return Err("err_download_too_large|download exceeds size limit".to_string());
            }
            file.write_all(&chunk)
                .await
                .map_err(|e| format!("err_install_files|write failed: {e}"))?;
            let finished = total.is_some_and(|t| downloaded >= t);
            if finished || last_progress.elapsed() >= Duration::from_millis(100) {
                progress(downloaded, total);
                last_progress = Instant::now();
            }
        }
        progress(downloaded, total);
        file.flush()
            .await
            .map_err(|e| format!("err_install_files|flush failed: {e}"))?;
        file.sync_all()
            .await
            .map_err(|e| format!("err_install_files|sync failed: {e}"))?;
        drop(file);
        tokio::fs::rename(&part, dest)
            .await
            .map_err(|e| format!("err_install_files|rename failed: {e}"))?;
        Ok(())
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&part).await;
    }
    result
}

/// Checks a downloaded file against an expected SHA-1 and optional exact size.
pub async fn verify_file_sha1(
    path: &Path,
    expected_sha1: &str,
    expected_size: Option<u64>,
) -> Result<(), String> {
    let expected = expected_sha1.trim().to_ascii_lowercase();
    if expected.len() != 40 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("err_server_response|invalid expected SHA-1".to_string());
    }
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        use std::io::Read;
        let meta = std::fs::metadata(&path)
            .map_err(|e| format!("err_install_files|cannot stat file: {e}"))?;
        if let Some(size) = expected_size
            && meta.len() != size
        {
            return Err(format!(
                "err_download_corrupt|file size mismatch: expected {size}, got {}",
                meta.len()
            ));
        }
        let mut file = std::fs::File::open(&path)
            .map_err(|e| format!("err_install_files|cannot open file: {e}"))?;
        let mut hasher = sha1_smol::Sha1::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = file
                .read(&mut buf)
                .map_err(|e| format!("err_install_files|cannot read file: {e}"))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let actual = hasher.digest().to_string();
        if actual != expected {
            return Err(format!(
                "err_download_corrupt|SHA-1 mismatch: expected {expected}, got {actual}"
            ));
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("err_install_files|checksum task failed: {e}"))?
}

/// Checks a downloaded file against an expected SHA-256.
pub async fn verify_file_sha256(path: &Path, expected_sha256: &str) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let expected = expected_sha256.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("err_server_response|missing or invalid expected SHA-256".to_string());
    }
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        use std::io::Read;
        let mut file = std::fs::File::open(&path)
            .map_err(|e| format!("err_install_files|cannot open file: {e}"))?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = file
                .read(&mut buf)
                .map_err(|e| format!("err_install_files|cannot read file: {e}"))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let actual = crate::mods::service::to_hex(&hasher.finalize());
        if actual != expected {
            return Err(format!(
                "err_download_corrupt|SHA-256 mismatch: expected {expected}, got {actual}"
            ));
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("err_install_files|checksum task failed: {e}"))?
}

/// Extracts the first 40-hex SHA-1 token from a Maven `.sha1` file.
pub fn parse_sha1_text(text: &str) -> Option<String> {
    let hash = text.split_whitespace().next()?.to_ascii_lowercase();
    (hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then_some(hash)
}

/// Fetches the `.sha1` checksum that Maven repositories publish next to an artifact.
pub async fn fetch_maven_sha1(client: &reqwest::Client, url: &str) -> Option<String> {
    let text = get_text(client, &format!("{url}.sha1")).await.ok()?;
    parse_sha1_text(&text)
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
        assert!(
            old.iter()
                .any(|u| u.contains("/api/v1/installer/1.20.4-20.4.237"))
        );
        let new = neoforge_installer_urls("1.21.1", "21.1.72");
        assert!(!new.iter().any(|u| u.contains("/net/neoforged/forge/")));
    }

    #[test]
    fn rejects_non_https_and_private_hosts() {
        assert!(is_allowed_remote_url("https://example.com/file.jar"));
        assert!(!is_allowed_remote_url("http://example.com/file.jar"));
        assert!(!is_allowed_remote_url("https://127.0.0.1/file"));
        assert!(!is_allowed_remote_url("https://10.0.0.5/file"));
        assert!(!is_allowed_remote_url("https://192.168.1.1/file"));
        assert!(!is_allowed_remote_url("https://localhost/file"));
        assert!(!is_allowed_remote_url("https://localhost./file"));
        assert!(!is_allowed_remote_url("https://[::1]/file"));
        assert!(!is_allowed_remote_url("https://[::ffff:127.0.0.1]/file"));
        assert!(!is_allowed_remote_url("https://[::ffff:10.0.0.5]/file"));
        assert!(is_allowed_remote_url("https://example.com./file"));
    }

    #[test]
    fn sha1_text_parsing() {
        assert_eq!(
            parse_sha1_text("AABBCCDDEEFF00112233445566778899AABBCCDD  forge-installer.jar\n"),
            Some("aabbccddeeff00112233445566778899aabbccdd".to_string())
        );
        assert_eq!(parse_sha1_text("not-a-hash"), None);
        assert_eq!(parse_sha1_text(""), None);
    }

    #[test]
    fn fabric_urls() {
        assert!(
            fabric_server_jar_url("1.21.1", "0.16.0", "1.0.1")
                .ends_with("/v2/versions/loader/1.21.1/0.16.0/1.0.1/server/jar")
        );
        assert!(
            fabric_server_jar_url_bmcl("1.21.1", "0.16.0", "1.0.1")
                .starts_with("https://bmclapi2.bangbang93.com/fabric-meta/")
        );
    }
}
