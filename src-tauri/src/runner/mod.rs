use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RunLogEvent {
    pub line: String,
    pub stream: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RunDoneEvent {
    pub exit_code: Option<i32>,
    pub duration_ms: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub pid: u32,
    pub working_dir: Option<String>,
    pub message: String,
}

/// Extracts a non-empty parent directory component from an executable path.
#[must_use]
pub fn extract_parent_dir(executable_path: &str) -> Option<PathBuf> {
    let trimmed = executable_path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parent = Path::new(trimmed).parent()?;
    if parent.as_os_str().is_empty() {
        return None;
    }
    Some(parent.to_path_buf())
}

/// Resolves the working directory for launching a guest executable.
/// Returns the executable's parent directory when it exists on disk, or `None` to fall back cleanly.
#[must_use]
pub fn resolve_launch_working_dir(executable_path: &str) -> Option<PathBuf> {
    extract_parent_dir(executable_path).filter(|p| p.is_dir())
}

/// Returns a clear user-facing error when `al-run` is not installed yet.
#[must_use]
pub fn build_missing_al_run_message(al_run: &str) -> String {
    let target = al_run.trim();
    let label = if target.is_empty() { "al-run" } else { target };
    format!(
        "AnotherLayer core (al-run) is not installed yet (looked for `{label}`). Open the Tests tab and click \"Install Latest AnotherLayer\" to install it in 1 click."
    )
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

// Resolve both tools before changing the child's working directory. Detection
// also accepts relative paths, including a bare name in the launcher directory.
pub fn resolve_al_run_path(detected: Option<&str>, configured: &str) -> Result<PathBuf, String> {
    let path = detected.ok_or_else(|| build_missing_al_run_message(configured))?;
    std::path::absolute(path).map_err(|e| format!("Cannot resolve al-run path: {e}"))
}

fn layerbench_exe(detected: Option<&str>) -> Result<PathBuf, String> {
    let path = detected
        .map(Path::new)
        .filter(|p| crate::installer::is_layerbench_exe(p))
        .ok_or("Cannot find LayerBench.exe. Install LayerBench on the Tests tab or select LayerBench.exe in Settings.")?;
    std::path::absolute(path).map_err(|e| format!("Cannot resolve LayerBench path: {e}"))
}

// Keep host paths out of the guest argument string. LayerBench can also
// find its assets next to the executable when it runs in the reports folder.
pub const BENCHMARK_OUTPUT_ARGS: &str =
    "--out layerbench-report.json --screenshot layerbench_frame.png";

const BENCHMARK_ARGS: &str =
    "--auto --out layerbench-report.json --screenshot layerbench_frame.png";

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BenchmarkPreset {
    #[default]
    Standard,
    Heavy,
    Extreme,
}

impl BenchmarkPreset {
    pub fn from_opt_str(value: Option<&str>) -> Result<Self, String> {
        let Some(raw) = value else {
            return Ok(Self::Standard);
        };
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "standard" | "std" => Ok(Self::Standard),
            "heavy" | "heavy-4k" | "heavy4k" => Ok(Self::Heavy),
            "extreme" | "extreme-4k" | "extreme4k" => Ok(Self::Extreme),
            other => Err(format!(
                "unknown benchmark preset `{other}` (expected standard, heavy, or extreme)"
            )),
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Heavy => "Heavy 4K",
            Self::Extreme => "Extreme 4K",
        }
    }

    #[must_use]
    pub const fn report_file(self) -> &'static str {
        match self {
            Self::Standard => "layerbench-report.json",
            Self::Heavy => "layerbench-heavy-4k.json",
            Self::Extreme => "layerbench-extreme-4k.json",
        }
    }

    #[must_use]
    pub const fn screenshot_file(self) -> &'static str {
        match self {
            Self::Standard => "layerbench_frame.png",
            Self::Heavy => "layerbench_heavy_4k.png",
            Self::Extreme => "layerbench_extreme_4k.png",
        }
    }

    #[must_use]
    pub const fn guest_args(self) -> &'static str {
        match self {
            Self::Standard => BENCHMARK_ARGS,
            Self::Heavy => {
                "--heavy --res 4k --auto --out layerbench-heavy-4k.json --screenshot layerbench_heavy_4k.png"
            }
            Self::Extreme => {
                "--preset extreme --res 4k --auto --out layerbench-extreme-4k.json --screenshot layerbench_extreme_4k.png"
            }
        }
    }
}

fn benchmark_dir(reports_dir: &Path) -> Result<PathBuf, String> {
    let dir = std::path::absolute(reports_dir)
        .map_err(|e| format!("Cannot resolve the reports folder: {e}"))?;
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Cannot create the reports folder {}: {e}", dir.display()))?;
    Ok(dir)
}

impl AppProfile {
    fn uses_layerbench_placeholder(&self) -> bool {
        self.id == "layerbench"
            && self
                .executable_path
                .trim()
                .eq_ignore_ascii_case("LayerBench.exe")
    }

    pub fn is_automatic_benchmark(&self) -> bool {
        self.uses_layerbench_placeholder() && matches!(self.extra_args.trim(), "" | "--auto")
    }

    // Resolve this before replacing the placeholder. Explicit apps keep
    // resolving relative plugin paths from the executable's directory.
    pub fn launch_plugins_dir(&self, configured: &str) -> Result<String, String> {
        let dir = configured.trim();
        if self.uses_layerbench_placeholder() && !dir.is_empty() && Path::new(dir).is_relative() {
            return std::path::absolute(dir)
                .map(|path| path.display().to_string())
                .map_err(|e| format!("Cannot resolve the plugins folder: {e}"));
        }
        Ok(dir.to_owned())
    }
}

/// Resolve the built-in placeholder on each launch, including saved copies.
/// The caller passes a launch-local profile so a reinstall can move the tool.
pub fn prepare_app_launch(
    profile: &mut AppProfile,
    detected: Option<&str>,
    reports_dir: &Path,
) -> Result<Option<PathBuf>, String> {
    if profile.uses_layerbench_placeholder() {
        let automatic = profile.is_automatic_benchmark();
        profile.executable_path = layerbench_exe(detected)?.display().to_string();
        if automatic {
            // Each automatic launch runs in a new directory. Keep an explicit
            // relative cache anchored to the launcher's original working directory.
            let cache = profile.custom_cache_dir.trim();
            if !cache.is_empty() && Path::new(cache).is_relative() {
                profile.custom_cache_dir = std::path::absolute(cache)
                    .map_err(|e| format!("Cannot resolve the shader cache folder: {e}"))?
                    .display()
                    .to_string();
            }
            // LayerBench prints help and exits when it receives no arguments.
            profile.extra_args = BENCHMARK_ARGS.to_owned();
            return benchmark_dir(reports_dir).map(Some);
        }
        // Keep relative user paths based at the launcher's working directory.
        // A managed update replaces the guest's entire installation directory.
        return Ok(None);
    }
    Ok(resolve_launch_working_dir(&profile.executable_path))
}

/// Windows creation flag that stops console-subsystem child processes from
/// flashing a console window while still letting GUI swapchain windows open.
#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Suppresses the transient console host window for background/piped child
/// processes on Windows without affecting GUI windows (e.g. Vulkan swapchains).
#[cfg(windows)]
pub fn hide_console_window(cmd: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(CREATE_NO_WINDOW)
}

#[cfg(not(windows))]
pub fn hide_console_window(cmd: &mut Command) -> &mut Command {
    cmd
}

/// Formats the success title and detail shown after a test completes cleanly.
#[must_use]
pub fn format_test_finished_summary(kind: &str, saved_in: &str) -> (String, String) {
    format_test_finished_summary_with_preset(kind, BenchmarkPreset::Standard, saved_in)
}

/// Formats the success title and detail shown after a test completes, including the benchmark preset.
#[must_use]
pub fn format_test_finished_summary_with_preset(
    kind: &str,
    preset: BenchmarkPreset,
    saved_in: &str,
) -> (String, String) {
    let dir = saved_in.trim();
    let location = if dir.is_empty() { "reports/" } else { dir };
    match kind {
        "quick" => (
            "Quick Check passed".to_owned(),
            format!(
                "All checks passed. Saved hardware-report.md and any capture files in {location}."
            ),
        ),
        "benchmark" => {
            let label = preset.label();
            let report = preset.report_file();
            let screenshot = preset.screenshot_file();
            (
                format!("Benchmark completed ({label})"),
                format!("{label} preset finished. Saved {report} and {screenshot} in {location}."),
            )
        }
        "soak" => (
            "Memory Soak completed".to_owned(),
            format!("Saved gpu-soak.json in {location}."),
        ),
        _ => ("Test completed".to_owned(), format!("Saved in {location}.")),
    }
}

pub fn build_test_command(
    kind: &str,
    al_run: &Path,
    detected: Option<&str>,
    reports_dir: &Path,
) -> Result<Command, String> {
    build_test_command_with_preset(
        kind,
        BenchmarkPreset::Standard,
        al_run,
        detected,
        reports_dir,
    )
}

pub fn build_test_command_with_preset(
    kind: &str,
    preset: BenchmarkPreset,
    al_run: &Path,
    detected: Option<&str>,
    reports_dir: &Path,
) -> Result<Command, String> {
    let mut cmd = Command::new(al_run);
    hide_console_window(&mut cmd);
    match kind {
        "quick" => cmd.arg("--quick-test"),
        "benchmark" => cmd
            .arg("--exec")
            .arg(layerbench_exe(detected)?)
            .args(["--guest-args", preset.guest_args()])
            .current_dir(benchmark_dir(reports_dir)?),
        "soak" => cmd.arg("--full-test"),
        other => return Err(format!("unknown test kind `{other}`")),
    };
    Ok(cmd)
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

    pub fn spawn_command_piped(&self, mut cmd: Command, bin: &str) -> Result<Child, String> {
        hide_console_window(&mut cmd);
        let child = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("failed to start `{bin}`: {e}"))?;

        if let Ok(mut guard) = self.active_pid.lock() {
            *guard = Some(child.id());
        }
        Ok(child)
    }

    #[must_use]
    pub fn active_pid(&self) -> Option<u32> {
        self.active_pid.lock().ok().and_then(|g| *g)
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
                let mut cmd = Command::new("taskkill");
                hide_console_window(&mut cmd);
                let _ = cmd.args(["/PID", &pid.to_string(), "/T", "/F"]).status();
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

fn stream_pipe_lines<R: Read + Send + 'static>(
    pipe: R,
    stream: &'static str,
    tx: mpsc::Sender<RunLogEvent>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut reader = BufReader::new(pipe);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    while matches!(buf.last(), Some(b'\n' | b'\r')) {
                        buf.pop();
                    }
                    let line = String::from_utf8_lossy(&buf).into_owned();
                    if tx
                        .send(RunLogEvent {
                            line,
                            stream: stream.to_owned(),
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            }
        }
    })
}

/// Drains stdout and stderr line-by-line until the child exits, clearing the tracked PID afterward.
pub fn monitor_child_process<FLog>(
    mut child: Child,
    tracker: &ProcessTracker,
    mut on_log: FLog,
) -> RunDoneEvent
where
    FLog: FnMut(RunLogEvent),
{
    let started = Instant::now();
    let (tx, rx) = mpsc::channel::<RunLogEvent>();

    let mut handles = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        handles.push(stream_pipe_lines(stdout, "stdout", tx.clone()));
    }
    if let Some(stderr) = child.stderr.take() {
        handles.push(stream_pipe_lines(stderr, "stderr", tx.clone()));
    }
    drop(tx);

    for ev in rx {
        on_log(ev);
    }

    for handle in handles {
        let _ = handle.join();
    }

    let wait_res = child.wait();
    tracker.clear();
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

    match wait_res {
        Ok(status) => RunDoneEvent {
            exit_code: status.code(),
            duration_ms,
            error: None,
        },
        Err(err) => RunDoneEvent {
            exit_code: None,
            duration_ms,
            error: Some(err.to_string()),
        },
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
        assert!(cmd.args.contains(&"./plugins".to_owned()));
        assert!(cmd.args.contains(&"--plugins-strict".to_owned()));
    }

    #[test]
    fn only_the_builtin_guest_anchors_relative_plugin_arguments() {
        let guest =
            std::env::temp_dir().join(format!("launcher-plugins-{}.exe", std::process::id()));
        std::fs::write(&guest, b"fixture").unwrap();
        let mut builtin = crate::profiles::default_profiles().remove(0);
        let mut explicit = builtin.clone();
        explicit.executable_path = guest.display().to_string();
        let plugins = std::path::absolute("plugins").unwrap();
        for (profile, expected) in [
            (&mut builtin, plugins.as_path()),
            (&mut explicit, Path::new("plugins")),
        ] {
            let dir = profile.launch_plugins_dir("plugins").unwrap();
            prepare_app_launch(profile, guest.to_str(), &std::env::temp_dir()).unwrap();
            let cmd = build_al_run_command(profile, false, true, &dir).unwrap();
            let flag = cmd.args.iter().position(|v| v == "--plugins-dir").unwrap();
            assert_eq!(Path::new(&cmd.args[flag + 1]), expected);
        }
        std::fs::remove_file(guest).unwrap();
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
        let build =
            |kind| build_test_command(kind, Path::new("al-run"), None, Path::new("reports"));
        for (kind, flag) in [("quick", "--quick-test"), ("soak", "--full-test")] {
            let cmd = build(kind).unwrap();
            assert_eq!(cmd.get_args().collect::<Vec<_>>(), [flag]);
            assert!(cmd.get_current_dir().is_none());
        }
        assert!(build("unknown").is_err());
        assert!(build("benchmark").unwrap_err().contains("LayerBench.exe"));
    }

    #[test]
    fn benchmark_and_saved_default_profile_use_the_detected_guest() {
        let root = std::path::absolute(std::env::temp_dir())
            .unwrap()
            .join(format!("al_bench_{}", std::process::id()));
        let bin = root.join("bin");
        let reports = root.join("Мои отчёты");
        let exe = bin.join("layerbench").join("Тест 1").join("LayerBench.exe");
        let core = bin
            .join("anotherlayer")
            .join(crate::installer::al_run_binary_names()[0]);
        for path in [&exe, &core] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"test").unwrap();
        }
        let tools = crate::installer::detect_tools(&bin, "", None);
        let guest = tools.layer_bench_path.as_deref();
        let host = resolve_al_run_path(tools.al_run_path.as_deref(), "").unwrap();
        let cmd = build_test_command("benchmark", &host, guest, &reports).unwrap();
        assert_eq!(cmd.get_program(), core);
        assert_eq!(cmd.get_current_dir(), Some(reports.as_path()));
        assert!(reports.is_dir());
        let args = [
            "--exec",
            exe.to_str().unwrap(),
            "--guest-args",
            "--auto --out layerbench-report.json --screenshot layerbench_frame.png",
        ];
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), args);

        let file = root.join("profiles.json");
        crate::profiles::save_profiles(&file, &crate::profiles::default_profiles()).unwrap();
        for extra in ["", "--auto"] {
            let mut profile = crate::profiles::load_profiles(&file).remove(0);
            profile.extra_args = extra.to_owned();
            assert!(profile.is_automatic_benchmark());
            assert_eq!(
                prepare_app_launch(&mut profile, guest, &reports)
                    .unwrap()
                    .as_deref(),
                Some(reports.as_path())
            );
            assert_eq!(
                build_al_run_command(&profile, true, false, "")
                    .unwrap()
                    .args,
                args
            );
        }

        let relative = "my shader cache";
        let absolute = std::path::absolute(relative).unwrap();
        for (index, cache) in [relative, absolute.to_str().unwrap()]
            .into_iter()
            .enumerate()
        {
            let mut profile = crate::profiles::load_profiles(&file).remove(0);
            profile.custom_cache_dir = cache.to_owned();
            prepare_app_launch(&mut profile, guest, &reports.join(format!("run-{index}"))).unwrap();
            let built = build_al_run_command(&profile, true, false, "").unwrap();
            assert_eq!(Path::new(&built.env["AL_SHADER_CACHE_DIR"]), absolute);
        }

        for extra in ["--interactive", "--auto --out comparison.json"] {
            let mut saved = crate::profiles::load_profiles(&file).remove(0);
            saved.extra_args = extra.into();
            saved.custom_cache_dir = "shader-cache".into();
            assert!(!saved.is_automatic_benchmark());
            assert_eq!(
                prepare_app_launch(&mut saved, guest, &reports).unwrap(),
                None
            );
            let built = build_al_run_command(&saved, false, false, "").unwrap();
            assert_eq!(
                built.args,
                ["--exec", exe.to_str().unwrap(), "--guest-args", extra]
            );
            assert_eq!(built.env["AL_SHADER_CACHE_DIR"], "shader-cache");
        }

        let mut explicit = crate::profiles::load_profiles(&file).remove(0);
        explicit.executable_path = exe.display().to_string();
        explicit.extra_args = "--auto --out comparison.json".into();
        assert_eq!(
            prepare_app_launch(&mut explicit, guest, &reports)
                .unwrap()
                .as_deref(),
            exe.parent()
        );
        std::fs::remove_file(&exe).unwrap();
        assert!(build_test_command("benchmark", &host, guest, &reports).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn only_the_builtin_placeholder_requires_a_detected_guest() {
        let reports = Path::new("reports");
        let mut profile = crate::profiles::default_profiles().remove(0);
        assert!(prepare_app_launch(&mut profile, None, reports)
            .unwrap_err()
            .contains("LayerBench.exe"));
        for (id, path) in [
            ("custom", "LayerBench.exe"),
            ("layerbench", "custom/LayerBench.exe"),
        ] {
            profile.id = id.to_owned();
            profile.executable_path = path.to_owned();
            let original = profile.clone();
            assert!(!profile.is_automatic_benchmark());
            prepare_app_launch(&mut profile, None, reports).unwrap();
            assert_eq!(profile, original);
        }
    }

    #[test]
    fn extracts_parent_dir_and_handles_bare_filenames() {
        assert_eq!(extract_parent_dir(""), None);
        assert_eq!(extract_parent_dir("   "), None);
        assert_eq!(extract_parent_dir("app.exe"), None);

        let nested = std::env::temp_dir().join("al_parent_test").join("app.exe");
        let extracted = extract_parent_dir(&nested.to_string_lossy());
        assert_eq!(
            extracted.as_deref(),
            Some(std::env::temp_dir().join("al_parent_test").as_path())
        );
    }

    #[test]
    fn resolves_launch_working_dir_only_when_directory_exists() {
        let base = std::env::temp_dir().join(format!("al_launch_cwd_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("create temp dir");
        let exe_path = base.join("game.exe");

        assert_eq!(
            resolve_launch_working_dir(&exe_path.to_string_lossy()).as_deref(),
            Some(base.as_path())
        );

        let missing = base.join("missing_sub").join("game.exe");
        assert_eq!(resolve_launch_working_dir(&missing.to_string_lossy()), None);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn streams_stdout_stderr_and_exit_code_zero() {
        let tracker = ProcessTracker::new();
        let cmd = if cfg!(windows) {
            let mut c = Command::new("cmd");
            c.args(["/C", "echo hello-out && echo hello-err 1>&2"]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args(["-c", "echo hello-out; echo hello-err >&2"]);
            c
        };

        let child = tracker
            .spawn_command_piped(cmd, "test-shell")
            .expect("spawn shell");
        assert!(tracker.active_pid().is_some());

        let mut logs = Vec::new();
        let done = monitor_child_process(child, &tracker, |ev| logs.push(ev));

        assert_eq!(done.exit_code, Some(0));
        assert!(done.error.is_none());
        assert!(tracker.active_pid().is_none());
        assert!(logs
            .iter()
            .any(|l| l.stream == "stdout" && l.line.contains("hello-out")));
        assert!(logs
            .iter()
            .any(|l| l.stream == "stderr" && l.line.contains("hello-err")));
    }

    #[test]
    fn streams_nonzero_exit_code_and_uses_working_dir() {
        let base = std::env::temp_dir().join(format!("al_launch_run_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("create temp dir");
        let exe_path = base.join("app.exe");
        let cwd = resolve_launch_working_dir(&exe_path.to_string_lossy()).expect("cwd exists");

        let tracker = ProcessTracker::new();
        let mut cmd = if cfg!(windows) {
            let mut c = Command::new("cmd");
            c.args(["/C", "cd && exit /B 42"]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args(["-c", "pwd; exit 42"]);
            c
        };
        cmd.current_dir(&cwd);

        let child = tracker
            .spawn_command_piped(cmd, "test-shell-cwd")
            .expect("spawn shell");
        let mut logs = Vec::new();
        let done = monitor_child_process(child, &tracker, |ev| logs.push(ev));

        assert_eq!(done.exit_code, Some(42));
        assert!(done.error.is_none());
        assert!(tracker.active_pid().is_none());
        let expected_name = base
            .file_name()
            .and_then(|n| n.to_str())
            .expect("temp dir name");
        assert!(
            logs.iter()
                .any(|l| l.stream == "stdout" && l.line.contains(expected_name)),
            "expected stdout to include working dir `{expected_name}`, got {logs:?}"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn missing_al_run_message_guides_user_to_tests_tab() {
        let msg = build_missing_al_run_message("al-run");
        assert!(msg.contains("Tests tab"));
        assert!(msg.contains("Install Latest AnotherLayer"));
    }

    #[test]
    fn formats_clear_test_completion_summaries() {
        let (title, detail) = format_test_finished_summary("quick", "C:\\Data\\reports");
        assert_eq!(title, "Quick Check passed");
        assert!(detail.contains("All checks passed"));
        assert!(detail.contains("hardware-report.md"));
        assert!(detail.contains("capture files"));
        assert!(detail.contains("C:\\Data\\reports"));

        let (b_title, b_detail) = format_test_finished_summary("benchmark", "reports/");
        assert_eq!(b_title, "Benchmark completed (Standard)");
        assert!(b_detail.contains("Standard preset finished"));
        assert!(b_detail.contains("layerbench-report.json"));
        assert!(b_detail.contains("layerbench_frame.png"));

        let (h_title, h_detail) =
            format_test_finished_summary_with_preset("benchmark", BenchmarkPreset::Heavy, "out/");
        assert_eq!(h_title, "Benchmark completed (Heavy 4K)");
        assert!(h_detail.contains("Heavy 4K preset finished"));
        assert!(h_detail.contains("layerbench-heavy-4k.json"));
        assert!(h_detail.contains("layerbench_heavy_4k.png"));
        assert!(h_detail.contains("out/"));

        let (e_title, e_detail) = format_test_finished_summary_with_preset(
            "benchmark",
            BenchmarkPreset::Extreme,
            "reports/",
        );
        assert_eq!(e_title, "Benchmark completed (Extreme 4K)");
        assert!(e_detail.contains("Extreme 4K preset finished"));
        assert!(e_detail.contains("layerbench-extreme-4k.json"));
        assert!(e_detail.contains("layerbench_extreme_4k.png"));

        let (s_title, s_detail) = format_test_finished_summary("soak", "");
        assert_eq!(s_title, "Memory Soak completed");
        assert!(s_detail.contains("gpu-soak.json"));
        assert!(s_detail.contains("reports/"));
    }

    #[test]
    fn parses_and_maps_benchmark_presets_to_layerbench_flags() {
        assert_eq!(
            BenchmarkPreset::from_opt_str(None).unwrap(),
            BenchmarkPreset::Standard
        );
        assert_eq!(
            BenchmarkPreset::from_opt_str(Some("")).unwrap(),
            BenchmarkPreset::Standard
        );
        assert_eq!(
            BenchmarkPreset::from_opt_str(Some("heavy")).unwrap(),
            BenchmarkPreset::Heavy
        );
        assert_eq!(
            BenchmarkPreset::from_opt_str(Some("heavy-4k")).unwrap(),
            BenchmarkPreset::Heavy
        );
        assert_eq!(
            BenchmarkPreset::from_opt_str(Some("extreme")).unwrap(),
            BenchmarkPreset::Extreme
        );
        assert_eq!(
            BenchmarkPreset::from_opt_str(Some("extreme-4k")).unwrap(),
            BenchmarkPreset::Extreme
        );
        assert!(BenchmarkPreset::from_opt_str(Some("invalid-preset")).is_err());

        assert_eq!(
            BenchmarkPreset::Standard.report_file(),
            "layerbench-report.json"
        );
        assert_eq!(
            BenchmarkPreset::Standard.screenshot_file(),
            "layerbench_frame.png"
        );
        assert_eq!(
            BenchmarkPreset::Heavy.report_file(),
            "layerbench-heavy-4k.json"
        );
        assert_eq!(
            BenchmarkPreset::Heavy.screenshot_file(),
            "layerbench_heavy_4k.png"
        );
        assert_eq!(
            BenchmarkPreset::Extreme.report_file(),
            "layerbench-extreme-4k.json"
        );
        assert_eq!(
            BenchmarkPreset::Extreme.screenshot_file(),
            "layerbench_extreme_4k.png"
        );

        assert_eq!(
            BenchmarkPreset::Standard.guest_args(),
            "--auto --out layerbench-report.json --screenshot layerbench_frame.png"
        );
        assert_eq!(
            BenchmarkPreset::Heavy.guest_args(),
            "--heavy --res 4k --auto --out layerbench-heavy-4k.json --screenshot layerbench_heavy_4k.png"
        );
        assert_eq!(
            BenchmarkPreset::Extreme.guest_args(),
            "--preset extreme --res 4k --auto --out layerbench-extreme-4k.json --screenshot layerbench_extreme_4k.png"
        );

        let root = std::path::absolute(std::env::temp_dir())
            .unwrap()
            .join(format!("al_preset_cmd_{}", std::process::id()));
        let exe = root.join("LayerBench.exe");
        let reports = root.join("reports");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&exe, b"test").unwrap();

        for preset in [
            BenchmarkPreset::Standard,
            BenchmarkPreset::Heavy,
            BenchmarkPreset::Extreme,
        ] {
            let cmd = build_test_command_with_preset(
                "benchmark",
                preset,
                Path::new("al-run"),
                exe.to_str(),
                &reports,
            )
            .unwrap();
            assert_eq!(
                cmd.get_args().collect::<Vec<_>>(),
                [
                    "--exec",
                    exe.to_str().unwrap(),
                    "--guest-args",
                    preset.guest_args(),
                ]
            );
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
