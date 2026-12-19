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
        let mut cmd = Command::new(bin);
        cmd.args(args);
        self.spawn_command_piped(cmd, bin)
    }

    pub fn spawn_command_piped(&self, mut cmd: Command, bin: &str) -> Result<Child, String> {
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
}
