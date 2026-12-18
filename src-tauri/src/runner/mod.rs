use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppProfile {
    pub id: String,
    pub name: String,
    pub executable_path: String,
    pub memory_target: String,
    pub extra_args: String,
    pub headless: bool,
    pub wayland_pointer_lock: bool,
    pub strict_plugin_sha256: bool,
    pub custom_cache_dir: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltCommand {
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

/// Validates and builds safe CLI arguments and environment overrides for `al-run`.
pub fn build_al_run_command(
    profile: &AppProfile,
    safe_mode: bool,
    plugins_enabled: bool,
    plugins_dir: &str,
) -> Result<BuiltCommand, String> {
    let exe = profile.executable_path.trim();
    if exe.is_empty() {
        return Err("executable path cannot be empty".to_owned());
    }
    if exe.chars().any(|c| c.is_control()) {
        return Err("executable path contains control characters".to_owned());
    }
    if profile.extra_args.chars().any(|c| c.is_control()) {
        return Err("extra arguments contain control characters".to_owned());
    }
    if profile.custom_cache_dir.chars().any(|c| c.is_control()) {
        return Err("custom cache folder contains control characters".to_owned());
    }

    let mut args = vec!["--exec".to_owned(), exe.to_owned()];

    if profile.headless {
        args.push("--no-gpu".to_owned());
    }

    let trimmed_extra = profile.extra_args.trim();
    if !trimmed_extra.is_empty() {
        args.push("--guest-args".to_owned());
        args.push(trimmed_extra.to_owned());
    }

    if !safe_mode && plugins_enabled {
        args.push("--enable-plugins".to_owned());
        let pdir = plugins_dir.trim();
        if !pdir.is_empty() {
            args.push("--plugins-dir".to_owned());
            args.push(pdir.to_owned());
        }
        if profile.strict_plugin_sha256 {
            args.push("--plugins-strict".to_owned());
        }
    }

    let mut env = BTreeMap::new();
    env.insert(
        "AL_MEMORY_TARGET".to_owned(),
        if profile.memory_target == "off" {
            "off".to_owned()
        } else {
            "auto80".to_owned()
        },
    );
    if profile.wayland_pointer_lock {
        env.insert("AL_WAYLAND_POINTER_LOCK".to_owned(), "1".to_owned());
    }
    let cache = profile.custom_cache_dir.trim();
    if !cache.is_empty() {
        env.insert("AL_SHADER_CACHE_DIR".to_owned(), cache.to_owned());
    }

    Ok(BuiltCommand { args, env })
}

/// Maps UI test kind strings to `al-run` CLI arguments.
pub fn build_test_args(kind: &str) -> Result<Vec<&'static str>, String> {
    match kind {
        "quick" => Ok(vec!["--quick-test"]),
        "benchmark" => Ok(vec!["--compat-report"]),
        "soak" => Ok(vec!["--full-test"]),
        other => Err(format!("unknown test kind `{other}`")),
    }
}

#[derive(Default, Clone)]
pub struct ProcessTracker {
    active_pid: Arc<Mutex<Option<u32>>>,
}

impl ProcessTracker {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn spawn_piped(&self, bin: &str, args: &[&str]) -> Result<Child, String> {
        let child = Command::new(bin)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("failed to start `{bin}`: {e}"))?;

        if let Ok(mut guard) = self.active_pid.lock() {
            *guard = Some(child.id());
        }
        Ok(child)
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.active_pid.lock() {
            *guard = None;
        }
    }

    pub fn cancel_active(&self) -> Result<(), String> {
        let pid = self
            .active_pid
            .lock()
            .map_err(|_| "process tracker lock poisoned".to_owned())?
            .take();

        if let Some(pid) = pid {
            #[cfg(windows)]
            {
                let _ = Command::new("taskkill")
                    .args(["/PID", &pid.to_string(), "/T", "/F"])
                    .status();
            }
            #[cfg(not(windows))]
            {
                let _ = Command::new("kill")
                    .args(["-TERM", &pid.to_string()])
                    .status();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_profile() -> AppProfile {
        AppProfile {
            id: "test".to_owned(),
            name: "Test App".to_owned(),
            executable_path: "LayerBench.exe".to_owned(),
            memory_target: "auto80".to_owned(),
            extra_args: "--frames 120".to_owned(),
            headless: true,
            wayland_pointer_lock: true,
            strict_plugin_sha256: true,
            custom_cache_dir: "D:\\cache".to_owned(),
        }
    }

    #[test]
    fn builds_safe_mode_without_plugin_flags() {
        let p = sample_profile();
        let cmd = build_al_run_command(&p, true, true, "./plugins").expect("valid");
        assert_eq!(
            cmd.args,
            vec![
                "--exec",
                "LayerBench.exe",
                "--no-gpu",
                "--guest-args",
                "--frames 120"
            ]
        );
        assert!(!cmd.args.iter().any(|a| a.contains("plugin")));
        assert_eq!(
            cmd.env.get("AL_MEMORY_TARGET").map(String::as_str),
            Some("auto80")
        );
        assert_eq!(
            cmd.env.get("AL_WAYLAND_POINTER_LOCK").map(String::as_str),
            Some("1")
        );
    }

    #[test]
    fn builds_normal_mode_with_strict_plugins() {
        let p = sample_profile();
        let cmd = build_al_run_command(&p, false, true, "./plugins").expect("valid");
        assert!(cmd.args.contains(&"--enable-plugins".to_owned()));
        assert!(cmd.args.contains(&"--plugins-dir".to_owned()));
        assert!(cmd.args.contains(&"--plugins-strict".to_owned()));
    }

    #[test]
    fn rejects_empty_or_control_chars() {
        let mut p = sample_profile();
        p.executable_path = String::new();
        assert!(build_al_run_command(&p, false, false, "./plugins").is_err());

        p.executable_path = "app.exe\n--evil".to_owned();
        assert!(build_al_run_command(&p, false, false, "./plugins").is_err());
    }

    #[test]
    fn maps_test_kinds() {
        assert_eq!(build_test_args("quick").unwrap(), vec!["--quick-test"]);
        assert_eq!(
            build_test_args("benchmark").unwrap(),
            vec!["--compat-report"]
        );
        assert_eq!(build_test_args("soak").unwrap(), vec!["--full-test"]);
        assert!(build_test_args("unknown").is_err());
    }
}
