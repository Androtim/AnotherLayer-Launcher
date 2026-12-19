use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::SystemTime;

pub const BENCHMARK_REPORT: &str = "layerbench-report.json";

const BENCHMARK_SCREENSHOT: &str = "layerbench_frame.png";

#[derive(Deserialize)]
struct BenchmarkSummary {
    overall_pass: bool,
    #[serde(default)]
    suites: Vec<serde_json::Value>,
}

impl BenchmarkSummary {
    fn failed_checks(&self) -> String {
        let mut failures = String::new();
        for suite in &self.suites {
            let Some(checks) = suite["checks"].as_array() else {
                continue;
            };
            for check in checks {
                if check["passed"] != false {
                    continue;
                }
                let id = check["id"]
                    .as_str()
                    .or_else(|| check["name"].as_str())
                    .unwrap_or("Unknown check");
                let metric = check["metric"].as_str().unwrap_or("No details available");
                failures.push_str(&format!("{id}: {metric}\n"));
            }
        }
        failures
    }
}

fn report_preview(name: &str, text: &str) -> (String, String) {
    let mut preview = text.chars().take(2400).collect();
    let warning = if name == BENCHMARK_REPORT {
        match serde_json::from_str::<BenchmarkSummary>(text) {
            Ok(report) if report.overall_pass => false,
            Ok(report) => {
                let failures = report.failed_checks();
                if !failures.is_empty() {
                    preview = format!(
                        "Failed checks\n{failures}\nOpen the reports folder for the full JSON."
                    )
                    .chars()
                    .take(2400)
                    .collect();
                }
                true
            }
            Err(_) => true,
        }
    } else {
        text.to_ascii_lowercase().contains("fail")
    };
    let status = if warning { "Warning" } else { "Passed" };
    (status.to_owned(), preview)
}

// Build 3 can leave trailing bytes when the guest rewrites a longer file.
// Give each run an empty directory on the same filesystem as its destination.
pub struct BenchmarkRun {
    busy: Arc<AtomicBool>,
    dir: PathBuf,
    staging: PathBuf,
    keep_backup: bool,
}

impl BenchmarkRun {
    pub fn begin(busy: &Arc<AtomicBool>, dir: &Path) -> Result<Self, String> {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let staging = dir.join(format!(".layerbench-{}-{nonce}", std::process::id()));
        fs::create_dir_all(dir)
            .and_then(|_| fs::create_dir(&staging))
            .map_err(|e| format!("Cannot prepare the reports folder {}: {e}", dir.display()))?;
        if busy.swap(true, Ordering::AcqRel) {
            let _ = fs::remove_dir(&staging);
            return Err(
                "LayerBench is already running. Wait for it to finish or stop it first.".into(),
            );
        }
        Ok(Self {
            busy: Arc::clone(busy),
            dir: dir.to_owned(),
            staging,
            keep_backup: false,
        })
    }

    pub fn working_dir(&self) -> &Path {
        &self.staging
    }

    fn publish(&mut self) -> Result<BenchmarkSummary, String> {
        let report =
            ensure_report_file_contained(&self.staging, BENCHMARK_REPORT).map_err(|_| {
                "LayerBench did not write a new report. See the run log for details.".to_owned()
            })?;
        let data =
            fs::read(&report).map_err(|e| format!("Cannot read the LayerBench report: {e}"))?;
        let summary = serde_json::from_slice::<BenchmarkSummary>(&data)
            .map_err(|e| format!("LayerBench wrote an invalid report: {e}"))?;
        let image = ensure_report_file_contained(&self.staging, BENCHMARK_SCREENSHOT)?;
        // Windows can refuse to replace a report that another program has open.
        // Keep the old frame until the JSON rename succeeds.
        let frame = self.dir.join(BENCHMARK_SCREENSHOT);
        let backup = self.staging.join("previous-frame.png");
        let had_frame = match fs::symlink_metadata(&frame) {
            Ok(meta) if meta.is_file() => {
                fs::rename(&frame, &backup)
                    .map_err(|e| format!("Cannot back up the LayerBench screenshot: {e}"))?;
                true
            }
            Ok(_) => return Err("The screenshot destination must be a regular file.".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
            Err(e) => return Err(format!("Cannot inspect the screenshot destination: {e}")),
        };
        let save_image = fs::rename(image, &frame);
        let frame_moved = save_image.is_ok();
        let result = save_image
            .map_err(|e| format!("Cannot save the LayerBench screenshot: {e}"))
            .and_then(|_| {
                fs::rename(report, self.dir.join(BENCHMARK_REPORT))
                    .map_err(|e| format!("Cannot save the LayerBench report: {e}"))
            });
        if let Err(err) = result {
            if had_frame {
                if let Err(e) = fs::rename(&backup, &frame) {
                    self.keep_backup = true;
                    return Err(format!(
                        "{err}. Cannot restore the previous screenshot: {e}. It remains at {}",
                        backup.display()
                    ));
                }
            } else if frame_moved {
                fs::remove_file(&frame)
                    .map_err(|e| format!("{err}. Cannot remove the new screenshot: {e}"))?;
            }
            return Err(err);
        }
        Ok(summary)
    }

    pub fn finish(mut self, done: &mut crate::runner::RunDoneEvent) -> Option<String> {
        match self.publish() {
            Ok(summary) => {
                if !summary.overall_pass && done.error.is_none() {
                    done.error =
                        Some("LayerBench reported failed checks. See Reports for details.".into());
                }
                Some(BENCHMARK_REPORT.to_owned())
            }
            Err(err) => {
                // A failed rollback includes the backup path even if waiting for
                // the child also failed.
                done.error = Some(match done.error.take() {
                    Some(previous) => format!("{previous}\n{err}"),
                    None => err,
                });
                None
            }
        }
    }
}

impl Drop for BenchmarkRun {
    fn drop(&mut self) {
        if !self.keep_backup {
            let _ = fs::remove_dir_all(&self.staging);
        }
        self.busy.store(false, Ordering::Release);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReportEntry {
    pub file_name: String,
    pub saved_label: String,
    pub size_label: String,
    pub status_label: String,
    pub summary: String,
    pub preview_text: String,
    pub is_image: bool,
}

/// Ensures `file_name` is a plain single-segment filename resolving strictly inside `reports_dir`.
pub fn ensure_report_file_contained(
    reports_dir: &Path,
    file_name: &str,
) -> Result<PathBuf, String> {
    if file_name.is_empty()
        || file_name == "."
        || file_name == ".."
        || file_name.contains("..")
        || file_name.contains(['/', '\\', ':'])
    {
        return Err(format!("invalid report filename `{file_name}`"));
    }

    let canon_root = fs::canonicalize(reports_dir)
        .map_err(|e| format!("failed resolving reports directory: {e}"))?;
    let candidate = reports_dir.join(file_name);
    let meta = fs::symlink_metadata(&candidate)
        .map_err(|e| format!("failed inspecting report `{file_name}`: {e}"))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("report entry must be a regular file".to_owned());
    }
    let canon_file = fs::canonicalize(&candidate)
        .map_err(|e| format!("failed resolving report `{file_name}`: {e}"))?;
    if !canon_file.starts_with(&canon_root) {
        return Err("report path escapes reports/ directory".to_owned());
    }
    Ok(canon_file)
}

pub fn list_reports(reports_dir: &Path) -> Result<Vec<ReportEntry>, String> {
    if !reports_dir.exists() {
        return Ok(Vec::new());
    }
    let mut entries_out = Vec::new();
    let dir_iter = fs::read_dir(reports_dir)
        .map_err(|e| format!("failed reading {}: {e}", reports_dir.display()))?;

    for item in dir_iter.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        let Ok(contained) = ensure_report_file_contained(reports_dir, &name) else {
            continue;
        };
        let Ok(meta) = fs::metadata(&contained) else {
            continue;
        };
        let bytes_len = meta.len();
        let size_label = format_size(bytes_len);
        let lower = name.to_ascii_lowercase();
        let is_image =
            lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg");

        let (status_label, preview_text) = if is_image {
            (
                "Saved".to_owned(),
                format!("Captured image file ({size_label}) in reports/{name}"),
            )
        } else {
            let text = fs::read_to_string(&contained).unwrap_or_default();
            report_preview(&name, &text)
        };

        entries_out.push(ReportEntry {
            summary: format!("{name} · {status_label} · {size_label}"),
            file_name: name,
            saved_label: "Saved".to_owned(),
            size_label,
            status_label,
            preview_text,
            is_image,
        });
    }

    entries_out.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    Ok(entries_out)
}

pub fn delete_report(reports_dir: &Path, file_name: &str) -> Result<(), String> {
    let contained = ensure_report_file_contained(reports_dir, file_name)?;
    fs::remove_file(contained).map_err(|e| format!("failed deleting `{file_name}`: {e}"))
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{} KB", (bytes as f64 / 1024.0).round() as u64)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("al_reports_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn benchmark_reservation_covers_both_launchers_and_releases_on_error() {
        let dir = temp_dir("benchmark");
        let busy = Arc::default();
        let failed_start = BenchmarkRun::begin(&busy, &dir).unwrap();
        assert!(BenchmarkRun::begin(&busy, &dir).is_err());
        drop(failed_start);

        let run = BenchmarkRun::begin(&busy, &dir).unwrap();
        let mut done = crate::runner::RunDoneEvent {
            exit_code: Some(0),
            error: None,
            duration_ms: 10,
        };
        let json = r#"{"overall_pass":true}"#;
        fs::write(
            dir.join(BENCHMARK_REPORT),
            r#"{"overall_pass":false, "older":true}"#,
        )
        .unwrap();
        fs::write(run.working_dir().join(BENCHMARK_REPORT), json).unwrap();
        fs::write(run.working_dir().join(BENCHMARK_SCREENSHOT), b"picture").unwrap();
        assert_eq!(run.finish(&mut done).as_deref(), Some(BENCHMARK_REPORT));
        assert!(done.error.is_none());
        assert_eq!(
            fs::read_to_string(dir.join(BENCHMARK_REPORT)).unwrap(),
            json
        );

        let stale = BenchmarkRun::begin(&busy, &dir).unwrap();
        assert_eq!(stale.finish(&mut done), None);
        assert!(done.error.take().unwrap().contains("new report"));
        let invalid = BenchmarkRun::begin(&busy, &dir).unwrap();
        let stage = invalid.working_dir().to_owned();
        fs::write(
            invalid.working_dir().join(BENCHMARK_REPORT),
            format!("{json}}}"),
        )
        .unwrap();
        assert_eq!(invalid.finish(&mut done), None);
        assert!(done.error.unwrap().contains("invalid report"));
        assert!(!stage.exists());
        assert_eq!(
            fs::read_to_string(dir.join(BENCHMARK_REPORT)).unwrap(),
            json
        );
        assert!(!busy.load(Ordering::Acquire));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_report_rename_restores_the_previous_screenshot() {
        let dir = temp_dir("rollback");
        let screenshot = dir.join(BENCHMARK_SCREENSHOT);
        // A directory at the JSON destination forces the second rename to fail.
        fs::create_dir(dir.join(BENCHMARK_REPORT)).unwrap();
        for existing in [false, true] {
            if existing {
                fs::write(&screenshot, b"old").unwrap();
            }
            let run = BenchmarkRun::begin(&Arc::default(), &dir).unwrap();
            let stage = run.working_dir().to_owned();
            fs::write(stage.join(BENCHMARK_REPORT), r#"{"overall_pass":true}"#).unwrap();
            fs::write(stage.join(BENCHMARK_SCREENSHOT), b"new").unwrap();
            let mut done = crate::runner::RunDoneEvent {
                exit_code: Some(0),
                error: None,
                duration_ms: 10,
            };
            if existing {
                done.error = Some("Child process error".into());
            }
            assert_eq!(run.finish(&mut done), None);
            let error = done.error.unwrap();
            assert!(error.contains("Cannot save the LayerBench report"));
            assert_eq!(error.contains("Child process error"), existing);
            if existing {
                assert_eq!(fs::read(&screenshot).unwrap(), b"old");
            } else {
                assert!(!screenshot.exists());
            }
            assert!(!stage.exists());
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn preview_shows_failed_checks_beyond_the_raw_text_limit() {
        let report = serde_json::json!({
            "overall_pass": false,
            "settings": "x".repeat(3000),
            "suites": [{"checks": [
                {"passed": true, "id": "passing"},
                {"passed": false, "id": "frame_pacer_60fps_jitter", "metric": "jitter=33.47%"}
            ]}]
        });
        let (status, preview) = report_preview(BENCHMARK_REPORT, &report.to_string());
        assert_eq!(status, "Warning");
        assert!(preview.contains("frame_pacer_60fps_jitter: jitter=33.47%"));
        assert!(!preview.contains("passing"));
        let legacy = "ü".repeat(3000);
        assert_eq!(
            report_preview(BENCHMARK_REPORT, &legacy).1.chars().count(),
            2400
        );
    }

    #[test]
    fn failed_checks_still_publish_a_report_and_show_a_warning() {
        let dir = temp_dir("failed");
        let run = BenchmarkRun::begin(&Arc::default(), &dir).unwrap();
        fs::write(
            run.working_dir().join(BENCHMARK_REPORT),
            r#"{"overall_pass":false}"#,
        )
        .unwrap();
        fs::write(run.working_dir().join(BENCHMARK_SCREENSHOT), b"picture").unwrap();
        let mut done = crate::runner::RunDoneEvent {
            exit_code: Some(1),
            error: None,
            duration_ms: 10,
        };
        assert_eq!(run.finish(&mut done).as_deref(), Some(BENCHMARK_REPORT));
        assert!(done.error.is_some());
        let reports = list_reports(&dir).unwrap();
        assert_eq!(
            reports
                .iter()
                .find(|r| r.file_name == BENCHMARK_REPORT)
                .unwrap()
                .status_label,
            "Warning"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn blocks_path_traversal_and_lists_clean_reports() {
        let dir = temp_dir("containment");
        fs::write(dir.join("hardware-report.md"), "# Passed\nVulkan 1.4.364").unwrap();

        assert!(ensure_report_file_contained(&dir, "../secret.txt").is_err());
        assert!(ensure_report_file_contained(&dir, "sub/file.txt").is_err());
        assert!(ensure_report_file_contained(&dir, "C:\\Windows\\win.ini").is_err());

        let list = list_reports(&dir).expect("list reports");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].file_name, "hardware-report.md");
        assert_eq!(list[0].status_label, "Passed");

        delete_report(&dir, "hardware-report.md").expect("deletes cleanly");
        assert!(list_reports(&dir).unwrap().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
