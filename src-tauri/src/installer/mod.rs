use crate::catalog;
use crate::hardware;
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tar::Archive;
use zip::ZipArchive;

pub const ANOTHERLAYER_REPO: &str = "Androtim/AnotherLayer";
pub const LAYERBENCH_REPO: &str = "Androtim/LayerBench";
pub const MAX_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;
pub const MAX_EXTRACTED_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_CHECKSUM_BYTES: u64 = 256 * 1024;
pub const DOWNLOAD_TIMEOUT_SECS: u64 = 120;
pub const METADATA_TIMEOUT_SECS: u64 = 15;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DetectedTools {
    pub al_run_found: bool,
    pub al_run_path: Option<String>,
    pub al_run_managed: bool,
    pub layer_bench_found: bool,
    pub layer_bench_path: Option<String>,
    pub layer_bench_managed: bool,
    pub bin_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InstallProgress {
    pub tool: String,
    pub stage: String,
    pub percent: u32,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    pub tool: String,
    pub version: String,
    pub tag: String,
    pub installed_path: String,
    pub sha256_verified: bool,
    pub sha256: Option<String>,
    pub asset_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub download_url: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseMetadata {
    pub tag: String,
    pub version: String,
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// Returns the launcher-managed `bin/` folder inside the app data directory.
#[must_use]
pub fn resolve_bin_dir(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("bin")
}

#[must_use]
pub fn al_run_binary_names() -> &'static [&'static str] {
    if cfg!(windows) {
        &["al-run.exe", "al-run"]
    } else {
        &["al-run", "al-run.exe"]
    }
}

#[must_use]
pub fn layerbench_binary_names() -> &'static [&'static str] {
    &["LayerBench.exe"]
}

// Install into the first directory. Keep the old Linux directory for discovery
// only, since replacing it would delete the native benchmark and its files.
const LAYERBENCH_DIRS: &[&str] = if cfg!(target_os = "linux") {
    &["layerbench-windows", "layerbench"]
} else {
    &["layerbench"]
};

pub(crate) fn is_layerbench_exe(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        && path.is_file()
}

/// Searches `PATH` for an executable matching `name` (adding `.exe` on Windows if needed).
#[must_use]
pub fn find_on_path(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(trimmed);
        if candidate.is_file() {
            return Some(candidate.display().to_string());
        }
        #[cfg(windows)]
        {
            if !trimmed.to_ascii_lowercase().ends_with(".exe") {
                let with_exe = dir.join(format!("{trimmed}.exe"));
                if with_exe.is_file() {
                    return Some(with_exe.display().to_string());
                }
            }
        }
    }
    None
}

/// Finds a regular file matching one of `names` inside `dir` (up to `max_depth` nested folders).
#[must_use]
pub fn find_binary_in_dir(dir: &Path, names: &[&str], max_depth: usize) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_file() {
            let file_name = entry.file_name().to_string_lossy().into_owned();
            if names.iter().any(|n| file_name.eq_ignore_ascii_case(n)) {
                return Some(path);
            }
        } else if meta.is_dir() && max_depth > 0 {
            subdirs.push(path);
        }
    }
    subdirs.sort();
    for sub in subdirs {
        if let Some(found) = find_binary_in_dir(&sub, names, max_depth - 1) {
            return Some(found);
        }
    }
    None
}

fn is_path_inside(child: &Path, parent: &Path) -> bool {
    let Ok(c) = fs::canonicalize(child) else {
        return false;
    };
    let Ok(p) = fs::canonicalize(parent) else {
        return false;
    };
    c.starts_with(p)
}

/// Detects `al-run` and `LayerBench` across managed `bin/`, configured paths, and `PATH`.
#[must_use]
pub fn detect_tools(
    bin_dir: &Path,
    configured_al_run: &str,
    configured_layerbench: Option<&str>,
) -> DetectedTools {
    let al_names = al_run_binary_names();
    let lb_names = layerbench_binary_names();

    let mut al_run_path: Option<String> = None;
    let mut al_run_managed = false;

    let trimmed_al = configured_al_run.trim();
    if !trimmed_al.is_empty() && Path::new(trimmed_al).is_file() {
        let p = Path::new(trimmed_al);
        al_run_managed = is_path_inside(p, bin_dir);
        al_run_path = Some(trimmed_al.to_owned());
    }
    if al_run_path.is_none() {
        if let Some(found) = find_binary_in_dir(&bin_dir.join("anotherlayer"), al_names, 2)
            .or_else(|| find_binary_in_dir(bin_dir, al_names, 1))
        {
            al_run_managed = true;
            al_run_path = Some(found.display().to_string());
        }
    }
    if al_run_path.is_none() {
        let search_name = if trimmed_al.is_empty() {
            "al-run"
        } else {
            trimmed_al
        };
        al_run_path = find_on_path(search_name);
    }

    let mut layer_bench_path: Option<String> = None;
    let mut layer_bench_managed = false;

    if let Some(custom_lb) = configured_layerbench {
        let trimmed = custom_lb.trim();
        if is_layerbench_exe(Path::new(trimmed)) {
            layer_bench_managed = is_path_inside(Path::new(trimmed), bin_dir);
            layer_bench_path = Some(trimmed.to_owned());
        }
    }
    if layer_bench_path.is_none() {
        if let Some(found) = LAYERBENCH_DIRS
            .iter()
            .find_map(|dir| find_binary_in_dir(&bin_dir.join(dir), lb_names, 2))
            .or_else(|| find_binary_in_dir(bin_dir, lb_names, 1))
        {
            layer_bench_managed = true;
            layer_bench_path = Some(found.display().to_string());
        }
    }
    if layer_bench_path.is_none() {
        layer_bench_path = hardware::discover_layerbench(None);
    }

    DetectedTools {
        al_run_found: al_run_path.is_some(),
        al_run_path,
        al_run_managed,
        layer_bench_found: layer_bench_path.is_some(),
        layer_bench_path,
        layer_bench_managed,
        bin_dir: bin_dir.display().to_string(),
    }
}

/// Validates that a release download URL points strictly to HTTPS on GitHub hosts.
#[must_use]
pub fn is_allowed_release_url(raw: &str) -> bool {
    if !catalog::is_clean_https_url(raw) {
        return false;
    }
    let rest = raw.trim().strip_prefix("https://").unwrap_or("");
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        host.as_str(),
        "github.com" | "api.github.com" | "objects.githubusercontent.com"
    )
}

/// Picks the best platform asset for Windows or Linux x86_64 from a release asset list.
#[must_use]
pub fn select_platform_asset(assets: &[ReleaseAsset], is_windows: bool) -> Option<&ReleaseAsset> {
    if is_windows {
        assets
            .iter()
            .find(|a| {
                let lower = a.name.to_ascii_lowercase();
                (lower.contains("windows") || lower.contains("win64")) && lower.ends_with(".zip")
            })
            .or_else(|| {
                assets.iter().find(|a| {
                    let lower = a.name.to_ascii_lowercase();
                    (lower.contains("windows") || lower.contains("win64"))
                        && lower.ends_with(".exe")
                })
            })
    } else {
        assets
            .iter()
            .find(|a| {
                let lower = a.name.to_ascii_lowercase();
                lower.contains("linux") && (lower.ends_with(".tar.gz") || lower.ends_with(".tgz"))
            })
            .or_else(|| {
                assets.iter().find(|a| {
                    let lower = a.name.to_ascii_lowercase();
                    lower.contains("linux") && lower.ends_with(".zip")
                })
            })
    }
}

// The core runs on the host. LayerBench runs as a Windows guest on both hosts.
fn select_tool_asset<'a>(owner_repo: &str, assets: &'a [ReleaseAsset]) -> Option<&'a ReleaseAsset> {
    select_platform_asset(assets, cfg!(windows) || owner_repo == LAYERBENCH_REPO)
}

/// Finds a `SHA256SUMS.txt` asset in a release, if published.
#[must_use]
pub fn find_sha256sums_asset(assets: &[ReleaseAsset]) -> Option<&ReleaseAsset> {
    assets.iter().find(|a| {
        let lower = a.name.to_ascii_lowercase();
        lower == "sha256sums.txt" || lower == "sha256sums"
    })
}

/// Parses a standard `sha256sum` file and returns the lowercase hex digest matching `asset_name`.
#[must_use]
pub fn parse_sha256sums(raw: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim().to_ascii_lowercase();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name_part) = parts.next() else {
            continue;
        };
        let clean_name = name_part
            .trim_start_matches('*')
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(name_part)
            .to_ascii_lowercase();
        if clean_name == target && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn convert_gh_release(rel: GhRelease) -> ReleaseMetadata {
    let assets = rel
        .assets
        .into_iter()
        .filter(|a| is_allowed_release_url(&a.browser_download_url))
        .map(|a| ReleaseAsset {
            name: a.name,
            download_url: a.browser_download_url,
            size: a.size,
        })
        .collect();
    let version = rel
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&rel.tag_name)
        .to_owned();
    ReleaseMetadata {
        tag: rel.tag_name,
        version,
        assets,
    }
}

fn select_best_gh_release(releases: Vec<GhRelease>) -> Option<ReleaseMetadata> {
    releases
        .into_iter()
        .find(|r| !r.draft && !r.assets.is_empty())
        .map(convert_gh_release)
}

#[cfg(test)]
fn parse_github_releases_json(raw: &str) -> Result<ReleaseMetadata, String> {
    let releases: Vec<GhRelease> =
        serde_json::from_str(raw).map_err(|e| format!("invalid GitHub releases JSON: {e}"))?;
    select_best_gh_release(releases)
        .ok_or_else(|| "no published non-draft release with assets found".to_owned())
}

#[cfg(test)]
fn parse_github_release_json(raw: &str) -> Result<ReleaseMetadata, String> {
    let rel: GhRelease =
        serde_json::from_str(raw).map_err(|e| format!("invalid GitHub release JSON: {e}"))?;
    Ok(convert_gh_release(rel))
}

/// Queries GitHub Releases for `owner_repo`, supporting prerelease-only repos like AnotherLayer.
pub fn fetch_github_release(
    owner_repo: &str,
    fallback_tag: Option<&str>,
) -> Result<ReleaseMetadata, String> {
    let agent = crate::http::build_agent(METADATA_TIMEOUT_SECS)?;

    let list_url = format!("https://api.github.com/repos/{owner_repo}/releases?per_page=10");
    if let Ok(resp) = agent
        .get(&list_url)
        .set("Accept", "application/vnd.github+json")
        .call()
    {
        if resp.status() == 200 {
            if let Ok(releases) = resp.into_json::<Vec<GhRelease>>() {
                if let Some(best) = select_best_gh_release(releases) {
                    return Ok(best);
                }
            }
        }
    }

    if let Some(tag) = fallback_tag.map(str::trim).filter(|t| !t.is_empty()) {
        let tag_url = format!("https://api.github.com/repos/{owner_repo}/releases/tags/{tag}");
        let resp = agent
            .get(&tag_url)
            .set("Accept", "application/vnd.github+json")
            .call()
            .map_err(|e| format!("could not fetch release {owner_repo}@{tag}: {e}"))?;
        if resp.status() != 200 {
            return Err(format!(
                "GitHub release API returned HTTP {} for {owner_repo}@{tag}",
                resp.status()
            ));
        }
        let rel: GhRelease = resp
            .into_json()
            .map_err(|e| format!("invalid GitHub release JSON: {e}"))?;
        return Ok(convert_gh_release(rel));
    }

    let latest_url = format!("https://api.github.com/repos/{owner_repo}/releases/latest");
    let resp = agent
        .get(&latest_url)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("could not fetch latest release for {owner_repo}: {e}"))?;
    if resp.status() != 200 {
        return Err(format!(
            "GitHub release API returned HTTP {} for {owner_repo}",
            resp.status()
        ));
    }
    let rel: GhRelease = resp
        .into_json()
        .map_err(|e| format!("invalid GitHub release JSON: {e}"))?;
    Ok(convert_gh_release(rel))
}

fn fetch_sha256sums_text(url: &str) -> Result<String, String> {
    if !is_allowed_release_url(url) {
        return Err("SHA256SUMS URL is not an allowed GitHub HTTPS URL".to_owned());
    }
    let agent = crate::http::build_agent(METADATA_TIMEOUT_SECS)?;
    let resp = agent
        .get(url)
        .call()
        .map_err(|e| format!("failed downloading SHA256SUMS.txt: {e}"))?;
    if resp.status() != 200 {
        return Err(format!("SHA256SUMS.txt returned HTTP {}", resp.status()));
    }
    let mut text = String::new();
    resp.into_reader()
        .take(MAX_CHECKSUM_BYTES)
        .read_to_string(&mut text)
        .map_err(|e| format!("failed reading SHA256SUMS.txt: {e}"))?;
    Ok(text)
}

fn sha256_hex_from_bytes(digest: &[u8]) -> String {
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Streams an HTTPS download to `dest_file`, emitting progress percentages and computing SHA-256.
pub fn download_file_with_sha256(
    url: &str,
    dest_file: &Path,
    expected_sha256: Option<&str>,
    size_hint: u64,
    mut on_percent: impl FnMut(u32),
) -> Result<(String, bool), String> {
    if !is_allowed_release_url(url) {
        return Err("download URL must be a clean GitHub HTTPS URL".to_owned());
    }
    let agent = crate::http::build_agent(DOWNLOAD_TIMEOUT_SECS)?;
    let resp = agent
        .get(url)
        .call()
        .map_err(|e| format!("download failed: {e}"))?;
    if resp.status() != 200 {
        return Err(format!("download returned HTTP {}", resp.status()));
    }

    let content_len = resp
        .header("content-length")
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(size_hint);

    let mut out =
        File::create(dest_file).map_err(|e| format!("failed creating temp download file: {e}"))?;
    let mut reader = resp.into_reader().take(MAX_ARCHIVE_BYTES + 1);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32 * 1024];
    let mut written: u64 = 0;
    let mut last_pct: u32 = 0;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        written += n as u64;
        if written > MAX_ARCHIVE_BYTES {
            let _ = fs::remove_file(dest_file);
            return Err("downloaded file exceeded maximum safety limit".to_owned());
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n])
            .map_err(|e| format!("failed writing download to disk: {e}"))?;
        if let Some(raw_pct) = written.saturating_mul(100).checked_div(content_len) {
            let pct = raw_pct.min(100) as u32;
            if pct >= last_pct + 3 || pct == 100 {
                last_pct = pct;
                on_percent(pct);
            }
        }
    }
    out.flush()
        .map_err(|e| format!("failed flushing download to disk: {e}"))?;
    drop(out);

    let actual = sha256_hex_from_bytes(&hasher.finalize());
    let verified = if let Some(expected) = expected_sha256 {
        let clean_expected = expected.trim().to_ascii_lowercase();
        if actual != clean_expected {
            let _ = fs::remove_file(dest_file);
            return Err(format!(
                "SHA-256 verification failed (expected {clean_expected}, got {actual})"
            ));
        }
        true
    } else {
        false
    };

    Ok((actual, verified))
}

fn clean_relative_path(raw: &str) -> Option<PathBuf> {
    let normalized = raw.replace('\\', "/");
    let path = Path::new(&normalized);
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(seg) => out.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

fn single_wrapper_prefix(paths: &[PathBuf]) -> Option<String> {
    let mut top_levels = HashSet::new();
    for p in paths {
        let mut comps = p.components();
        let Some(Component::Normal(first)) = comps.next() else {
            return None;
        };
        // A file lives directly at archive root (like LayerBench.exe), so do not strip.
        comps.next()?;
        top_levels.insert(first.to_string_lossy().into_owned());
        if top_levels.len() > 1 {
            return None;
        }
    }
    top_levels.into_iter().next()
}

fn strip_prefix_if_match(path: &Path, wrapper: Option<&str>) -> Option<PathBuf> {
    match wrapper {
        Some(prefix) => {
            let stripped = path.strip_prefix(prefix).ok()?;
            if stripped.as_os_str().is_empty() {
                None
            } else {
                Some(stripped.to_path_buf())
            }
        }
        None => Some(path.to_path_buf()),
    }
}

#[cfg(unix)]
fn mark_executable_if_tool(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_tool = matches!(
        file_name.as_str(),
        "al-run" | "al-gpu-probe" | "al-e2e" | "layerbench"
    );
    if is_tool {
        if let Ok(meta) = fs::metadata(path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = fs::set_permissions(path, perms);
        }
    }
}

#[cfg(not(unix))]
fn mark_executable_if_tool(_path: &Path) {}

/// Safely extracts a `.zip`, `.tar.gz`/`.tgz`, or standalone `.exe` into `dest_dir`.
pub fn extract_archive_safe(
    archive_path: &Path,
    archive_name: &str,
    dest_dir: &Path,
) -> Result<(), String> {
    fs::create_dir_all(dest_dir).map_err(|e| {
        format!(
            "failed creating extraction folder {}: {e}",
            dest_dir.display()
        )
    })?;

    let lower = archive_name.to_ascii_lowercase();
    if lower.ends_with(".exe") {
        let file_name = Path::new(archive_name)
            .file_name()
            .ok_or_else(|| "invalid executable filename".to_owned())?;
        let target = dest_dir.join(file_name);
        fs::copy(archive_path, &target)
            .map_err(|e| format!("failed copying executable into bin/: {e}"))?;
        mark_executable_if_tool(&target);
        return Ok(());
    }

    if lower.ends_with(".zip") {
        let file =
            File::open(archive_path).map_err(|e| format!("failed opening zip archive: {e}"))?;
        let mut archive = ZipArchive::new(file).map_err(|e| format!("invalid zip archive: {e}"))?;

        let mut file_paths = Vec::new();
        for i in 0..archive.len() {
            let entry = archive
                .by_index(i)
                .map_err(|e| format!("failed reading zip entry: {e}"))?;
            if entry.is_dir() {
                continue;
            }
            let Some(clean) = clean_relative_path(entry.name()) else {
                return Err(format!("unsafe path inside zip archive: {}", entry.name()));
            };
            file_paths.push(clean);
        }
        let wrapper = single_wrapper_prefix(&file_paths);
        let mut total_extracted: u64 = 0;

        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| format!("failed reading zip entry: {e}"))?;
            if entry.is_dir() {
                continue;
            }
            let Some(clean) = clean_relative_path(entry.name()) else {
                return Err(format!("unsafe path inside zip archive: {}", entry.name()));
            };
            let Some(rel) = strip_prefix_if_match(&clean, wrapper.as_deref()) else {
                continue;
            };
            let out_path = dest_dir.join(&rel);
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("failed creating folder {}: {e}", parent.display()))?;
            }
            let mut out_file = File::create(&out_path)
                .map_err(|e| format!("failed writing {}: {e}", out_path.display()))?;
            let copied = io::copy(
                &mut entry.by_ref().take(MAX_EXTRACTED_BYTES + 1),
                &mut out_file,
            )
            .map_err(|e| format!("failed extracting {}: {e}", out_path.display()))?;
            total_extracted += copied;
            if total_extracted > MAX_EXTRACTED_BYTES {
                return Err("extracted archive exceeded maximum safety limit".to_owned());
            }
            mark_executable_if_tool(&out_path);
        }
        return Ok(());
    }

    if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        let mut collected = Vec::new();
        {
            let file = File::open(archive_path)
                .map_err(|e| format!("failed opening tar.gz archive: {e}"))?;
            let dec = GzDecoder::new(file);
            let mut archive = Archive::new(dec);
            for item in archive
                .entries()
                .map_err(|e| format!("invalid tar.gz archive: {e}"))?
            {
                let entry = item.map_err(|e| format!("failed reading tar entry: {e}"))?;
                if entry.header().entry_type().is_symlink()
                    || entry.header().entry_type().is_hard_link()
                {
                    continue;
                }
                if !entry.header().entry_type().is_file() {
                    continue;
                }
                let raw_path = entry
                    .path()
                    .map_err(|e| format!("invalid tar entry path: {e}"))?
                    .to_string_lossy()
                    .into_owned();
                let Some(clean) = clean_relative_path(&raw_path) else {
                    return Err(format!("unsafe path inside tar.gz archive: {raw_path}"));
                };
                collected.push(clean);
            }
        }
        let wrapper = single_wrapper_prefix(&collected);
        let mut total_extracted: u64 = 0;

        let file = File::open(archive_path)
            .map_err(|e| format!("failed reopening tar.gz archive: {e}"))?;
        let dec = GzDecoder::new(file);
        let mut archive = Archive::new(dec);
        for item in archive
            .entries()
            .map_err(|e| format!("invalid tar.gz archive: {e}"))?
        {
            let mut entry = item.map_err(|e| format!("failed reading tar entry: {e}"))?;
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let raw_path = entry
                .path()
                .map_err(|e| format!("invalid tar entry path: {e}"))?
                .to_string_lossy()
                .into_owned();
            let Some(clean) = clean_relative_path(&raw_path) else {
                return Err(format!("unsafe path inside tar.gz archive: {raw_path}"));
            };
            let Some(rel) = strip_prefix_if_match(&clean, wrapper.as_deref()) else {
                continue;
            };
            let out_path = dest_dir.join(&rel);
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("failed creating folder {}: {e}", parent.display()))?;
            }
            let mut out_file = File::create(&out_path)
                .map_err(|e| format!("failed writing {}: {e}", out_path.display()))?;
            let copied = io::copy(
                &mut entry.by_ref().take(MAX_EXTRACTED_BYTES + 1),
                &mut out_file,
            )
            .map_err(|e| format!("failed extracting {}: {e}", out_path.display()))?;
            total_extracted += copied;
            if total_extracted > MAX_EXTRACTED_BYTES {
                return Err("extracted archive exceeded maximum safety limit".to_owned());
            }
            mark_executable_if_tool(&out_path);
        }
        return Ok(());
    }

    Err(format!(
        "unsupported release archive format: {archive_name}"
    ))
}

fn timestamp_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

/// Downloads, SHA-256 verifies, extracts, and atomically installs a tool under `bin_dir`.
pub fn install_tool_from_repo(
    tool_id: &str,
    display_name: &str,
    owner_repo: &str,
    fallback_tag: Option<&str>,
    expected_binaries: &[&str],
    bin_dir: &Path,
    mut on_progress: impl FnMut(InstallProgress),
) -> Result<InstallResult, String> {
    fs::create_dir_all(bin_dir)
        .map_err(|e| format!("failed creating bin directory {}: {e}", bin_dir.display()))?;

    on_progress(InstallProgress {
        tool: tool_id.to_owned(),
        stage: "metadata".to_owned(),
        percent: 5,
        message: format!("Checking latest {display_name} release on GitHub..."),
    });

    let release = fetch_github_release(owner_repo, fallback_tag)?;
    let asset = select_tool_asset(owner_repo, &release.assets).ok_or_else(|| {
        format!(
            "no compatible download found in {owner_repo}@{}",
            release.tag
        )
    })?;

    let expected_sha256 = if let Some(sums_asset) = find_sha256sums_asset(&release.assets) {
        on_progress(InstallProgress {
            tool: tool_id.to_owned(),
            stage: "checksum".to_owned(),
            percent: 10,
            message: format!("Fetching SHA-256 checksums for {}...", release.tag),
        });
        match fetch_sha256sums_text(&sums_asset.download_url) {
            Ok(raw) => parse_sha256sums(&raw, &asset.name),
            Err(err) => {
                eprintln!("[installer] SHA256SUMS.txt unavailable for {owner_repo}: {err}");
                None
            }
        }
    } else {
        None
    };

    let ts = timestamp_nanos();
    let tmp_archive = bin_dir.join(format!(".tmp-{tool_id}-{ts}-{}", asset.name));
    let staging_dir = bin_dir.join(format!(".staging-{tool_id}-{ts}"));

    on_progress(InstallProgress {
        tool: tool_id.to_owned(),
        stage: "download".to_owned(),
        percent: 15,
        message: format!("Downloading {}...", asset.name),
    });

    let (actual_sha256, sha256_verified) = match download_file_with_sha256(
        &asset.download_url,
        &tmp_archive,
        expected_sha256.as_deref(),
        asset.size,
        |pct| {
            let scaled = 15 + (pct * 65) / 100;
            on_progress(InstallProgress {
                tool: tool_id.to_owned(),
                stage: "download".to_owned(),
                percent: scaled,
                message: format!("Downloading {} ({pct}%)...", asset.name),
            });
        },
    ) {
        Ok(res) => res,
        Err(err) => {
            let _ = fs::remove_file(&tmp_archive);
            return Err(err);
        }
    };

    on_progress(InstallProgress {
        tool: tool_id.to_owned(),
        stage: "extract".to_owned(),
        percent: 84,
        message: if sha256_verified {
            "SHA-256 verified. Extracting files...".to_owned()
        } else {
            "Extracting files...".to_owned()
        },
    });

    let extract_res = extract_archive_safe(&tmp_archive, &asset.name, &staging_dir);
    let _ = fs::remove_file(&tmp_archive);
    if let Err(err) = extract_res {
        let _ = fs::remove_dir_all(&staging_dir);
        return Err(err);
    }

    let found_rel = match find_binary_in_dir(&staging_dir, expected_binaries, 2) {
        Some(p) => p
            .strip_prefix(&staging_dir)
            .map(Path::to_path_buf)
            .unwrap_or_else(|_| p),
        None => {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(format!(
                "downloaded archive did not contain expected {display_name} executable"
            ));
        }
    };

    on_progress(InstallProgress {
        tool: tool_id.to_owned(),
        stage: "install".to_owned(),
        percent: 94,
        message: format!("Installing {display_name}..."),
    });

    let installed_path =
        install_staged_tool(bin_dir, tool_id, display_name, &staging_dir)?.join(found_rel);
    on_progress(InstallProgress {
        tool: tool_id.to_owned(),
        stage: "done".to_owned(),
        percent: 100,
        message: format!("{display_name} ({}) ready!", release.tag),
    });

    Ok(InstallResult {
        tool: tool_id.to_owned(),
        version: release.version,
        tag: release.tag,
        installed_path: installed_path.display().to_string(),
        sha256_verified,
        sha256: Some(actual_sha256),
        asset_name: asset.name.clone(),
    })
}

// Atomic directory swap with rollback if final rename fails.
fn install_staged_tool(
    bin_dir: &Path,
    tool_id: &str,
    display_name: &str,
    staging_dir: &Path,
) -> Result<PathBuf, String> {
    let final_dir = bin_dir.join(match tool_id {
        "layerbench" => LAYERBENCH_DIRS[0],
        _ => tool_id,
    });
    let backup_dir = bin_dir.join(format!(".old-{tool_id}-{}", timestamp_nanos()));
    let had_old = final_dir.exists();
    if had_old {
        if let Err(e) = fs::rename(&final_dir, &backup_dir) {
            let _ = fs::remove_dir_all(staging_dir);
            return Err(format!(
                "could not replace existing {display_name} (is it running?): {e}"
            ));
        }
    }
    if let Err(e) = fs::rename(staging_dir, &final_dir) {
        if had_old {
            let _ = fs::rename(&backup_dir, &final_dir);
        }
        let _ = fs::remove_dir_all(staging_dir);
        return Err(format!("could not finalize {display_name} install: {e}"));
    }
    if had_old {
        let _ = fs::remove_dir_all(&backup_dir);
    }

    Ok(final_dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("al_installer_{label}_{}", timestamp_nanos()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_sha256sums_and_selects_platform_assets() {
        let sums = "\
c9285bded180a4d1222ed85b6662ae98a4a02ccbc8a22403f1d5b7ec2821fe00  AnotherLayer-build-2-windows-x86_64.zip
1148c89971a055f8f7018f11286feec4931659a8cfd9c3aa6234b9ed26401ceb *./AnotherLayer-build-2-linux-x86_64.tar.gz
";
        assert_eq!(
            parse_sha256sums(sums, "AnotherLayer-build-2-windows-x86_64.zip").as_deref(),
            Some("c9285bded180a4d1222ed85b6662ae98a4a02ccbc8a22403f1d5b7ec2821fe00")
        );
        assert_eq!(
            parse_sha256sums(sums, "AnotherLayer-build-2-linux-x86_64.tar.gz").as_deref(),
            Some("1148c89971a055f8f7018f11286feec4931659a8cfd9c3aa6234b9ed26401ceb")
        );
        assert!(parse_sha256sums(sums, "missing.zip").is_none());

        let assets = vec![
            ReleaseAsset {
                name: "LayerBench-v0.4.1-linux-x86_64.tar.gz".into(),
                download_url: "https://github.com/Androtim/LayerBench/releases/download/v0.4.1/LayerBench-v0.4.1-linux-x86_64.tar.gz".into(),
                size: 100,
            },
            ReleaseAsset {
                name: "LayerBench-v0.4.1-windows-x86_64.zip".into(),
                download_url: "https://github.com/Androtim/LayerBench/releases/download/v0.4.1/LayerBench-v0.4.1-windows-x86_64.zip".into(),
                size: 200,
            },
            ReleaseAsset {
                name: "SHA256SUMS.txt".into(),
                download_url: "https://github.com/Androtim/LayerBench/releases/download/v0.4.1/SHA256SUMS.txt".into(),
                size: 50,
            },
        ];

        assert_eq!(
            select_platform_asset(&assets, true).map(|a| a.name.as_str()),
            Some("LayerBench-v0.4.1-windows-x86_64.zip")
        );
        assert_eq!(
            select_platform_asset(&assets, false).map(|a| a.name.as_str()),
            Some("LayerBench-v0.4.1-linux-x86_64.tar.gz")
        );
        assert_eq!(
            select_tool_asset(LAYERBENCH_REPO, &assets).map(|a| a.name.as_str()),
            Some("LayerBench-v0.4.1-windows-x86_64.zip")
        );
        assert!(select_tool_asset(LAYERBENCH_REPO, &assets[..1]).is_none());
        assert_eq!(
            find_sha256sums_asset(&assets).map(|a| a.name.as_str()),
            Some("SHA256SUMS.txt")
        );
    }

    #[test]
    fn extracts_wrapped_and_flat_zips_and_blocks_traversal() {
        let root = temp_dir("zip");

        // 1. Wrapped archive like AnotherLayer-build-2-windows-x86_64.zip
        let wrapped_zip = root.join("wrapped.zip");
        {
            let f = File::create(&wrapped_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file(
                "AnotherLayer-build-2-windows-x86_64/al-run.exe",
                SimpleFileOptions::default(),
            )
            .unwrap();
            zw.write_all(b"fake-al-run").unwrap();
            zw.finish().unwrap();
        }
        let wrapped_dest = root.join("out_wrapped");
        extract_archive_safe(&wrapped_zip, "wrapped.zip", &wrapped_dest).unwrap();
        assert!(wrapped_dest.join("al-run.exe").is_file());

        // 2. Flat archive with assets/ like LayerBench-v0.4.1-windows-x86_64.zip
        let flat_zip = root.join("flat.zip");
        {
            let f = File::create(&flat_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file("LayerBench.exe", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"fake-lb").unwrap();
            zw.start_file("assets/layerbench_scene.pak", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"pak-data").unwrap();
            zw.finish().unwrap();
        }
        let flat_dest = root.join("out_flat");
        extract_archive_safe(&flat_zip, "flat.zip", &flat_dest).unwrap();
        assert!(flat_dest.join("LayerBench.exe").is_file());
        assert!(flat_dest.join("assets/layerbench_scene.pak").is_file());

        // 3. Zip slip traversal must fail
        let bad_zip = root.join("bad.zip");
        {
            let f = File::create(&bad_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file("../escape.exe", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"nope").unwrap();
            zw.finish().unwrap();
        }
        let bad_dest = root.join("out_bad");
        assert!(extract_archive_safe(&bad_zip, "bad.zip", &bad_dest).is_err());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn detects_managed_tools_in_bin_dir() {
        let root = temp_dir("detect");
        let bin = resolve_bin_dir(&root);
        let al_dir = bin.join("anotherlayer");
        let lb_dir = bin.join("layerbench");
        fs::create_dir_all(&al_dir).unwrap();
        fs::create_dir_all(&lb_dir).unwrap();
        let al_name = if cfg!(windows) {
            "al-run.exe"
        } else {
            "al-run"
        };
        fs::write(al_dir.join(al_name), b"bin").unwrap();
        fs::write(lb_dir.join("LayerBench.exe"), b"bin").unwrap();

        let detected = detect_tools(&bin, "al-run", None);
        assert!(detected.al_run_found);
        assert!(detected.al_run_managed);
        assert!(detected.layer_bench_found);
        assert!(detected.layer_bench_managed);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn skips_native_layerbench_and_respects_a_configured_exe() {
        let root = temp_dir("layerbench");
        let bin = resolve_bin_dir(&root);
        let dir = bin.join("layerbench");
        fs::create_dir_all(&dir).unwrap();
        let native = dir.join("LayerBench");
        fs::write(&native, b"native").unwrap();
        assert!(find_binary_in_dir(&dir, layerbench_binary_names(), 2).is_none());
        assert_ne!(
            hardware::discover_layerbench(native.to_str()).as_deref(),
            native.to_str()
        );

        let guest = dir.join("LayerBench.exe");
        fs::write(&guest, b"guest").unwrap();
        let detected = detect_tools(&bin, "al-run", native.to_str());
        assert_eq!(detected.layer_bench_path.as_deref(), guest.to_str());
        assert!(detected.layer_bench_managed);

        let custom = root.join("My Benchmark.EXE");
        fs::write(&custom, b"guest").unwrap();
        let detected = detect_tools(&bin, "al-run", custom.to_str());
        assert_eq!(detected.layer_bench_path.as_deref(), custom.to_str());
        assert!(!detected.layer_bench_managed);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn guest_install_and_update_preserve_native_layerbench() {
        let root = temp_dir("native");
        let bin = resolve_bin_dir(&root);
        let native_dir = bin.join("layerbench");
        fs::create_dir_all(native_dir.join("reports")).unwrap();
        let native = native_dir.join("LayerBench");
        let report = native_dir.join("reports/custom.json");
        fs::write(&native, b"native").unwrap();
        fs::write(&report, b"saved").unwrap();
        fs::write(native_dir.join("LayerBench.exe"), b"legacy guest").unwrap();

        let staging = bin.join(".staging-layerbench");
        let guest = bin.join("layerbench-windows/LayerBench.exe");
        for version in ["v1", "v2"] {
            fs::create_dir(&staging).unwrap();
            fs::write(staging.join("LayerBench.exe"), version).unwrap();
            let installed =
                install_staged_tool(&bin, "layerbench", "LayerBench", &staging).unwrap();
            assert_eq!(fs::read(&native).unwrap(), b"native");
            assert_eq!(fs::read(&report).unwrap(), b"saved");
            assert_eq!(installed.join("LayerBench.exe"), guest);
            assert_eq!(fs::read_to_string(&guest).unwrap(), version);
            for configured in [None, native.to_str(), guest.to_str()] {
                let detected = detect_tools(&bin, "al-run", configured);
                assert_eq!(detected.layer_bench_path.as_deref(), guest.to_str());
                assert!(detected.layer_bench_managed);
            }
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_non_github_release_urls() {
        assert!(is_allowed_release_url(
            "https://github.com/Androtim/AnotherLayer/releases/download/build-2/a.zip"
        ));
        assert!(is_allowed_release_url(
            "https://objects.githubusercontent.com/abc/def"
        ));
        assert!(!is_allowed_release_url("http://github.com/a/b.zip"));
        assert!(!is_allowed_release_url("https://evil.example.com/a.zip"));
    }

    #[test]
    fn parses_offline_github_release_json_for_both_repos() {
        let anotherlayer_list_json = r#"[
  {
    "tag_name": "draft-build-4",
    "name": "Draft Build 4",
    "draft": true,
    "assets": [
      {
        "name": "AnotherLayer-build-4-windows-x86_64.zip",
        "browser_download_url": "https://github.com/Androtim/AnotherLayer/releases/download/draft-build-4/AnotherLayer-build-4-windows-x86_64.zip",
        "size": 1024
      }
    ]
  },
  {
    "tag_name": "empty-release",
    "name": "Empty",
    "draft": false,
    "assets": []
  },
  {
    "tag_name": "build-3",
    "name": "",
    "draft": false,
    "assets": [
      {
        "name": "AnotherLayer-build-3-windows-x86_64.zip",
        "browser_download_url": "https://evil.example.com/spoofed.zip",
        "size": 999
      },
      {
        "name": "AnotherLayer-build-3-windows-x86_64.zip",
        "browser_download_url": "https://github.com/Androtim/AnotherLayer/releases/download/build-3/AnotherLayer-build-3-windows-x86_64.zip",
        "size": 4500000
      },
      {
        "name": "AnotherLayer-build-3-linux-x86_64.tar.gz",
        "browser_download_url": "https://github.com/Androtim/AnotherLayer/releases/download/build-3/AnotherLayer-build-3-linux-x86_64.tar.gz",
        "size": 4100000
      },
      {
        "name": "SHA256SUMS.txt",
        "browser_download_url": "https://github.com/Androtim/AnotherLayer/releases/download/build-3/SHA256SUMS.txt",
        "size": 256
      }
    ]
  }
]"#;

        let al = parse_github_releases_json(anotherlayer_list_json)
            .expect("should select first non-draft release with assets");
        assert_eq!(al.tag, "build-3");
        assert_eq!(al.version, "build-3");
        assert_eq!(al.assets.len(), 3, "spoofed non-GitHub URL must be dropped");
        let al_asset = select_tool_asset(ANOTHERLAYER_REPO, &al.assets)
            .expect("matching AnotherLayer platform asset");
        assert!(al_asset.name.to_ascii_lowercase().contains("anotherlayer"));
        assert!(al_asset.download_url.starts_with("https://github.com/"));
        assert!(find_sha256sums_asset(&al.assets).is_some());

        let layerbench_release_json = r#"{
  "tag_name": "v0.4.1",
  "name": "LayerBench v0.4.1",
  "draft": false,
  "assets": [
    {
      "name": "LayerBench-v0.4.1-linux-x86_64.tar.gz",
      "browser_download_url": "https://github.com/Androtim/LayerBench/releases/download/v0.4.1/LayerBench-v0.4.1-linux-x86_64.tar.gz",
      "size": 2200000
    },
    {
      "name": "LayerBench-v0.4.1-windows-x86_64.zip",
      "browser_download_url": "https://github.com/Androtim/LayerBench/releases/download/v0.4.1/LayerBench-v0.4.1-windows-x86_64.zip",
      "size": 2400000
    },
    {
      "name": "SHA256SUMS.txt",
      "browser_download_url": "https://github.com/Androtim/LayerBench/releases/download/v0.4.1/SHA256SUMS.txt",
      "size": 192
    }
  ]
}"#;

        let lb = parse_github_release_json(layerbench_release_json)
            .expect("should parse single LayerBench release JSON");
        assert_eq!(lb.tag, "v0.4.1");
        assert_eq!(lb.version, "LayerBench v0.4.1");
        let lb_asset = select_tool_asset(LAYERBENCH_REPO, &lb.assets)
            .expect("Windows LayerBench guest archive");
        let name = lb_asset.name.to_ascii_lowercase();
        assert!(name.contains("layerbench") && name.ends_with(".zip"));
        assert!(name.contains("windows") || name.contains("win64"));
        assert!(find_sha256sums_asset(&lb.assets).is_some());

        let drafts_only = r#"[{ "tag_name": "d1", "draft": true, "assets": [] }]"#;
        assert!(parse_github_releases_json(drafts_only).is_err());
    }

    #[test]
    #[ignore = "hits live GitHub API; rate-limited on shared CI runners"]
    fn live_github_release_metadata_resolves_both_repos() {
        let al = fetch_github_release(ANOTHERLAYER_REPO, Some("build-2"))
            .expect("AnotherLayer release metadata");
        let al_asset = select_tool_asset(ANOTHERLAYER_REPO, &al.assets)
            .expect("matching AnotherLayer platform asset");
        assert!(al_asset.name.to_ascii_lowercase().contains("anotherlayer"));
        assert!(find_sha256sums_asset(&al.assets).is_some());

        let lb = fetch_github_release(LAYERBENCH_REPO, Some("v0.4.1"))
            .expect("LayerBench release metadata");
        let lb_asset = select_tool_asset(LAYERBENCH_REPO, &lb.assets)
            .expect("Windows LayerBench guest archive");
        let name = lb_asset.name.to_ascii_lowercase();
        assert!(name.contains("layerbench") && name.ends_with(".zip"));
        assert!(name.contains("windows") || name.contains("win64"));
        assert!(find_sha256sums_asset(&lb.assets).is_some());
    }
}
