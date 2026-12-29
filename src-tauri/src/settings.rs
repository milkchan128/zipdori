use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const RECENT_LIMIT: usize = 8;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Double-click extracts right away instead of showing the contents.
    pub extract_on_open: bool,
    pub open_folder_after: bool,
    pub keep_recent: bool,
    pub auto_update: bool,
    /// "auto", "ko" or "en"
    pub language: String,
    pub asked_default_app: bool,
    /// Unix seconds
    pub last_update_check: u64,
    pub recent: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            extract_on_open: false,
            open_folder_after: false,
            keep_recent: true,
            auto_update: true,
            language: "auto".into(),
            asked_default_app: false,
            last_update_check: 0,
            recent: Vec::new(),
        }
    }
}

pub struct Store {
    file: PathBuf,
    value: Mutex<Settings>,
}

impl Store {
    pub fn load() -> Self {
        let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        Self::load_from(base.join("zipdori").join("settings.json"))
    }

    fn load_from(file: PathBuf) -> Self {
        let value = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { file, value: Mutex::new(value) }
    }

    pub fn get(&self) -> Settings {
        self.value.lock().unwrap().clone()
    }

    pub fn update(&self, change: impl FnOnce(&mut Settings)) -> Settings {
        let mut value = self.value.lock().unwrap();
        change(&mut value);
        if !value.keep_recent {
            value.recent.clear();
        }
        let _ = self.save(&value);
        value.clone()
    }

    fn save(&self, value: &Settings) -> std::io::Result<()> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Replacing in one step keeps the old settings if this is interrupted.
        let temp = self.file.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&temp, serde_json::to_vec_pretty(value)?)?;
        std::fs::rename(temp, &self.file)
    }

    pub fn add_recent(&self, path: &Path) {
        self.update(|s| {
            if s.keep_recent {
                s.recent.retain(|p| p != path);
                s.recent.insert(0, path.to_path_buf());
                s.recent.truncate(RECENT_LIMIT);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_limits_recent() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x/settings.json");
        let s = Store::load_from(file.clone());
        for i in 0..12 {
            s.add_recent(Path::new(&format!("{i}.zip")));
        }
        s.add_recent(Path::new("7.zip"));
        let again = Store::load_from(file.clone()).get();
        assert_eq!(again.recent.len(), RECENT_LIMIT);
        assert_eq!(again.recent[0], Path::new("7.zip"));
        assert!(s.update(|v| v.keep_recent = false).recent.is_empty());
        std::fs::write(&file, "broken").unwrap();
        assert_eq!(Store::load_from(file).get(), Settings::default());
    }
}
