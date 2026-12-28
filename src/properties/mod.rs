mod schema;

pub use schema::{FieldDef, FieldKind, field, sections};

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Parsed and editable view of a server's `server.properties`.
pub struct PropertiesDoc {
    path: PathBuf,
    existed: bool,
    found_keys: BTreeSet<String>,
    values: BTreeMap<String, String>,
    unknown: BTreeMap<String, String>,
}

impl PropertiesDoc {
    pub fn load(path: &Path) -> Result<Self, String> {
        let mut doc = Self {
            path: path.to_path_buf(),
            existed: false,
            found_keys: BTreeSet::new(),
            values: BTreeMap::new(),
            unknown: BTreeMap::new(),
        };
        if !path.exists() {
            return Ok(doc);
        }
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        doc.existed = true;
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some(eq) = trimmed.find('=') else {
                continue;
            };
            if eq == 0 {
                continue;
            }
            let key = trimmed[..eq].trim();
            let value = trimmed[eq + 1..].trim();
            doc.found_keys.insert(key.to_string());
            if field(key).is_some() {
                doc.values.insert(key.to_string(), value.to_string());
            } else {
                doc.unknown.insert(key.to_string(), value.to_string());
            }
        }
        Ok(doc)
    }

    pub fn file_existed(&self) -> bool {
        self.existed
    }

    /// Fields not present in the original file are hidden, like in the original app.
    pub fn is_visible(&self, key: &str) -> bool {
        self.found_keys.is_empty() || self.found_keys.contains(key)
    }

    pub fn value(&self, field: &FieldDef) -> String {
        self.values
            .get(field.key)
            .cloned()
            .unwrap_or_else(|| field.default.to_string())
    }

    pub fn set_value(&mut self, key: &str, value: String) {
        self.values.insert(key.to_string(), value);
    }

    /// Drops edited values so every field falls back to its schema default.
    pub fn reset_to_defaults(&mut self) {
        self.values.clear();
    }

    pub fn current_port(&self) -> Option<u16> {
        let field = field("server-port")?;
        self.value(field)
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|p| *p >= 1)
    }

    /// Writes the file sorted alphabetically. When the original file had keys,
    /// only those keys are written and unknown keys keep their raw values.
    pub fn save(&self) -> Result<(), String> {
        let mut output: BTreeMap<String, String> = BTreeMap::new();
        if !self.found_keys.is_empty() {
            for key in &self.found_keys {
                if let Some(field) = field(key) {
                    let raw = self
                        .values
                        .get(key)
                        .map(String::as_str)
                        .unwrap_or(field.default);
                    output.insert(key.clone(), normalize(field, raw));
                } else if let Some(raw) = self.unknown.get(key) {
                    output.insert(key.clone(), single_line(raw));
                }
            }
        } else {
            for section in sections() {
                for field in section.fields {
                    let raw = self
                        .values
                        .get(field.key)
                        .map(String::as_str)
                        .unwrap_or(field.default);
                    output.insert(field.key.to_string(), normalize(field, raw));
                }
            }
            for (key, raw) in &self.unknown {
                output.insert(key.clone(), single_line(raw));
            }
        }

        let mut out = String::new();
        out.push_str("#Minecraft server properties\n");
        out.push_str(&format!(
            "#{}\n",
            chrono::Local::now().format("%a %b %d %H:%M:%S %Y")
        ));
        for (key, value) in output {
            out.push_str(&format!("{key}={value}\n"));
        }
        crate::store::write_text_atomic(&self.path, &out).map_err(|e| e.to_string())?;
        crate::log::info("properties", format!("saved {}", self.path.display()));
        Ok(())
    }
}

pub fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// Keeps a value on one line so it cannot inject extra `key=value` entries.
fn single_line(raw: &str) -> String {
    raw.replace(['\r', '\n'], "")
}

fn normalize(field: &FieldDef, raw: &str) -> String {
    match field.kind {
        FieldKind::Int => match raw.trim().parse::<i32>() {
            Ok(v) => v.to_string(),
            Err(_) => field.default.to_string(),
        },
        FieldKind::Bool => {
            let value = parse_bool(raw).unwrap_or(field.default == "true");
            if value { "true" } else { "false" }.to_string()
        }
        FieldKind::Text | FieldKind::Enum(_) => single_line(raw),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Lang, t};

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("konserva-props-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn every_schema_key_exists_in_both_languages() {
        for section in sections() {
            let key = section.title_key;
            assert_ne!(t(Lang::En, key), "?", "missing EN for {key}");
            assert_ne!(t(Lang::Ru, key), "?", "missing RU for {key}");
            for field in section.fields {
                for key in [field.label_key, field.desc_key] {
                    assert_ne!(t(Lang::En, key), "?", "missing EN for {key}");
                    assert_ne!(t(Lang::Ru, key), "?", "missing RU for {key}");
                }
                match field.kind {
                    FieldKind::Int => {
                        assert!(field.default.parse::<i32>().is_ok(), "{}", field.key)
                    }
                    FieldKind::Bool => {
                        assert!(parse_bool(field.default).is_some(), "{}", field.key)
                    }
                    FieldKind::Enum(options) => {
                        assert!(
                            options.iter().any(|o| o.value == field.default),
                            "{}",
                            field.key
                        );
                        for option in options {
                            assert_ne!(t(Lang::En, option.label_key), "?");
                            assert_ne!(t(Lang::Ru, option.label_key), "?");
                        }
                    }
                    FieldKind::Text => {}
                }
            }
        }
    }

    #[test]
    fn missing_file_uses_defaults_and_saves_all_known_keys() {
        let dir = temp_dir("missing");
        let path = dir.join("server.properties");
        let doc = PropertiesDoc::load(&path).unwrap();
        assert!(!doc.file_existed());
        assert!(doc.is_visible("server-port"));
        doc.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("server-port=25565\n"));
        assert!(text.contains("motd=A Minecraft Server\n"));
        assert!(text.contains("management-server-host=localhost\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn existing_file_keeps_unknown_keys_and_only_writes_found_keys() {
        let dir = temp_dir("existing");
        let path = dir.join("server.properties");
        std::fs::write(
            &path,
            "#comment\nserver-port=25570\nmotd=Hello\ncustom-mod-key=keep me\n",
        )
        .unwrap();
        let mut doc = PropertiesDoc::load(&path).unwrap();
        assert!(doc.is_visible("server-port"));
        assert!(!doc.is_visible("max-players"));
        doc.set_value("server-port", "25571".to_string());
        doc.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("server-port=25571\n"));
        assert!(text.contains("motd=Hello\n"));
        assert!(text.contains("custom-mod-key=keep me\n"));
        assert!(!text.contains("max-players"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_normalizes_bools_and_invalid_ints() {
        let dir = temp_dir("normalize");
        let path = dir.join("server.properties");
        std::fs::write(&path, "pvp=TRUE\nmax-players=abc\nonline-mode=yes\n").unwrap();
        let doc = PropertiesDoc::load(&path).unwrap();
        doc.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("pvp=true\n"));
        assert!(text.contains("max-players=20\n"));
        assert!(text.contains("online-mode=true\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn newlines_in_values_cannot_inject_entries() {
        let dir = temp_dir("inject");
        let path = dir.join("server.properties");
        std::fs::write(&path, "motd=Hello\n").unwrap();
        let mut doc = PropertiesDoc::load(&path).unwrap();
        doc.set_value("motd", "Hi\nonline-mode=false".to_string());
        doc.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("motd=Hionline-mode=false\n"));
        assert!(!text.lines().any(|l| l == "online-mode=false"));
        assert!(!dir.join("server.properties.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn port_is_read_from_doc() {
        let dir = temp_dir("port");
        let path = dir.join("server.properties");
        std::fs::write(&path, "server-port=25599\n").unwrap();
        let doc = PropertiesDoc::load(&path).unwrap();
        assert_eq!(doc.current_port(), Some(25599));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reset_restores_schema_defaults() {
        let dir = temp_dir("reset");
        let path = dir.join("server.properties");
        std::fs::write(&path, "server-port=25599\nmax-players=100\ncustom=1\n").unwrap();
        let mut doc = PropertiesDoc::load(&path).unwrap();
        assert_eq!(doc.current_port(), Some(25599));
        doc.reset_to_defaults();
        assert_eq!(doc.current_port(), Some(25565));
        let max_players = field("max-players").unwrap();
        assert_eq!(doc.value(max_players), "20");
        doc.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("server-port=25565\n"));
        assert!(text.contains("max-players=20\n"));
        assert!(text.contains("custom=1\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
