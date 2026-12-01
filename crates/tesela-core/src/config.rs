// SPDX-License-Identifier: GPL-3.0-only
//! Versioned JSON config with migrations and atomic writes (C-14).
//! The only I/O in core; confined to `load_or_default` and `atomic_write`.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::controller::DetectionMode;
use crate::layout::Layout;

pub const CURRENT_VERSION: u64 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub version: u64,
    pub active_layout: String,
    pub layouts: Vec<Layout>,
    pub autostart: bool,
    /// Added after v1 shipped: missing in older files, defaults to manual Alt+drag.
    #[serde(default = "default_mode")]
    pub detection_mode: DetectionMode,
}

fn default_mode() -> DetectionMode {
    DetectionMode::ManualAlt
}

impl Default for AppConfig {
    fn default() -> Self {
        let layout = Layout::default();
        Self {
            version: CURRENT_VERSION,
            active_layout: layout.name.clone(),
            layouts: vec![layout],
            autostart: false,
            detection_mode: DetectionMode::ManualAlt,
        }
    }
}

#[derive(Debug)]
pub enum ConfigError {
    /// File written by a newer Tesela; never overwritten.
    TooNew(u64),
    Io(std::io::Error),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooNew(v) => write!(f, "config version {v} is newer than supported"),
            Self::Io(e) => write!(f, "config I/O error: {e}"),
        }
    }
}

impl From<std::io::Error> for ConfigError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// v0 (no `version`) stored `snap_radius` at the top level; v1 moved it into each layout.
fn v0_to_v1(v: &mut Value) {
    let radius = v
        .get("snap_radius")
        .and_then(Value::as_f64)
        .unwrap_or(150.0);
    if let Some(obj) = v.as_object_mut() {
        obj.remove("snap_radius");
        if let Some(Value::Array(layouts)) = obj.get_mut("layouts") {
            for l in layouts {
                if let Some(o) = l.as_object_mut() {
                    o.entry("snap_radius").or_insert(json!(radius));
                }
            }
        }
        obj.insert("version".into(), json!(1));
    }
}

/// Migrate a parsed config to `CURRENT_VERSION`, then deserialize it.
pub fn migrate(mut v: Value) -> Result<AppConfig, ConfigError> {
    // A present but non-integer version came from something newer: never treat it as v0.
    let version = match v.get("version") {
        None => 0,
        Some(x) => x.as_u64().unwrap_or(u64::MAX),
    };
    if version > CURRENT_VERSION {
        return Err(ConfigError::TooNew(version));
    }
    if version < 1 {
        v0_to_v1(&mut v);
    }
    let mut cfg: AppConfig = serde_json::from_value(v)
        .map_err(|e| ConfigError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;
    cfg.validate();
    Ok(cfg)
}

impl AppConfig {
    /// Sanitize layouts, guarantee at least one, and point `active_layout` at an existing one.
    pub fn validate(&mut self) {
        self.layouts.iter_mut().for_each(Layout::sanitize);
        if self.layouts.is_empty() {
            self.layouts.push(Layout::default());
        }
        if !self.layouts.iter().any(|l| l.name == self.active_layout) {
            self.active_layout = self.layouts[0].name.clone();
        }
    }
}

/// Missing file: defaults. Corrupt file: moved to a unique `.bak`, defaults.
/// Newer version: error, file untouched.
pub fn load_or_default(path: &Path) -> Result<AppConfig, ConfigError> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(AppConfig::default()),
        Err(e) => return Err(e.into()),
    };
    if let Ok(v) = serde_json::from_str::<Value>(&text) {
        match migrate(v) {
            Ok(c) => return Ok(c),
            Err(e @ ConfigError::TooNew(_)) => return Err(e),
            Err(_) => {}
        }
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut bak = path.as_os_str().to_owned();
    bak.push(format!(".{stamp}.bak"));
    fs::rename(path, PathBuf::from(bak))?;
    Ok(AppConfig::default())
}

/// Write to a temp file in the same directory, fsync, then rename over the target.
pub fn atomic_write(path: &Path, cfg: &AppConfig) -> Result<(), ConfigError> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let text = serde_json::to_string_pretty(cfg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tesela-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn roundtrip() {
        let d = dir("rt");
        let p = d.join("config.json");
        let c = AppConfig {
            autostart: true,
            ..AppConfig::default()
        };
        atomic_write(&p, &c).unwrap();
        assert_eq!(load_or_default(&p).unwrap(), c);
        assert!(!d.join("config.json.tmp").exists());
    }

    #[test]
    fn overwrite_replaces_existing() {
        let d = dir("ow");
        let p = d.join("config.json");
        atomic_write(&p, &AppConfig::default()).unwrap();
        let c = AppConfig {
            active_layout: "Other".into(),
            layouts: vec![Layout {
                name: "Other".into(),
                ..Layout::default()
            }],
            ..AppConfig::default()
        };
        atomic_write(&p, &c).unwrap();
        assert_eq!(load_or_default(&p).unwrap().active_layout, "Other");
    }

    #[test]
    fn missing_file_gives_defaults() {
        let d = dir("missing");
        assert_eq!(
            load_or_default(&d.join("nope.json")).unwrap(),
            AppConfig::default()
        );
    }

    #[test]
    fn v0_migrates_snap_radius_into_layouts() {
        let mut l = serde_json::to_value(Layout::default()).unwrap();
        l.as_object_mut().unwrap().remove("snap_radius");
        let v0 = json!({
            "active_layout": "Default", "layouts": [l],
            "autostart": false, "snap_radius": 222.0
        });
        let c = migrate(v0).unwrap();
        assert_eq!(c.version, 1);
        assert_eq!(c.layouts[0].snap_radius, 222.0);
    }

    #[test]
    fn newer_version_errors_and_file_is_untouched() {
        let d = dir("new");
        let p = d.join("config.json");
        fs::write(&p, r#"{"version": 99}"#).unwrap();
        assert!(matches!(load_or_default(&p), Err(ConfigError::TooNew(99))));
        assert_eq!(fs::read_to_string(&p).unwrap(), r#"{"version": 99}"#);
    }

    #[test]
    fn non_integer_version_is_too_new_not_v0() {
        assert!(matches!(
            migrate(json!({"version": 2.0})),
            Err(ConfigError::TooNew(_))
        ));
        assert!(matches!(
            migrate(json!({"version": "2"})),
            Err(ConfigError::TooNew(_))
        ));
    }

    #[test]
    fn validate_repairs_dangling_active_layout() {
        let mut c = AppConfig {
            active_layout: "gone".into(),
            layouts: vec![],
            ..AppConfig::default()
        };
        c.validate();
        assert_eq!(c.active_layout, "Default");
    }

    #[test]
    fn corrupt_file_is_backed_up() {
        let d = dir("bad");
        let p = d.join("config.json");
        fs::write(&p, "{ not json").unwrap();
        assert_eq!(load_or_default(&p).unwrap(), AppConfig::default());
        let baks = fs::read_dir(&d)
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".bak")
            })
            .count();
        assert_eq!(baks, 1);
        assert!(!p.exists());
    }
}
