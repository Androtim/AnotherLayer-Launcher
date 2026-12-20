pub mod catalog;
pub mod hardware;
pub mod http;
pub mod installer;
pub mod plugins;
pub mod profiles;
pub mod reports;
pub mod runner;
pub mod updater;

#[cfg(feature = "desktop")]
mod desktop_app {
    use crate::catalog::{self, RemoteCatalog};
    use crate::hardware::{self, HardwareStatus};
    use crate::installer::{self, DetectedTools, InstallResult, LauncherUpdateResult};
    use crate::plugins::{self, InstalledPlugin, RepoValidationResult};
    use crate::profiles::{self, LauncherSettings};
    use crate::reports::{self, ExportBundleResult, ReportEntry};
    use crate::runner::{self, AppProfile, BenchmarkPreset, LaunchResult, ProcessTracker};
    use crate::updater::{self, UpdateCheckResult};
    use serde::Serialize;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::{atomic::AtomicBool, Arc, Mutex};
    use tauri::{AppHandle, Emitter, Manager, State};

    struct LauncherState {
        tracker: ProcessTracker,
        app_tracker: ProcessTracker,
        benchmark_busy: Arc<AtomicBool>,
        settings: Mutex<LauncherSettings>,
        config_dir: PathBuf,
        data_dir: PathBuf,
        bin_dir: PathBuf,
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

    #[derive(Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    struct InstallAndHardwarePayload {
        install: InstallResult,
        hardware: HardwareStatus,
        tools: DetectedTools,
        settings: LauncherSettings,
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

    fn detect_tools(cfg: &LauncherSettings, bin_dir: &Path) -> DetectedTools {
        installer::detect_tools(bin_dir, &cfg.al_run_path, Some(&cfg.layer_bench_path))
    }

    #[tauri::command]
    fn get_hardware_status(state: State<'_, LauncherState>) -> HardwareStatus {
        let cfg = current_settings(&state);
        let lb_opt = if cfg.layer_bench_path.trim().is_empty() {
            None
        } else {
            Some(cfg.layer_bench_path.as_str())
        };
        hardware::probe_hardware_with_bin_dir(&cfg.al_run_path, lb_opt, Some(&state.bin_dir))
    }

    #[tauri::command]
    fn detect_installed_tools(state: State<'_, LauncherState>) -> DetectedTools {
        detect_tools(&current_settings(&state), &state.bin_dir)
    }

    fn channel_badge_label(channel: &str) -> &'static str {
        match channel {
            "stable" => "Stable",
            "beta" => "Beta",
            _ => "Public Alpha",
        }
    }

    fn ensure_idle(state: &LauncherState, action: &str) -> Result<(), String> {
        if state.tracker.active_pid().is_some() || state.app_tracker.active_pid().is_some() {
            return Err(format!(
                "Cannot {action} while a test or app is currently running."
            ));
        }
        Ok(())
    }

    #[tauri::command]
    async fn install_anotherlayer_core(
        app: AppHandle,
        state: State<'_, LauncherState>,
        require_sha256: Option<bool>,
    ) -> Result<InstallAndHardwarePayload, String> {
        ensure_idle(&state, "update AnotherLayer Core")?;
        let bin_dir = state.bin_dir.clone();
        let cfg_file = settings_file(&state);
        let mut cfg = current_settings(&state);
        let requested_channel = cfg.release_channel;
        let strict_sha256 = require_sha256.unwrap_or(false);
        let app_for_emit = app.clone();
        let bin_dir_for_work = bin_dir.clone();

        let (install, effective_channel) = tauri::async_runtime::spawn_blocking(move || {
            let (target_tag, fallback_tag, effective_ch) =
                match catalog::fetch_catalog_checked(catalog::DEFAULT_CATALOG_URL) {
                    Ok(cat) => {
                        let resolved = cat.resolve_channel(requested_channel);
                        let exact = resolved.core.map(|c| c.tag);
                        (exact.clone(), exact, resolved.effective_channel)
                    }
                    Err(_) => (None, Some("build-2".to_owned()), "alpha".to_owned()),
                };
            if strict_sha256 && target_tag.is_none() {
                return Err(
                    "No verified Core build is published on the active release channel.".to_owned(),
                );
            }
            let res = installer::install_tool_from_repo_checked(
                "anotherlayer",
                "AnotherLayer",
                installer::ANOTHERLAYER_REPO,
                target_tag.as_deref(),
                fallback_tag.as_deref().or(Some("build-2")),
                strict_sha256,
                installer::al_run_binary_names(),
                &bin_dir_for_work,
                |progress| {
                    let _ = app_for_emit.emit("install-progress", progress);
                },
            )?;
            Ok::<_, String>((res, effective_ch))
        })
        .await
        .map_err(|e| format!("installer task failed: {e}"))??;

        cfg.al_run_path = install.installed_path.clone();
        cfg.installed_core_tag = install.tag.clone();
        cfg.core_build_label = format!(
            "{} · {}",
            channel_badge_label(&effective_channel),
            install.version
        );
        profiles::save_settings(&cfg_file, &cfg)?;
        if let Ok(mut guard) = state.settings.lock() {
            *guard = cfg.clone();
        }

        let lb_opt = if cfg.layer_bench_path.trim().is_empty() {
            None
        } else {
            Some(cfg.layer_bench_path.as_str())
        };
        let hardware =
            hardware::probe_hardware_with_bin_dir(&cfg.al_run_path, lb_opt, Some(&bin_dir));
        let tools = installer::detect_tools(&bin_dir, &cfg.al_run_path, lb_opt);

        Ok(InstallAndHardwarePayload {
            install,
            hardware,
            tools,
            settings: cfg,
        })
    }

    #[tauri::command]
    async fn install_layerbench(
        app: AppHandle,
        state: State<'_, LauncherState>,
    ) -> Result<InstallAndHardwarePayload, String> {
        ensure_idle(&state, "update LayerBench")?;
        let bin_dir = state.bin_dir.clone();
        let cfg_file = settings_file(&state);
        let mut cfg = current_settings(&state);
        let requested_channel = cfg.release_channel;
        let app_for_emit = app.clone();
        let bin_dir_for_work = bin_dir.clone();

        let install = tauri::async_runtime::spawn_blocking(move || {
            let target_tag = catalog::fetch_catalog_checked(catalog::DEFAULT_CATALOG_URL)
                .ok()
                .map(|c| c.resolve_channel(requested_channel).layerbench.tag);
            installer::install_tool_from_repo_checked(
                "layerbench",
                "LayerBench",
                installer::LAYERBENCH_REPO,
                target_tag.as_deref(),
                target_tag.as_deref().or(Some("v0.4.1")),
                false,
                installer::layerbench_binary_names(),
                &bin_dir_for_work,
                |progress| {
                    let _ = app_for_emit.emit("install-progress", progress);
                },
            )
        })
        .await
        .map_err(|e| format!("installer task failed: {e}"))??;

        cfg.layer_bench_path = install.installed_path.clone();
        cfg.installed_layerbench_tag = install.tag.clone();
        profiles::save_settings(&cfg_file, &cfg)?;
        if let Ok(mut guard) = state.settings.lock() {
            *guard = cfg.clone();
        }

        let hardware = hardware::probe_hardware_with_bin_dir(
            &cfg.al_run_path,
            Some(cfg.layer_bench_path.as_str()),
            Some(&bin_dir),
        );
        let tools = installer::detect_tools(
            &bin_dir,
            &cfg.al_run_path,
            Some(cfg.layer_bench_path.as_str()),
        );

        Ok(InstallAndHardwarePayload {
            install,
            hardware,
            tools,
            settings: cfg,
        })
    }

    #[tauri::command]
    async fn install_launcher_update(
        app: AppHandle,
        state: State<'_, LauncherState>,
    ) -> Result<LauncherUpdateResult, String> {
        ensure_idle(&state, "update AnotherLayer Launcher")?;
        let data_dir = state.data_dir.clone();
        let cfg = current_settings(&state);
        let requested_channel = cfg.release_channel;
        let app_for_emit = app.clone();

        let result = tauri::async_runtime::spawn_blocking(move || {
            let remote = catalog::fetch_catalog_checked(catalog::DEFAULT_CATALOG_URL)
                .map_err(|e| format!("Could not reach update catalog: {e}"))?;
            let resolved = remote.resolve_channel(requested_channel);
            let launcher_rel = resolved.launcher.ok_or_else(|| {
                format!(
                    "No Launcher release is currently published on the {} channel.",
                    channel_badge_label(&resolved.effective_channel)
                )
            })?;
            installer::install_launcher_update_for_release(&launcher_rel, &data_dir, |progress| {
                let _ = app_for_emit.emit("install-progress", progress);
            })
        })
        .await
        .map_err(|e| format!("launcher update task failed: {e}"))??;

        if result.should_exit {
            let app_to_exit = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(450));
                app_to_exit.exit(0);
            });
        }

        Ok(result)
    }

    #[tauri::command]
    fn locate_al_run(state: State<'_, LauncherState>) -> Option<String> {
        let picked = rfd::FileDialog::new()
            .add_filter("Executable", &["exe", ""])
            .pick_file()
            .map(|p| p.display().to_string())?;
        let mut cfg = current_settings(&state);
        cfg.al_run_path = picked.clone();
        let _ = profiles::save_settings(&settings_file(&state), &cfg);
        if let Ok(mut guard) = state.settings.lock() {
            *guard = cfg;
        }
        Some(picked)
    }

    #[tauri::command]
    fn locate_layerbench(state: State<'_, LauncherState>) -> Option<String> {
        let picked = rfd::FileDialog::new()
            .add_filter("LayerBench.exe", &["exe"])
            .pick_file()
            .filter(|path| installer::is_layerbench_exe(path))
            .map(|p| p.display().to_string())?;
        let mut cfg = current_settings(&state);
        cfg.layer_bench_path = picked.clone();
        let _ = profiles::save_settings(&settings_file(&state), &cfg);
        if let Ok(mut guard) = state.settings.lock() {
            *guard = cfg;
        }
        Some(picked)
    }

    #[tauri::command]
    fn start_test(
        app: AppHandle,
        state: State<'_, LauncherState>,
        kind: String,
        preset: Option<String>,
    ) -> Result<(), String> {
        let bench_preset = BenchmarkPreset::from_opt_str(preset.as_deref())?;
        let cfg = current_settings(&state);
        let tracker = state.tracker.clone();
        let busy = Arc::clone(&state.benchmark_busy);
        let data_dir = state.data_dir.clone();
        let detected = detect_tools(&cfg, &state.bin_dir);

        std::thread::spawn(move || {
            let reports_dir = Path::new(&cfg.reports_dir);
            let start = || {
                let benchmark = (kind == "benchmark")
                    .then(|| {
                        reports::BenchmarkRun::begin_with_preset(&busy, reports_dir, bench_preset)
                    })
                    .transpose()?;
                let al_run =
                    runner::resolve_al_run_path(detected.al_run_path.as_deref(), &cfg.al_run_path)?;
                let mut cmd = runner::build_test_command_with_preset(
                    &kind,
                    bench_preset,
                    &al_run,
                    detected.layer_bench_path.as_deref(),
                    benchmark
                        .as_ref()
                        .map_or(reports_dir, reports::BenchmarkRun::working_dir),
                )?;
                // Quick Check and Memory Soak write to reports/ relative to al-run's cwd.
                if benchmark.is_none() && reports_dir == data_dir.join("reports") {
                    fs::create_dir_all(&data_dir)
                        .map_err(|e| format!("Cannot create the data folder: {e}"))?;
                    cmd.current_dir(&data_dir);
                }
                let child = tracker.spawn_command_piped(cmd, &al_run.to_string_lossy())?;
                Ok::<_, String>((child, benchmark))
            };
            let (child, benchmark) = match start() {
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
            let mut done = runner::monitor_child_process(child, &tracker, |event| {
                if kind == "benchmark" {
                    if event.stream == "stdout"
                        && matches!(
                            event.line.split_whitespace().next(),
                            Some("[PASS]" | "[FAIL]")
                        )
                    {
                        step = (step + 1).min(102);
                    }
                } else if event.stream == "stdout" {
                    step = (step + 8).min(100);
                }
                let _ = app.emit(
                    "test-progress",
                    TestProgressPayload {
                        progress: step,
                        total: 102,
                        line: event.line,
                    },
                );
            });
            let report_file = match kind.as_str() {
                "quick" => Some("hardware-report.md".to_owned()),
                "benchmark" => benchmark.and_then(|run| run.finish(&mut done)),
                "soak" => Some("gpu-soak.json".to_owned()),
                _ => None,
            };
            let succeeded = done.exit_code == Some(0) && done.error.is_none();
            let ok = succeeded && report_file.is_some();
            let saved_in = if kind == "benchmark" || reports_dir == data_dir.join("reports") {
                cfg.reports_dir.as_str()
            } else {
                "reports/"
            };
            let (summary_title, summary_detail) = if ok {
                runner::format_test_finished_summary_with_preset(&kind, bench_preset, saved_in)
            } else {
                (
                    "Test exited with errors".to_owned(),
                    done.error
                        .unwrap_or_else(|| "See the run log for details.".to_owned()),
                )
            };
            let _ = app.emit(
                "test-finished",
                TestFinishedPayload {
                    ok,
                    summary_title,
                    summary_detail,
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
        profiles: Vec<AppProfile>,
    ) -> Result<(), String> {
        profiles::save_profiles(&profiles_file(&state), &profiles)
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
        app: AppHandle,
        state: State<'_, LauncherState>,
        profile: AppProfile,
        safe_mode: bool,
    ) -> Result<LaunchResult, String> {
        if state.app_tracker.active_pid().is_some() {
            return Err(
                "An app is already running. Click Stop before launching another.".to_owned(),
            );
        }

        let cfg = current_settings(&state);
        let detected = detect_tools(&cfg, &state.bin_dir);
        let al_run =
            runner::resolve_al_run_path(detected.al_run_path.as_deref(), &cfg.al_run_path)?;
        let plugins_dir = profile.launch_plugins_dir(&cfg.plugins_dir)?;
        let mut profile = profile;
        let benchmark = profile
            .is_automatic_benchmark()
            .then(|| {
                reports::BenchmarkRun::begin(&state.benchmark_busy, Path::new(&cfg.reports_dir))
            })
            .transpose()?;
        let working_dir = runner::prepare_app_launch(
            &mut profile,
            detected.layer_bench_path.as_deref(),
            benchmark.as_ref().map_or(
                Path::new(&cfg.reports_dir),
                reports::BenchmarkRun::working_dir,
            ),
        )?;

        let effective_safe = safe_mode || cfg.always_safe_mode;
        let plugins_enabled = !effective_safe
            && plugins::list_installed_plugins(PathBuf::from(&cfg.plugins_dir).as_path())
                .map(|v| v.iter().any(|p| p.enabled))
                .unwrap_or(false);

        let built =
            runner::build_al_run_command(&profile, effective_safe, plugins_enabled, &plugins_dir)?;

        let mut cmd = Command::new(&al_run);
        cmd.args(&built.args);
        for (k, v) in &built.env {
            cmd.env(k, v);
        }
        if let Some(ref dir) = working_dir {
            cmd.current_dir(dir);
        }

        let child = state
            .app_tracker
            .spawn_command_piped(cmd, &al_run.to_string_lossy())
            .map_err(|err| {
                let lower = err.to_ascii_lowercase();
                if lower.contains("not found") || lower.contains("cannot find the file") {
                    runner::build_missing_al_run_message(&al_run.to_string_lossy())
                } else {
                    err
                }
            })?;
        let pid = child.id();

        let tracker = state.app_tracker.clone();
        std::thread::spawn(move || {
            let mut done = runner::monitor_child_process(child, &tracker, |ev| {
                let _ = app.emit("run:log", ev);
            });
            if let Some(run) = benchmark {
                run.finish(&mut done);
            }
            let _ = app.emit("run:done", done);
        });

        Ok(LaunchResult {
            pid,
            working_dir: working_dir.map(|p| p.display().to_string()),
            message: format!(
                "Launched `{}` ({}).",
                profile.name,
                if effective_safe {
                    "Safe Mode"
                } else {
                    "Standard"
                }
            ),
        })
    }

    #[tauri::command]
    fn stop_app(state: State<'_, LauncherState>) -> Result<(), String> {
        state.app_tracker.cancel_active()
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
    fn export_reports_bundle(
        state: State<'_, LauncherState>,
        selected_files: Option<Vec<String>>,
    ) -> Result<ExportBundleResult, String> {
        let cfg = current_settings(&state);
        reports::export_reports_bundle(PathBuf::from(&cfg.reports_dir).as_path(), selected_files)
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
        let mut settings = settings;
        settings.resolve_default_reports(&state.data_dir);
        profiles::save_settings(&settings_file(&state), &settings)?;
        if let Ok(mut guard) = state.settings.lock() {
            *guard = settings;
        }
        Ok(())
    }

    #[tauri::command]
    async fn fetch_remote_catalog() -> RemoteCatalog {
        tauri::async_runtime::spawn_blocking(catalog::fetch_catalog)
            .await
            .unwrap_or_else(|_| catalog::default_offline_catalog())
    }

    #[tauri::command]
    async fn check_for_updates(
        state: State<'_, LauncherState>,
    ) -> Result<UpdateCheckResult, String> {
        let cfg = current_settings(&state);
        let channel = cfg.release_channel;
        let core_tag = cfg.installed_core_tag.clone();
        let lb_tag = cfg.installed_layerbench_tag.clone();
        let core_tag_fb = core_tag.clone();
        let lb_tag_fb = lb_tag.clone();
        Ok(tauri::async_runtime::spawn_blocking(move || {
            let remote = catalog::fetch_catalog();
            updater::evaluate_catalog_updates_for_channel(
                &remote,
                channel,
                catalog::CURRENT_LAUNCHER_VERSION,
                &core_tag,
                &lb_tag,
            )
        })
        .await
        .unwrap_or_else(|_| {
            let fallback = catalog::default_offline_catalog();
            updater::evaluate_catalog_updates_for_channel(
                &fallback,
                channel,
                catalog::CURRENT_LAUNCHER_VERSION,
                &core_tag_fb,
                &lb_tag_fb,
            )
        }))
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
                let data_dir = app
                    .path()
                    .app_local_data_dir()
                    .unwrap_or_else(|_| config_dir.clone());
                let bin_dir = installer::resolve_bin_dir(&data_dir);
                let mut initial = profiles::load_settings(&config_dir.join("settings.json"));
                initial.resolve_default_reports(&data_dir);
                app.manage(LauncherState {
                    tracker: ProcessTracker::new(),
                    app_tracker: ProcessTracker::new(),
                    benchmark_busy: Arc::default(),
                    settings: Mutex::new(initial),
                    config_dir,
                    data_dir,
                    bin_dir,
                });
                Ok(())
            })
            .invoke_handler(tauri::generate_handler![
                get_hardware_status,
                detect_installed_tools,
                install_anotherlayer_core,
                install_layerbench,
                install_launcher_update,
                locate_al_run,
                locate_layerbench,
                start_test,
                cancel_test,
                load_profiles,
                save_profiles,
                browse_executable,
                launch_app,
                stop_app,
                list_plugins,
                validate_plugin_repo_url,
                install_local_plugin,
                set_plugin_enabled,
                uninstall_plugins,
                list_reports,
                delete_report,
                export_reports_bundle,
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
