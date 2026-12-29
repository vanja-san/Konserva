use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::log;
use crate::mods::ModItem;
use crate::mods::service::ModUpdateInfo;
use crate::paths::Paths;
use crate::store;

pub const AUTO_CHECK_TTL_HOURS: i64 = 1;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct ModMetadataCacheEntry {
    pub file_size: i64,
    pub title: String,
    pub version: String,
    pub sha512: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct ModUpdateCacheEntry {
    pub file_size: i64,
    pub update: Option<ModUpdateInfo>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct ModsCacheData {
    #[serde(with = "opt_utc")]
    pub last_updates_check_utc: Option<DateTime<Utc>>,
    pub titles: HashMap<String, ModMetadataCacheEntry>,
    pub mod_files: HashMap<String, i64>,
    pub updates: HashMap<String, ModUpdateCacheEntry>,
}

/// Serializes like System.Text.Json (UTC with `Z`, default as year 1) and
/// tolerates both C# and Rust timestamps when reading.
mod opt_utc {
    use chrono::{DateTime, Datelike, NaiveDateTime, SecondsFormat, Utc};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(
        value: &Option<DateTime<Utc>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(dt) => serializer.serialize_str(&dt.to_rfc3339_opts(SecondsFormat::Millis, true)),
            None => serializer.serialize_str("0001-01-01T00:00:00"),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<DateTime<Utc>>, D::Error> {
        let Some(text) = Option::<String>::deserialize(deserializer)? else {
            return Ok(None);
        };
        let text = text.trim();
        if text.is_empty() {
            return Ok(None);
        }
        if let Ok(dt) = DateTime::parse_from_rfc3339(text) {
            let dt = dt.with_timezone(&Utc);
            return Ok(if dt.year() <= 1 { None } else { Some(dt) });
        }
        if let Ok(naive) = NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f") {
            return Ok(if naive.year() <= 1 {
                None
            } else {
                Some(naive.and_utc())
            });
        }
        Ok(None)
    }
}

fn is_safe_server_id(server_id: &str) -> bool {
    !server_id.is_empty()
        && server_id.len() <= 128
        && server_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub fn cache_path(server_id: &str) -> PathBuf {
    let safe_id: String = if is_safe_server_id(server_id) {
        server_id.to_string()
    } else {
        server_id
            .bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_') {
                    b as char
                } else {
                    '_'
                }
            })
            .collect()
    };
    Paths::get()
        .servers_dir()
        .join("mods_cache")
        .join(format!("{safe_id}.json"))
}

pub fn load_cache(server_id: &str) -> Option<ModsCacheData> {
    let path = cache_path(server_id);
    let text = fs::read_to_string(&path).ok()?;
    match serde_json::from_str(&text) {
        Ok(data) => Some(data),
        Err(e) => {
            log::warn(
                "mods",
                format!("failed to parse mods cache {}: {e}", path.display()),
            );
            None
        }
    }
}

pub fn save_cache(server_id: &str, data: &ModsCacheData) {
    let path = cache_path(server_id);
    if let Err(e) = store::write_json_atomic(&path, data) {
        log::warn(
            "mods",
            format!("failed to save mods cache {}: {e}", path.display()),
        );
    }
}

/// True when files changed since the last check or the last check is older than the TTL.
pub fn should_auto_check(cache: &ModsCacheData, items: &[ModItem], now: DateTime<Utc>) -> bool {
    if cache.mod_files.len() != items.len() {
        return true;
    }
    for item in items {
        let clean = crate::mods::clean_file_name_key(&item.file_name).to_ascii_lowercase();
        let size = cache
            .mod_files
            .iter()
            .find(|(k, _)| crate::mods::clean_file_name_key(k).eq_ignore_ascii_case(&clean))
            .map(|(_, v)| *v);
        if size != Some(item.file_size as i64) {
            return true;
        }
    }
    let Some(last) = cache.last_updates_check_utc else {
        return true;
    };
    now.signed_duration_since(last) > chrono::Duration::hours(AUTO_CHECK_TTL_HOURS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::service::ModUpdateInfo;
    use chrono::TimeZone;

    fn item(file_name: &str, size: u64) -> ModItem {
        ModItem {
            file_name: file_name.to_string(),
            file_size: size,
            enabled: true,
            ..Default::default()
        }
    }

    #[test]
    fn cache_json_is_pascal_case_and_roundtrips() {
        let dt = Utc.with_ymd_and_hms(2026, 12, 23, 10, 30, 0).unwrap();
        let mut data = ModsCacheData {
            last_updates_check_utc: Some(dt),
            ..Default::default()
        };
        data.titles.insert(
            "mod.jar".into(),
            ModMetadataCacheEntry {
                file_size: 42,
                title: "Mod".into(),
                version: "1.0".into(),
                sha512: "abc".into(),
            },
        );
        data.mod_files.insert("mod.jar".into(), 42);
        data.updates.insert(
            "mod.jar".into(),
            ModUpdateCacheEntry {
                file_size: 42,
                update: Some(ModUpdateInfo {
                    file_path: "C:/srv/mods/mod.jar".into(),
                    current_hash: "abc".into(),
                    current_version: Some("1.0".into()),
                    version_id: "v2".into(),
                    project_id: "p1".into(),
                    latest_version: "2.0".into(),
                    download_url: "https://example.invalid/mod.jar".into(),
                    download_file_name: "mod-2.0.jar".into(),
                    latest_hash: "def".into(),
                }),
            },
        );
        let text = serde_json::to_string(&data).unwrap();
        assert!(text.contains("\"LastUpdatesCheckUtc\":\"2026-12-23T10:30:00.000Z\""));
        assert!(text.contains("\"Titles\""));
        assert!(text.contains("\"ModFiles\""));
        assert!(text.contains("\"Updates\""));
        assert!(text.contains("\"FilePath\""));
        assert!(text.contains("\"CurrentVersion\":\"1.0\""));
        let parsed: ModsCacheData = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed, data);
    }

    #[test]
    fn cache_accepts_default_and_naive_timestamps() {
        let text = r#"{
            "LastUpdatesCheckUtc": "0001-01-01T00:00:00",
            "Titles": {}, "ModFiles": {}, "Updates": {}
        }"#;
        let parsed: ModsCacheData = serde_json::from_str(text).unwrap();
        assert_eq!(parsed.last_updates_check_utc, None);

        let text = r#"{
            "LastUpdatesCheckUtc": "2026-12-23T10:30:00.1234567",
            "Titles": {}, "ModFiles": {}, "Updates": {}
        }"#;
        let parsed: ModsCacheData = serde_json::from_str(text).unwrap();
        assert!(parsed.last_updates_check_utc.is_some());

        let empty: ModsCacheData = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, ModsCacheData::default());
        let serialized = serde_json::to_string(&empty).unwrap();
        assert!(serialized.contains("\"0001-01-01T00:00:00\""));
    }

    #[test]
    fn auto_check_triggers_on_changes_or_ttl() {
        let now = Utc.with_ymd_and_hms(2026, 12, 23, 12, 0, 0).unwrap();
        let items = vec![item("a.jar", 10), item("b.jar.disabled", 20)];

        assert!(should_auto_check(&ModsCacheData::default(), &items, now));

        let mut cache = ModsCacheData {
            last_updates_check_utc: Some(now - chrono::Duration::minutes(30)),
            ..Default::default()
        };
        cache.mod_files.insert("a.jar".into(), 10);
        cache.mod_files.insert("b.jar".into(), 20);
        assert!(!should_auto_check(&cache, &items, now));

        cache.last_updates_check_utc = Some(now - chrono::Duration::minutes(61));
        assert!(should_auto_check(&cache, &items, now));

        cache.last_updates_check_utc = Some(now);
        cache.mod_files.insert("a.jar".into(), 11);
        assert!(should_auto_check(&cache, &items, now));

        cache.mod_files.insert("a.jar".into(), 10);
        cache.mod_files.remove("b.jar");
        assert!(should_auto_check(&cache, &items, now));

        cache.mod_files.insert("b.jar".into(), 20);
        assert!(!should_auto_check(&cache, &items, now));
        assert!(should_auto_check(&cache, &items[..1], now));
    }
}
