use crate::runner::AppProfile;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LauncherSettings {
    pub theme: String,
    pub language: String,
    pub core_build_label: String,
    pub al_run_path: String,
    #[serde(default)]
    pub layer_bench_path: String,
    pub reports_dir: String,
    pub plugins_dir: String,
    pub always_safe_mode: bool,
    pub share_anonymous_stats: bool,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            theme: "light".to_owned(),
            language: "English".to_owned(),
            core_build_label: "Public Alpha · Build 2".to_owned(),
            al_run_path: "al-run".to_owned(),
            layer_bench_path: String::new(),
            reports_dir: "reports".to_owned(),
            plugins_dir: "plugins".to_owned(),
            always_safe_mode: false,
            share_anonymous_stats: false,
        }
    }
}

impl LauncherSettings {
    // Older settings store the default as "reports". A shortcut can start
    // the launcher in a directory where the user cannot create files.
    pub fn resolve_default_reports(&mut self, data_dir: &Path) {
        if self.reports_dir.trim().is_empty()
            || Path::new(&self.reports_dir) == Path::new("reports")
        {
            self.reports_dir = data_dir.join("reports").display().to_string();
        }
    }
}

#[must_use]
pub fn default_profiles() -> Vec<AppProfile> {
    vec![
        AppProfile {
            id: "layerbench".to_owned(),
            name: "LayerBench v0.4.1".to_owned(),
            executable_path: "LayerBench.exe".to_owned(),
            memory_target: "auto80".to_owned(),
            extra_args: String::new(),
            headless: false,
            wayland_pointer_lock: false,
            strict_plugin_sha256: false,
            custom_cache_dir: String::new(),
        },
        AppProfile {
            id: "godot-48".to_owned(),
            name: "Godot 4.8".to_owned(),
            executable_path: "Godot_v4.8_win64.exe".to_owned(),
            memory_target: "auto80".to_owned(),
            extra_args: String::new(),
            headless: false,
            wayland_pointer_lock: false,
            strict_plugin_sha256: false,
            custom_cache_dir: String::new(),
        },
    ]
}

#[must_use]
pub fn load_profiles(path: &Path) -> Vec<AppProfile> {
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(parsed) = serde_json::from_str::<Vec<AppProfile>>(&raw) {
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }
    default_profiles()
}

pub fn save_profiles(path: &Path, profiles: &[AppProfile]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("failed creating config dir: {e}"))?;
    }
    let body = serde_json::to_string_pretty(profiles)
        .map_err(|e| format!("failed serializing profiles: {e}"))?;
    fs::write(path, body).map_err(|e| format!("failed writing profiles: {e}"))
}

#[must_use]
pub fn load_settings(path: &Path) -> LauncherSettings {
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(parsed) = serde_json::from_str::<LauncherSettings>(&raw) {
            return parsed;
        }
    }
    LauncherSettings::default()
}

pub fn save_settings(path: &Path, settings: &LauncherSettings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("failed creating config dir: {e}"))?;
    }
    let body = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("failed serializing settings: {e}"))?;
    fs::write(path, body).map_err(|e| format!("failed writing settings: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn default_and_saved_reports_use_local_data_but_custom_paths_stay_intact() {
        let data = std::env::temp_dir().join("Данные Test");
        let mut settings = LauncherSettings::default();
        for value in ["reports", "reports/", ""] {
            settings.reports_dir = value.into();
            settings.resolve_default_reports(&data);
            assert_eq!(Path::new(&settings.reports_dir), data.join("reports"));
        }
        for value in [Path::new("custom").join("reports"), data.join("other")] {
            settings.reports_dir = value.display().to_string();
            settings.resolve_default_reports(&data);
            assert_eq!(Path::new(&settings.reports_dir), value);
        }
    }

    #[test]
    fn privacy_stats_default_off_and_roundtrips() {
        let defaults = LauncherSettings::default();
        assert!(!defaults.share_anonymous_stats);

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let file = std::env::temp_dir().join(format!("al_settings_{nanos}.json"));
        save_settings(&file, &defaults).expect("save settings");
        let loaded = load_settings(&file);
        assert_eq!(loaded, defaults);
        let _ = fs::remove_file(&file);
    }

    #[test]
    fn profiles_roundtrip() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let file = std::env::temp_dir().join(format!("al_profiles_{nanos}.json"));
        let profiles = default_profiles();
        save_profiles(&file, &profiles).expect("save profiles");
        let loaded = load_profiles(&file);
        assert_eq!(loaded, profiles);
        let _ = fs::remove_file(&file);
    }
}
