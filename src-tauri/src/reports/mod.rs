use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

pub const BENCHMARK_REPORT: &str = "layerbench-report.json";

#[cfg(test)]
const BENCHMARK_SCREENSHOT: &str = "layerbench_frame.png";

fn is_benchmark_report_name(name: &str) -> bool {
    use crate::runner::BenchmarkPreset;
    [
        BenchmarkPreset::Standard,
        BenchmarkPreset::Heavy,
        BenchmarkPreset::Extreme,
    ]
    .iter()
    .any(|preset| preset.report_file().eq_ignore_ascii_case(name))
}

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
    let warning = if is_benchmark_report_name(name) {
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
    report_file: &'static str,
    screenshot_file: &'static str,
    keep_backup: bool,
}

impl BenchmarkRun {
    pub fn begin(busy: &Arc<AtomicBool>, dir: &Path) -> Result<Self, String> {
        Self::begin_with_preset(busy, dir, crate::runner::BenchmarkPreset::Standard)
    }

    pub fn begin_with_preset(
        busy: &Arc<AtomicBool>,
        dir: &Path,
        preset: crate::runner::BenchmarkPreset,
    ) -> Result<Self, String> {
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
            report_file: preset.report_file(),
            screenshot_file: preset.screenshot_file(),
            keep_backup: false,
        })
    }

    pub fn working_dir(&self) -> &Path {
        &self.staging
    }

    fn publish(&mut self) -> Result<BenchmarkSummary, String> {
        let report =
            ensure_report_file_contained(&self.staging, self.report_file).map_err(|_| {
                "LayerBench did not write a new report. See the run log for details.".to_owned()
            })?;
        let data =
            fs::read(&report).map_err(|e| format!("Cannot read the LayerBench report: {e}"))?;
        let summary = serde_json::from_slice::<BenchmarkSummary>(&data)
            .map_err(|e| format!("LayerBench wrote an invalid report: {e}"))?;
        let image = ensure_report_file_contained(&self.staging, self.screenshot_file)?;
        // Windows can refuse to replace a report that another program has open.
        // Keep the old frame until the JSON rename succeeds.
        let frame = self.dir.join(self.screenshot_file);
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
                fs::rename(report, self.dir.join(self.report_file))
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
                Some(self.report_file.to_owned())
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportBundleResult {
    pub file_name: String,
    pub full_path: String,
    pub file_count: usize,
    pub size_bytes: u64,
    pub size_label: String,
    pub included_files: Vec<String>,
}

/// Returns true for generated report artifacts that belong in a tester `.zip` bundle.
/// Existing `.zip` archives are always skipped to prevent recursive zip-of-zip bundles.
#[must_use]
pub fn is_bundleable_report_name(file_name: &str) -> bool {
    if file_name.is_empty()
        || file_name == "."
        || file_name == ".."
        || file_name.contains("..")
        || file_name.contains(['/', '\\', ':'])
    {
        return false;
    }
    let lower = file_name.to_ascii_lowercase();
    if lower.ends_with(".zip") {
        return false;
    }
    matches!(
        lower.as_str(),
        "hardware-report.md" | "compat-report.txt" | "gpu-soak.json" | "demo-capture.png"
    ) || (lower.starts_with("layerbench") && (lower.ends_with(".json") || lower.ends_with(".png")))
}

/// Formats a UNIX timestamp (seconds) as UTC `YYYYMMDD-HHMMSS` without extra crates.
#[must_use]
pub fn format_utc_timestamp(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;

    // Howard Hinnant's civil_from_days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(month <= 2);

    format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}")
}

fn pick_bundle_path(canon_root: &Path, timestamp: &str) -> PathBuf {
    let base = format!("anotherlayer-reports-{timestamp}.zip");
    let first = canon_root.join(&base);
    if !first.exists() {
        return first;
    }
    for suffix in 2u32..=999 {
        let candidate = canon_root.join(format!("anotherlayer-reports-{timestamp}-{suffix}.zip"));
        if !candidate.exists() {
            return candidate;
        }
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    canon_root.join(format!("anotherlayer-reports-{timestamp}-{nanos}.zip"))
}

/// Bundles safe, regular report files from `reports_dir` into a single `.zip` archive.
/// When `selected_files` is `None`, all bundleable non-zip report files are included.
/// When `Some(names)` is provided, every requested filename is validated for containment
/// and only those chosen non-zip files are bundled.
pub fn export_reports_bundle(
    reports_dir: &Path,
    selected_files: Option<Vec<String>>,
) -> Result<ExportBundleResult, String> {
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    export_reports_bundle_at(
        reports_dir,
        &format_utc_timestamp(now_secs),
        selected_files.as_deref(),
    )
}

fn export_reports_bundle_at(
    reports_dir: &Path,
    timestamp: &str,
    selected_files: Option<&[String]>,
) -> Result<ExportBundleResult, String> {
    if !reports_dir.exists() {
        return Err(
            "No report files found in reports/ to bundle yet. Run Quick Check or Benchmark first."
                .to_owned(),
        );
    }

    let canon_root = fs::canonicalize(reports_dir)
        .map_err(|e| format!("failed resolving reports directory: {e}"))?;

    let mut targets: Vec<(String, PathBuf)> = Vec::new();
    match selected_files {
        Some(names) => {
            if names.is_empty() {
                return Err("Select at least one report file to export.".to_owned());
            }
            let mut seen = HashSet::new();
            for raw_name in names {
                let contained = ensure_report_file_contained(&canon_root, raw_name)?;
                if raw_name.to_ascii_lowercase().ends_with(".zip") {
                    continue;
                }
                if seen.insert(raw_name.clone()) {
                    targets.push((raw_name.clone(), contained));
                }
            }
            if targets.is_empty() {
                return Err("Select at least one non-zip report file to export.".to_owned());
            }
        }
        None => {
            let dir_iter = fs::read_dir(&canon_root)
                .map_err(|e| format!("failed reading {}: {e}", canon_root.display()))?;
            for item in dir_iter.flatten() {
                let name = item.file_name().to_string_lossy().into_owned();
                if !is_bundleable_report_name(&name) {
                    continue;
                }
                let Ok(contained) = ensure_report_file_contained(&canon_root, &name) else {
                    continue;
                };
                targets.push((name, contained));
            }
            if targets.is_empty() {
                return Err(
                    "No report files found in reports/ to bundle yet. Run Quick Check or Benchmark first."
                        .to_owned(),
                );
            }
        }
    }

    targets.sort_by(|a, b| a.0.cmp(&b.0));

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp_path = canon_root.join(format!(".bundle-tmp-{}-{nonce}.zip", std::process::id()));
    let final_path = pick_bundle_path(&canon_root, timestamp);

    let write_res = (|| -> Result<(), String> {
        let file =
            File::create(&temp_path).map_err(|e| format!("failed creating zip bundle: {e}"))?;
        let mut zip = ZipWriter::new(file);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        for (name, path) in &targets {
            let mut src =
                File::open(path).map_err(|e| format!("failed reading report `{name}`: {e}"))?;
            zip.start_file(name.as_str(), options)
                .map_err(|e| format!("failed adding `{name}` to zip bundle: {e}"))?;
            io::copy(&mut src, &mut zip)
                .map_err(|e| format!("failed compressing `{name}` into zip bundle: {e}"))?;
        }

        let mut finished = zip
            .finish()
            .map_err(|e| format!("failed finalizing zip bundle: {e}"))?;
        finished
            .flush()
            .map_err(|e| format!("failed flushing zip bundle: {e}"))?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&temp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&temp_path, &final_path) {
        let _ = fs::remove_file(&temp_path);
        return Err(format!("failed saving zip bundle: {err}"));
    }

    let size_bytes = fs::metadata(&final_path).map(|m| m.len()).unwrap_or(0);
    let file_name = final_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "anotherlayer-reports.zip".to_owned());
    let included_files = targets
        .into_iter()
        .map(|(name, _)| name)
        .collect::<Vec<_>>();

    Ok(ExportBundleResult {
        file_name,
        full_path: final_path.display().to_string(),
        file_count: included_files.len(),
        size_bytes,
        size_label: format_size(size_bytes),
        included_files,
    })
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
        let is_zip = lower.ends_with(".zip");

        let (status_label, preview_text) = if is_image {
            (
                "Saved".to_owned(),
                format!("Captured image file ({size_label}) in reports/{name}"),
            )
        } else if is_zip {
            (
                "Saved".to_owned(),
                format!("Report bundle archive ({size_label}) in reports/{name}"),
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

    #[test]
    fn utc_timestamp_formats_known_epochs() {
        assert_eq!(format_utc_timestamp(0), "19700101-000000");
        assert_eq!(format_utc_timestamp(1_700_000_000), "20231114-221320");
    }

    #[test]
    fn bundle_name_filter_matches_expected_reports_and_skips_zips() {
        for ok in [
            "hardware-report.md",
            "compat-report.txt",
            "gpu-soak.json",
            "demo-capture.png",
            "layerbench-report.json",
            "layerbench-heavy-4k.json",
            "layerbench_frame.png",
            "layerbench-extreme.png",
            "HARDWARE-REPORT.MD",
        ] {
            assert!(is_bundleable_report_name(ok), "expected `{ok}` to match");
        }
        for skip in [
            "",
            ".",
            "..",
            "../hardware-report.md",
            "sub/layerbench.json",
            "C:\\reports\\gpu-soak.json",
            "anotherlayer-reports-20261219-233700.zip",
            "old.ZIP",
            "notes.txt",
            "layerbench.exe",
            "random.png",
        ] {
            assert!(
                !is_bundleable_report_name(skip),
                "expected `{skip}` to skip"
            );
        }
    }

    #[test]
    fn exports_zip_bundle_with_exact_files_and_skips_existing_zips() {
        let dir = temp_dir("bundle");
        let files = [
            ("compat-report.txt", b"compat ok".as_slice()),
            ("demo-capture.png", b"\x89PNGdemo".as_slice()),
            ("gpu-soak.json", b"{\"status\":\"passed\"}".as_slice()),
            ("hardware-report.md", b"# Hardware Report\n".as_slice()),
            (
                "layerbench-heavy.json",
                b"{\"preset\":\"heavy\"}".as_slice(),
            ),
            (
                "layerbench-report.json",
                b"{\"overall_pass\":true}".as_slice(),
            ),
            ("layerbench_frame.png", b"\x89PNGframe".as_slice()),
        ];
        for (name, bytes) in files {
            fs::write(dir.join(name), bytes).unwrap();
        }
        // Files that must be excluded from the bundle.
        fs::write(dir.join("notes.txt"), b"ignore me").unwrap();
        fs::write(dir.join("previous.zip"), b"not a recursive entry").unwrap();
        fs::create_dir(dir.join("layerbench-nested.json")).unwrap();

        let res = export_reports_bundle_at(&dir, "20261219-233700", None).expect("bundle succeeds");
        assert_eq!(res.file_name, "anotherlayer-reports-20261219-233700.zip");
        assert_eq!(res.file_count, files.len());
        assert!(res.size_bytes > 0);
        assert_eq!(
            res.included_files,
            files
                .iter()
                .map(|(n, _)| (*n).to_owned())
                .collect::<Vec<_>>()
        );

        let zip_file = File::open(dir.join(&res.file_name)).unwrap();
        let mut archive = zip::ZipArchive::new(zip_file).unwrap();
        assert_eq!(archive.len(), files.len());
        for (idx, (name, expected)) in files.iter().enumerate() {
            let mut entry = archive.by_index(idx).unwrap();
            assert_eq!(entry.name(), *name);
            let mut actual = Vec::new();
            io::Read::read_to_end(&mut entry, &mut actual).unwrap();
            assert_eq!(actual.as_slice(), *expected);
        }

        // Second export in the same second picks a non-colliding suffix and does not include the first zip.
        let res2 = export_reports_bundle_at(&dir, "20261219-233700", None).expect("second bundle");
        assert_eq!(res2.file_name, "anotherlayer-reports-20261219-233700-2.zip");
        assert_eq!(res2.file_count, files.len());

        // list_reports marks .zip archives as Saved instead of Passed.
        let listed = list_reports(&dir).unwrap();
        let bundle_entry = listed
            .iter()
            .find(|r| r.file_name == res.file_name)
            .unwrap();
        assert_eq!(bundle_entry.status_label, "Saved");
        assert!(bundle_entry.preview_text.contains("Report bundle archive"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_bundle_errors_cleanly_when_empty() {
        let dir = temp_dir("bundle_empty");
        fs::write(dir.join("notes.txt"), b"not a report").unwrap();
        fs::write(dir.join("old.zip"), b"skip me").unwrap();

        let err = export_reports_bundle(&dir, None).unwrap_err();
        assert!(err.contains("No report files found"));

        let missing = dir.join("does-not-exist");
        assert!(export_reports_bundle(&missing, None).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_bundle_ignores_symlinks_pointing_outside_reports() {
        let dir = temp_dir("bundle_symlink");
        let outside = temp_dir("bundle_outside");
        let secret = outside.join("secret.md");
        fs::write(&secret, b"top secret").unwrap();
        fs::write(dir.join("hardware-report.md"), b"# Ok").unwrap();

        let link = dir.join("layerbench-escape.json");
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(&secret, &link).is_ok();
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_file(&secret, &link).is_ok();

        if linked {
            let res = export_reports_bundle_at(&dir, "20261219-233701", None).unwrap();
            assert_eq!(res.included_files, vec!["hardware-report.md".to_owned()]);
            assert!(!res
                .included_files
                .iter()
                .any(|f| f == "layerbench-escape.json"));

            let sel_err = export_reports_bundle_at(
                &dir,
                "20261219-233702",
                Some(&["layerbench-escape.json".to_owned()]),
            )
            .unwrap_err();
            assert!(sel_err.contains("regular file") || sel_err.contains("escapes"));
        }

        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn exports_only_selected_files_and_rejects_empty_or_traversal_selections() {
        let dir = temp_dir("bundle_selected");
        fs::write(dir.join("hardware-report.md"), b"# Hardware\n").unwrap();
        fs::write(
            dir.join("layerbench-heavy-4k.json"),
            b"{\"overall_pass\":true}",
        )
        .unwrap();
        fs::write(
            dir.join("layerbench-extreme-4k.json"),
            b"{\"overall_pass\":false}",
        )
        .unwrap();
        fs::write(dir.join("previous.zip"), b"skip zip").unwrap();

        let picked = vec![
            "layerbench-heavy-4k.json".to_owned(),
            "hardware-report.md".to_owned(),
            "hardware-report.md".to_owned(),
            "previous.zip".to_owned(),
        ];
        let res = export_reports_bundle_at(&dir, "20261220-003500", Some(&picked))
            .expect("selected bundle succeeds");
        assert_eq!(
            res.included_files,
            vec![
                "hardware-report.md".to_owned(),
                "layerbench-heavy-4k.json".to_owned(),
            ]
        );
        assert_eq!(res.file_count, 2);

        let zip_file = File::open(dir.join(&res.file_name)).unwrap();
        let mut archive = zip::ZipArchive::new(zip_file).unwrap();
        assert_eq!(archive.len(), 2);
        assert_eq!(archive.by_index(0).unwrap().name(), "hardware-report.md");
        drop(archive);

        let empty_err = export_reports_bundle_at(&dir, "20261220-003501", Some(&[])).unwrap_err();
        assert!(empty_err.contains("Select at least one"));

        let zip_only_err =
            export_reports_bundle_at(&dir, "20261220-003502", Some(&["previous.zip".to_owned()]))
                .unwrap_err();
        assert!(zip_only_err.contains("non-zip"));

        for bad in ["../secret.txt", "sub/file.json", "C:\\Windows\\win.ini"] {
            let err = export_reports_bundle_at(&dir, "20261220-003503", Some(&[bad.to_owned()]))
                .unwrap_err();
            assert!(
                err.contains("invalid report filename"),
                "expected traversal rejection for `{bad}`, got `{err}`"
            );
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn preset_benchmark_runs_publish_separate_files_and_parse_pass_fail_status() {
        use crate::runner::BenchmarkPreset;

        let dir = temp_dir("preset_reports");
        let busy = Arc::default();

        for (preset, pass) in [
            (BenchmarkPreset::Standard, true),
            (BenchmarkPreset::Heavy, true),
            (BenchmarkPreset::Extreme, false),
        ] {
            let run = BenchmarkRun::begin_with_preset(&busy, &dir, preset).unwrap();
            let json = if pass {
                r#"{"overall_pass":true}"#.to_owned()
            } else {
                serde_json::json!({
                    "overall_pass": false,
                    "suites": [{"checks": [
                        {"passed": false, "id": "vram_budget", "metric": "overflow"}
                    ]}]
                })
                .to_string()
            };
            fs::write(run.working_dir().join(preset.report_file()), json).unwrap();
            fs::write(run.working_dir().join(preset.screenshot_file()), b"png").unwrap();

            let mut done = crate::runner::RunDoneEvent {
                exit_code: Some(if pass { 0 } else { 1 }),
                error: None,
                duration_ms: 100,
            };
            assert_eq!(run.finish(&mut done).as_deref(), Some(preset.report_file()));
        }

        let reports = list_reports(&dir).unwrap();
        let status_of = |name: &str| {
            reports
                .iter()
                .find(|r| r.file_name == name)
                .unwrap()
                .status_label
                .as_str()
        };
        assert_eq!(status_of("layerbench-report.json"), "Passed");
        assert_eq!(status_of("layerbench-heavy-4k.json"), "Passed");
        assert_eq!(status_of("layerbench-extreme-4k.json"), "Warning");
        assert!(dir.join("layerbench_frame.png").is_file());
        assert!(dir.join("layerbench_heavy_4k.png").is_file());
        assert!(dir.join("layerbench_extreme_4k.png").is_file());

        let extreme = reports
            .iter()
            .find(|r| r.file_name == "layerbench-extreme-4k.json")
            .unwrap();
        assert!(extreme.preview_text.contains("vram_budget: overflow"));

        let _ = fs::remove_dir_all(&dir);
    }
}
