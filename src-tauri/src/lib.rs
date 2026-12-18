pub mod catalog;
pub mod hardware;
pub mod plugins;
pub mod profiles;
pub mod reports;
pub mod runner;
pub mod updater;

#[cfg(feature = "desktop")]
mod desktop_app {
    use crate::catalog::{self, RemoteCatalog};
    use crate::hardware::{self, HardwareStatus};
    use crate::plugins::{self, InstalledPlugin, RepoValidationResult};
    use crate::profiles::{self, LauncherSettings};
    use crate::reports::{self, ReportEntry};
    use crate::runner::{self, AppProfile, ProcessTracker};
    use crate::updater::{self, UpdateCheckResult};
    use serde::Serialize;
    use std::fs;
    use std::io::{BufRead, BufReader};
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::Mutex;
    use tauri::{AppHandle, Emitter, Manager, State};

    struct LauncherState {
        tracker: ProcessTracker,
        settings: Mutex<LauncherSettings>,
        config_dir: PathBuf,
    }

    #[derive(Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    struct TestProgressPayload {
        progress: u32,
        total: u32,
        line: String,
    }

    #[derive(Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    struct TestFinishedPayload {
        ok: bool,
        summary_title: String,
        summary_detail: String,
        report_file: Option<String>,
    }

    fn settings_file(state: &LauncherState) -> PathBuf {
        state.config_dir.join("settings.json")
    }

    fn profiles_file(state: &LauncherState) -> PathBuf {
        state.config_dir.join("profiles.json")
    }

    fn current_settings(state: &LauncherState) -> LauncherSettings {
        state.settings.lock().map(|g| g.clone()).unwrap_or_default()
    }

    #[tauri::command]
    fn get_hardware_status(state: State<'_, LauncherState>) -> HardwareStatus {
        let cfg = current_settings(&state);
        hardware::probe_hardware(&cfg.al_run_path, None)
    }

    #[tauri::command]
    fn locate_layerbench() -> Option<String> {
        rfd::FileDialog::new()
            .add_filter("Executable", &["exe", ""])
            .pick_file()
            .map(|p| p.display().to_string())
    }

    #[tauri::command]
    fn start_test(
        app: AppHandle,
        state: State<'_, LauncherState>,
        kind: String,
    ) -> Result<(), String> {
        let cfg = current_settings(&state);
        let args = runner::build_test_args(&kind)?;
        let tracker = state.tracker.clone();
        let al_run = cfg.al_run_path.clone();

        std::thread::spawn(move || {
            let mut child = match tracker.spawn_piped(&al_run, &args) {
                Ok(c) => c,
                Err(err) => {
                    let _ = app.emit(
                        "test-finished",
                        TestFinishedPayload {
                            ok: false,
                            summary_title: "Test failed to start".to_owned(),
                            summary_detail: err,
                            report_file: None,
                        },
                    );
                    return;
                }
            };

            let mut step = 0u32;
            if let Some(stdout) = child.stdout.take() {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    step = (step + 8).min(100);
                    let _ = app.emit(
                        "test-progress",
                        TestProgressPayload {
                            progress: step,
                            total: 102,
                            line,
                        },
                    );
                }
            }

            let status = child.wait();
            tracker.clear();
            let ok = matches!(status, Ok(s) if s.success());
            let report_file = match kind.as_str() {
                "quick" => Some("hardware-report.md".to_owned()),
                "benchmark" => Some("layerbench-report.json".to_owned()),
                "soak" => Some("gpu-soak.json".to_owned()),
                _ => None,
            };
            let _ = app.emit(
                "test-finished",
                TestFinishedPayload {
                    ok,
                    summary_title: if ok {
                        "Test completed".to_owned()
                    } else {
                        "Test exited with errors".to_owned()
                    },
                    summary_detail: if ok {
                        "Saved in reports/".to_owned()
                    } else {
                        "Check Run log for details.".to_owned()
                    },
                    report_file,
                },
            );
        });

        Ok(())
    }

    #[tauri::command]
    fn cancel_test(state: State<'_, LauncherState>) -> Result<(), String> {
        state.tracker.cancel_active()
    }

    #[tauri::command]
    fn load_profiles(state: State<'_, LauncherState>) -> Vec<AppProfile> {
        profiles::load_profiles(&profiles_file(&state))
    }

    #[tauri::command]
    fn save_profiles(
        state: State<'_, LauncherState>,
        profiles_list: Vec<AppProfile>,
    ) -> Result<(), String> {
        profiles::save_profiles(&profiles_file(&state), &profiles_list)
    }

    #[tauri::command]
    fn browse_executable() -> Option<String> {
        rfd::FileDialog::new()
            .add_filter("Windows / Linux Executable", &["exe", ""])
            .pick_file()
            .map(|p| p.display().to_string())
    }

    #[tauri::command]
    fn launch_app(
        state: State<'_, LauncherState>,
        profile: AppProfile,
        safe_mode: bool,
    ) -> Result<String, String> {
        let cfg = current_settings(&state);
        let effective_safe = safe_mode || cfg.always_safe_mode;
        let plugins_enabled = !effective_safe
            && plugins::list_installed_plugins(PathBuf::from(&cfg.plugins_dir).as_path())
                .map(|v| v.iter().any(|p| p.enabled))
                .unwrap_or(false);

        let built = runner::build_al_run_command(
            &profile,
            effective_safe,
            plugins_enabled,
            &cfg.plugins_dir,
        )?;

        let mut cmd = Command::new(&cfg.al_run_path);
        cmd.args(&built.args);
        for (k, v) in &built.env {
            cmd.env(k, v);
        }
        cmd.spawn()
            .map_err(|e| format!("failed launching `{}`: {e}", cfg.al_run_path))?;

        Ok(format!(
            "Launched `{}` ({}).",
            profile.name,
            if effective_safe {
                "Safe Mode"
            } else {
                "Standard"
            }
        ))
    }

    #[tauri::command]
    fn list_plugins(state: State<'_, LauncherState>) -> Result<Vec<InstalledPlugin>, String> {
        let cfg = current_settings(&state);
        plugins::list_installed_plugins(PathBuf::from(&cfg.plugins_dir).as_path())
    }

    #[tauri::command]
    fn validate_plugin_repo_url(url: String) -> RepoValidationResult {
        match plugins::validate_plugin_repo_url(&url) {
            Ok((_host, _repo)) => RepoValidationResult {
                ok: false,
                error: Some("Could not find a valid plugin release".to_owned()),
                repo_label: None,
            },
            Err(err) => RepoValidationResult {
                ok: false,
                error: Some(err),
                repo_label: None,
            },
        }
    }

    #[tauri::command]
    fn install_local_plugin(
        state: State<'_, LauncherState>,
        kind: String,
    ) -> Result<Option<InstalledPlugin>, String> {
        let cfg = current_settings(&state);
        let plugins_dir = PathBuf::from(&cfg.plugins_dir);

        if kind == "folder" {
            let Some(folder) = rfd::FileDialog::new().pick_folder() else {
                return Ok(None);
            };
            let installed = plugins::install_plugin_from_folder(&plugins_dir, &folder)?;
            return Ok(Some(installed));
        }

        Err("Zip archive extraction requires extracting the folder first in v0.1.0; please choose the extracted plugin folder.".to_owned())
    }

    #[tauri::command]
    fn set_plugin_enabled(
        state: State<'_, LauncherState>,
        id: String,
        enabled: bool,
    ) -> Result<(), String> {
        let cfg = current_settings(&state);
        plugins::set_plugin_enabled(PathBuf::from(&cfg.plugins_dir).as_path(), &id, enabled)
    }

    #[tauri::command]
    fn uninstall_plugins(state: State<'_, LauncherState>, ids: Vec<String>) -> Result<(), String> {
        let cfg = current_settings(&state);
        plugins::uninstall_plugins(PathBuf::from(&cfg.plugins_dir).as_path(), &ids)
    }

    #[tauri::command]
    fn list_reports(state: State<'_, LauncherState>) -> Result<Vec<ReportEntry>, String> {
        let cfg = current_settings(&state);
        reports::list_reports(PathBuf::from(&cfg.reports_dir).as_path())
    }

    #[tauri::command]
    fn delete_report(state: State<'_, LauncherState>, file_name: String) -> Result<(), String> {
        let cfg = current_settings(&state);
        reports::delete_report(PathBuf::from(&cfg.reports_dir).as_path(), &file_name)
    }

    #[tauri::command]
    fn open_reports_folder(state: State<'_, LauncherState>) -> Result<(), String> {
        let cfg = current_settings(&state);
        let dir = PathBuf::from(&cfg.reports_dir);
        fs::create_dir_all(&dir).map_err(|e| format!("failed creating reports dir: {e}"))?;
        let abs =
            fs::canonicalize(&dir).map_err(|e| format!("failed resolving reports dir: {e}"))?;

        #[cfg(windows)]
        {
            Command::new("explorer")
                .arg(abs)
                .spawn()
                .map_err(|e| format!("failed opening folder: {e}"))?;
        }
        #[cfg(not(windows))]
        {
            Command::new("xdg-open")
                .arg(abs)
                .spawn()
                .map_err(|e| format!("failed opening folder: {e}"))?;
        }
        Ok(())
    }

    #[tauri::command]
    fn load_settings(state: State<'_, LauncherState>) -> LauncherSettings {
        current_settings(&state)
    }

    #[tauri::command]
    fn save_settings(
        state: State<'_, LauncherState>,
        settings: LauncherSettings,
    ) -> Result<(), String> {
        profiles::save_settings(&settings_file(&state), &settings)?;
        if let Ok(mut guard) = state.settings.lock() {
            *guard = settings;
        }
        Ok(())
    }

    #[tauri::command]
    fn fetch_remote_catalog() -> RemoteCatalog {
        catalog::fetch_catalog()
    }

    #[tauri::command]
    fn check_for_updates() -> UpdateCheckResult {
        let remote = catalog::fetch_catalog();
        updater::evaluate_catalog_updates(
            &remote,
            catalog::CURRENT_LAUNCHER_VERSION,
            updater::CURRENT_BUILD_TAG,
        )
    }

    #[tauri::command]
    fn open_external_url(url: String) -> Result<(), String> {
        let trimmed = url.trim();
        if !trimmed.starts_with("https://")
            || trimmed
                .chars()
                .any(|c| c.is_control() || matches!(c, '"' | '\'' | '&' | '|' | '<' | '>' | '^'))
        {
            return Err("only clean https:// URLs can be opened".to_owned());
        }

        #[cfg(windows)]
        {
            Command::new("rundll32.exe")
                .args(["url.dll,FileProtocolHandler", trimmed])
                .spawn()
                .map_err(|e| format!("failed opening browser: {e}"))?;
        }
        #[cfg(not(windows))]
        {
            Command::new("xdg-open")
                .arg(trimmed)
                .spawn()
                .map_err(|e| format!("failed opening browser: {e}"))?;
        }
        Ok(())
    }

    pub fn run() {
        tauri::Builder::default()
            .setup(|app| {
                let config_dir = app
                    .path()
                    .app_config_dir()
                    .unwrap_or_else(|_| PathBuf::from("."));
                let initial = profiles::load_settings(&config_dir.join("settings.json"));
                app.manage(LauncherState {
                    tracker: ProcessTracker::new(),
                    settings: Mutex::new(initial),
                    config_dir,
                });
                Ok(())
            })
            .invoke_handler(tauri::generate_handler![
                get_hardware_status,
                locate_layerbench,
                start_test,
                cancel_test,
                load_profiles,
                save_profiles,
                browse_executable,
                launch_app,
                list_plugins,
                validate_plugin_repo_url,
                install_local_plugin,
                set_plugin_enabled,
                uninstall_plugins,
                list_reports,
                delete_report,
                open_reports_folder,
                load_settings,
                save_settings,
                fetch_remote_catalog,
                check_for_updates,
                open_external_url,
            ])
            .run(tauri::generate_context!())
            .expect("error while running AnotherLayer Launcher");
    }
}

#[cfg(feature = "desktop")]
pub fn run() {
    desktop_app::run();
}
