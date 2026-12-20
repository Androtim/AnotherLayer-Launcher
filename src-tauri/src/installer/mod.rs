use crate::catalog;
use crate::hardware;
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tar::Archive;
use zip::ZipArchive;

pub const ANOTHERLAYER_REPO: &str = "Androtim/AnotherLayer";
pub const LAYERBENCH_REPO: &str = "Androtim/LayerBench";
pub const LAUNCHER_REPO: &str = "Androtim/AnotherLayer-Launcher";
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LauncherUpdateResult {
    pub version: String,
    pub tag: String,
    pub asset_name: String,
    pub installed_path: String,
    pub sha256: String,
    pub sha256_verified: bool,
    pub action: String,
    pub should_exit: bool,
    pub message: String,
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

/// Validates that a launcher self-update URL is strictly HTTPS on
/// `github.com/Androtim/AnotherLayer-Launcher/releases/` or `anotherlayer.dev/`.
#[must_use]
pub fn is_allowed_launcher_update_url(raw: &str) -> bool {
    if !catalog::is_clean_https_url(raw) {
        return false;
    }
    let rest = raw.trim().strip_prefix("https://").unwrap_or("");
    let (host, path) = match rest.split_once('/') {
        Some((h, p)) => (h.to_ascii_lowercase(), format!("/{p}")),
        None => (rest.to_ascii_lowercase(), String::new()),
    };
    let clean_host = host.split(['?', '#']).next().unwrap_or("");
    if clean_host == "anotherlayer.dev" {
        return !path.is_empty() && path != "/";
    }
    if clean_host == "github.com" {
        return path
            .to_ascii_lowercase()
            .starts_with("/androtim/anotherlayer-launcher/releases/");
    }
    false
}

fn extract_https_redirect_host(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let rest = trimmed.strip_prefix("https://")?;
    if rest.is_empty() || rest.starts_with('/') {
        return None;
    }
    if rest.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') || authority.contains(':') {
        return None;
    }
    Some(authority.to_ascii_lowercase())
}

fn is_allowed_redirect_host(raw: &str) -> bool {
    let Some(host) = extract_https_redirect_host(raw) else {
        return false;
    };
    matches!(
        host.as_str(),
        "github.com"
            | "objects.githubusercontent.com"
            | "release-assets.githubusercontent.com"
            | "anotherlayer.dev"
    )
}

fn is_allowed_release_redirect_url(raw: &str) -> bool {
    let Some(host) = extract_https_redirect_host(raw) else {
        return false;
    };
    matches!(
        host.as_str(),
        "github.com" | "objects.githubusercontent.com" | "release-assets.githubusercontent.com"
    )
}

/// Picks the best Launcher installer/package asset for the current platform.
#[must_use]
pub fn select_launcher_platform_asset(
    assets: &[ReleaseAsset],
    is_windows: bool,
    running_appimage: bool,
) -> Option<&ReleaseAsset> {
    if is_windows {
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with("x64-setup.exe"))
            .or_else(|| {
                assets.iter().find(|a| {
                    let lower = a.name.to_ascii_lowercase();
                    lower.ends_with(".exe")
                        && (lower.contains("setup")
                            || lower.contains("windows")
                            || lower.contains("x64"))
                })
            })
    } else if running_appimage {
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(".appimage"))
    } else {
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(".deb"))
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".appimage"))
            })
    }
}

fn asset_name_from_url(url: &str, fallback: &str) -> String {
    let path_only = url.split(['?', '#']).next().unwrap_or(url);
    let seg = path_only.rsplit('/').next().unwrap_or("");
    let clean = Path::new(seg)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty() && !s.contains(".."))
        .unwrap_or(fallback);
    clean.to_owned()
}

/// Extracts a catalog-declared Launcher asset and mandatory SHA-256 for the target platform.
#[must_use]
pub fn resolve_launcher_asset_from_catalog(
    release: &catalog::ReleaseInfo,
    is_windows: bool,
    running_appimage: bool,
) -> Option<(ReleaseAsset, String)> {
    let assets = release.assets.as_ref()?;
    let picked = if is_windows {
        assets.windows.as_ref()?
    } else if running_appimage {
        assets.linux_appimage.as_ref()?
    } else {
        assets
            .linux_deb
            .as_ref()
            .or(assets.linux_appimage.as_ref())?
    };
    if !is_allowed_launcher_update_url(&picked.url) {
        return None;
    }
    let sha = catalog::normalize_sha256_hex(picked.sha256.as_deref()?)?;
    let fallback_name = if is_windows {
        "AnotherLayer-Launcher-x64-setup.exe"
    } else if running_appimage {
        "AnotherLayer-Launcher.AppImage"
    } else {
        "AnotherLayer-Launcher.deb"
    };
    Some((
        ReleaseAsset {
            name: asset_name_from_url(&picked.url, fallback_name),
            download_url: picked.url.clone(),
            size: 0,
        },
        sha,
    ))
}

/// Computes and strictly verifies the SHA-256 digest of a file on disk.
/// Deletes the file if the digest does not match `expected_hex`.
pub fn verify_file_sha256(path: &Path, expected_hex: &str) -> Result<String, String> {
    let clean_expected = catalog::normalize_sha256_hex(expected_hex).ok_or_else(|| {
        "SHA-256 verification failed: expected checksum is missing or invalid".to_owned()
    })?;
    let mut file =
        File::open(path).map_err(|e| format!("failed opening file for SHA-256 check: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("failed reading file for SHA-256 check: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    drop(file);

    let actual = sha256_hex_from_bytes(&hasher.finalize());
    if actual != clean_expected {
        let _ = fs::remove_file(path);
        return Err(format!(
            "SHA-256 verification failed (expected {clean_expected}, got {actual})"
        ));
    }
    Ok(actual)
}

/// Downloads a Launcher update asset with strict URL allowlist and mandatory SHA-256 verification.
pub fn download_launcher_asset_verified(
    url: &str,
    dest_file: &Path,
    expected_sha256: &str,
    size_hint: u64,
    mut on_percent: impl FnMut(u32),
) -> Result<String, String> {
    if !is_allowed_launcher_update_url(url) {
        return Err(
            "Launcher update URL must use HTTPS on github.com/Androtim/AnotherLayer-Launcher/releases/ or anotherlayer.dev/"
                .to_owned(),
        );
    }
    let clean_expected = catalog::normalize_sha256_hex(expected_sha256).ok_or_else(|| {
        "Refusing to download Launcher update without a valid SHA-256 checksum".to_owned()
    })?;
    let agent = crate::http::build_agent(DOWNLOAD_TIMEOUT_SECS)?;
    let resp = agent
        .get(url)
        .call()
        .map_err(|e| format!("Launcher update download failed: {e}"))?;
    if !is_allowed_redirect_host(resp.get_url()) {
        return Err("Launcher update redirected to a disallowed host".to_owned());
    }
    if resp.status() != 200 {
        return Err(format!("Launcher update returned HTTP {}", resp.status()));
    }

    let content_len = resp
        .header("content-length")
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(size_hint);

    let mut out =
        File::create(dest_file).map_err(|e| format!("failed creating update file: {e}"))?;
    let mut reader = resp.into_reader().take(MAX_ARCHIVE_BYTES + 1);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32 * 1024];
    let mut written: u64 = 0;
    let mut last_pct: u32 = 0;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Launcher download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        written += n as u64;
        if written > MAX_ARCHIVE_BYTES {
            let _ = fs::remove_file(dest_file);
            return Err("downloaded update exceeded maximum safety limit".to_owned());
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n])
            .map_err(|e| format!("failed writing update to disk: {e}"))?;
        if let Some(raw_pct) = written.saturating_mul(100).checked_div(content_len) {
            let pct = raw_pct.min(100) as u32;
            if pct >= last_pct + 3 || pct == 100 {
                last_pct = pct;
                on_percent(pct);
            }
        }
    }
    out.flush()
        .map_err(|e| format!("failed flushing update to disk: {e}"))?;
    drop(out);

    let actual = sha256_hex_from_bytes(&hasher.finalize());
    if actual != clean_expected {
        let _ = fs::remove_file(dest_file);
        return Err(format!(
            "SHA-256 verification failed (expected {clean_expected}, got {actual})"
        ));
    }
    Ok(actual)
}

/// Parsed direct release metadata plus lowercase-filename -> SHA-256 map.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ResolvedRelease {
    metadata: ReleaseMetadata,
    checksums: HashMap<String, String>,
}

/// Builds the direct, rate-limit-free GitHub Releases CDN URL for `SHA256SUMS.txt`.
#[must_use]
pub fn build_direct_sha256sums_url(owner_repo: &str, tag: &str) -> String {
    format!(
        "https://github.com/{}/releases/download/{}/SHA256SUMS.txt",
        owner_repo.trim(),
        tag.trim()
    )
}

/// Builds the direct, rate-limit-free GitHub Releases CDN URL for a named release asset.
#[must_use]
pub fn build_direct_asset_url(owner_repo: &str, tag: &str, asset_name: &str) -> String {
    format!(
        "https://github.com/{}/releases/download/{}/{}",
        owner_repo.trim(),
        tag.trim(),
        asset_name.trim()
    )
}

fn is_safe_release_asset_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains("..")
        && !name.chars().any(|c| {
            c.is_control() || c.is_whitespace() || matches!(c, '/' | '\\' | '?' | '#' | '%')
        })
}

fn is_safe_release_tag(tag: &str) -> bool {
    !tag.is_empty()
        && !tag.contains("..")
        && !tag.chars().any(|c| {
            c.is_control() || c.is_whitespace() || matches!(c, '/' | '\\' | '?' | '#' | '%')
        })
}

/// Parses all valid `<sha256> <filename>` lines from a `SHA256SUMS.txt` file.
#[must_use]
pub fn parse_sha256sums_entries(raw: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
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
        let stripped = name_part.trim_start_matches('*');
        let clean_name = stripped.strip_prefix("./").unwrap_or(stripped);
        if !is_safe_release_asset_name(clean_name) {
            continue;
        }
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        entries.push((clean_name.to_owned(), hash.to_ascii_lowercase()));
    }
    entries
}

/// Builds `ReleaseMetadata` and a SHA-256 lookup map directly from `SHA256SUMS.txt`,
/// requiring zero `api.github.com` requests.
pub fn release_metadata_from_sha256sums(
    owner_repo: &str,
    tag: &str,
    raw_sums: &str,
) -> Result<(ReleaseMetadata, HashMap<String, String>), String> {
    let clean_repo = owner_repo.trim();
    let clean_tag = tag.trim();
    if clean_repo.is_empty() || !is_safe_release_tag(clean_tag) {
        return Err("release repository or tag is invalid".to_owned());
    }
    let parsed = parse_sha256sums_entries(raw_sums);
    let mut assets = Vec::new();
    let mut checksums = HashMap::new();
    for (name, sha) in parsed {
        let lower = name.to_ascii_lowercase();
        if lower == "sha256sums.txt" || lower == "sha256sums" {
            continue;
        }
        let download_url = build_direct_asset_url(clean_repo, clean_tag, &name);
        if !is_allowed_release_url(&download_url) {
            continue;
        }
        assets.push(ReleaseAsset {
            name,
            download_url,
            size: 0,
        });
        checksums.insert(lower, sha);
    }
    if assets.is_empty() {
        return Err(format!(
            "SHA256SUMS.txt for {clean_repo}@{clean_tag} contained no valid release assets"
        ));
    }
    let sums_url = build_direct_sha256sums_url(clean_repo, clean_tag);
    assets.push(ReleaseAsset {
        name: "SHA256SUMS.txt".to_owned(),
        download_url: sums_url,
        size: 0,
    });
    Ok((
        ReleaseMetadata {
            tag: clean_tag.to_owned(),
            version: clean_tag.to_owned(),
            assets,
        },
        checksums,
    ))
}

/// Extracts a release tag from a GitHub `/releases/latest` HTTP `Location` redirect header.
#[must_use]
pub fn parse_tag_from_releases_redirect(location: &str, owner_repo: &str) -> Option<String> {
    let trimmed = location.trim();
    if !catalog::is_clean_https_url(trimmed) {
        return None;
    }
    let prefix = format!("https://github.com/{}/releases/tag/", owner_repo.trim());
    if trimmed.len() <= prefix.len() {
        return None;
    }
    let head = trimmed.get(..prefix.len())?;
    if !head.eq_ignore_ascii_case(&prefix) {
        return None;
    }
    let tail = trimmed.get(prefix.len()..)?;
    let raw_tag = tail.split(['/', '?', '#']).next().unwrap_or("");
    is_safe_release_tag(raw_tag).then(|| raw_tag.to_owned())
}

/// Resolves the latest non-prerelease tag via the GitHub web redirect (zero `api.github.com` quota).
pub fn resolve_latest_tag_via_redirect(owner_repo: &str) -> Result<String, String> {
    let clean_repo = owner_repo.trim();
    let url = format!("https://github.com/{clean_repo}/releases/latest");
    let agent = crate::http::build_agent_no_redirect(METADATA_TIMEOUT_SECS)?;
    let resp = agent
        .get(&url)
        .call()
        .map_err(|e| format!("could not resolve latest release redirect for {clean_repo}: {e}"))?;
    if !matches!(resp.status(), 301 | 302 | 303 | 307 | 308) {
        return Err(format!(
            "GitHub releases/latest returned HTTP {} instead of a tag redirect for {clean_repo}",
            resp.status()
        ));
    }
    let location = resp.header("location").ok_or_else(|| {
        format!("GitHub releases/latest redirect for {clean_repo} had no Location header")
    })?;
    parse_tag_from_releases_redirect(location, clean_repo).ok_or_else(|| {
        format!(
            "GitHub releases/latest for {clean_repo} did not redirect to a specific release tag"
        )
    })
}

/// Formats a GitHub API HTTP status into a clear, user-friendly plain-English error message.
#[must_use]
pub fn format_github_api_status_error(
    owner_repo: &str,
    tag: Option<&str>,
    status: u16,
    rate_limit_remaining: Option<&str>,
) -> String {
    let clean_repo = owner_repo.trim();
    let target = match tag.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => format!("{clean_repo}@{t}"),
        None => clean_repo.to_owned(),
    };
    let releases_url = format!("https://github.com/{clean_repo}/releases");
    let rate_limited = status == 429
        || (status == 403 && matches!(rate_limit_remaining.map(str::trim), Some("0") | None));
    if rate_limited {
        format!(
            "GitHub's hourly request limit (60 requests/hour per IP) was reached while checking {target}. Wait a bit and retry, or open {releases_url} in your browser."
        )
    } else if status == 403 {
        format!(
            "GitHub denied access (HTTP 403) while checking {target}. Wait a bit and retry, or open {releases_url} in your browser."
        )
    } else {
        format!(
            "GitHub returned HTTP {status} while checking {target}. Retry shortly, or open {releases_url} in your browser."
        )
    }
}

fn format_github_api_error(owner_repo: &str, tag: Option<&str>, err: &ureq::Error) -> String {
    match err {
        ureq::Error::Status(status, resp) => format_github_api_status_error(
            owner_repo,
            tag,
            *status,
            resp.header("x-ratelimit-remaining"),
        ),
        ureq::Error::Transport(t) => {
            let target = match tag.map(str::trim).filter(|s| !s.is_empty()) {
                Some(s) => format!("{owner_repo}@{s}"),
                None => owner_repo.to_owned(),
            };
            format!("could not reach GitHub for {target}: {t}")
        }
    }
}

fn is_rate_limit_error(err: &ureq::Error) -> bool {
    matches!(
        err,
        ureq::Error::Status(429, _) | ureq::Error::Status(403, _)
    )
}

fn fetch_direct_release_by_tag(owner_repo: &str, tag: &str) -> Result<ResolvedRelease, String> {
    let clean_tag = tag.trim();
    if !is_safe_release_tag(clean_tag) {
        return Err("release tag is empty or invalid".to_owned());
    }
    let sums_url = build_direct_sha256sums_url(owner_repo, clean_tag);
    let raw_sums = fetch_sha256sums_text(&sums_url)?;
    let (metadata, checksums) = release_metadata_from_sha256sums(owner_repo, clean_tag, &raw_sums)?;
    Ok(ResolvedRelease {
        metadata,
        checksums,
    })
}

fn fetch_github_api_release_by_tag(owner_repo: &str, tag: &str) -> Result<ReleaseMetadata, String> {
    let clean_tag = tag.trim();
    if clean_tag.is_empty() {
        return Err("release tag cannot be empty".to_owned());
    }
    let agent = crate::http::build_agent(METADATA_TIMEOUT_SECS)?;
    let tag_url = format!("https://api.github.com/repos/{owner_repo}/releases/tags/{clean_tag}");
    let resp = agent
        .get(&tag_url)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format_github_api_error(owner_repo, Some(clean_tag), &e))?;
    if resp.status() != 200 {
        return Err(format_github_api_status_error(
            owner_repo,
            Some(clean_tag),
            resp.status(),
            resp.header("x-ratelimit-remaining"),
        ));
    }
    let rel: GhRelease = resp
        .into_json()
        .map_err(|e| format!("invalid GitHub release JSON: {e}"))?;
    Ok(convert_gh_release(rel))
}

/// Fetches a release by exact tag, preferring direct `SHA256SUMS.txt` on GitHub Releases CDN
/// (zero `api.github.com` quota) and falling back to `api.github.com` only if unavailable.
pub fn fetch_github_release_by_tag(owner_repo: &str, tag: &str) -> Result<ReleaseMetadata, String> {
    let clean_tag = tag.trim();
    if clean_tag.is_empty() {
        return Err("release tag cannot be empty".to_owned());
    }
    if let Ok(resolved) = fetch_direct_release_by_tag(owner_repo, clean_tag) {
        return Ok(resolved.metadata);
    }
    fetch_github_api_release_by_tag(owner_repo, clean_tag)
}

#[cfg(any(unix, test))]
fn replace_appimage_atomic(verified_file: &Path, target_appimage: &Path) -> Result<(), String> {
    let parent = target_appimage
        .parent()
        .ok_or_else(|| "AppImage path has no parent directory".to_owned())?;
    let staged = parent.join(format!(".AnotherLayer-Launcher-{}.tmp", timestamp_nanos()));
    fs::copy(verified_file, &staged)
        .map_err(|e| format!("failed staging updated AppImage: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&staged)
            .map_err(|e| format!("failed reading staged AppImage permissions: {e}"))?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&staged, perms)
            .map_err(|e| format!("failed marking updated AppImage executable: {e}"))?;
    }
    if let Err(e) = fs::rename(&staged, target_appimage) {
        let _ = fs::remove_file(&staged);
        return Err(format!("failed replacing AppImage atomically: {e}"));
    }
    Ok(())
}

/// Downloads, strictly SHA-256 verifies, and applies a Launcher update for the active channel.
pub fn install_launcher_update_for_release(
    release_info: &catalog::ReleaseInfo,
    data_dir: &Path,
    mut on_progress: impl FnMut(InstallProgress),
) -> Result<LauncherUpdateResult, String> {
    let is_windows = cfg!(windows);
    let appimage_env = if is_windows {
        None
    } else {
        std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .filter(|p| p.is_file())
    };
    let running_appimage = appimage_env.is_some();

    on_progress(InstallProgress {
        tool: "launcher".to_owned(),
        stage: "metadata".to_owned(),
        percent: 8,
        message: format!("Preparing Launcher {} update...", release_info.version),
    });

    let (asset, expected_sha256) = if let Some(pair) =
        resolve_launcher_asset_from_catalog(release_info, is_windows, running_appimage)
    {
        pair
    } else {
        on_progress(InstallProgress {
            tool: "launcher".to_owned(),
            stage: "checksum".to_owned(),
            percent: 16,
            message: format!("Fetching SHA-256 checksums for {}...", release_info.tag),
        });
        match fetch_direct_release_by_tag(LAUNCHER_REPO, &release_info.tag) {
            Ok(resolved) => {
                let selected = select_launcher_platform_asset(
                    &resolved.metadata.assets,
                    is_windows,
                    running_appimage,
                )
                .ok_or_else(|| {
                    format!(
                        "no compatible Launcher download found in {LAUNCHER_REPO}@{}",
                        resolved.metadata.tag
                    )
                })?
                .clone();
                if !is_allowed_launcher_update_url(&selected.download_url) {
                    return Err(
                        "Launcher release asset URL is not on the allowed HTTPS update host list"
                            .to_owned(),
                    );
                }
                let expected = resolved
                    .checksums
                    .get(&selected.name.to_ascii_lowercase())
                    .cloned()
                    .ok_or_else(|| {
                        format!(
                            "SHA-256 checksum not found for {}; refusing to run an unverified update",
                            selected.name
                        )
                    })?;
                (selected, expected)
            }
            Err(_) => {
                let gh = fetch_github_api_release_by_tag(LAUNCHER_REPO, &release_info.tag)?;
                let selected =
                    select_launcher_platform_asset(&gh.assets, is_windows, running_appimage)
                        .ok_or_else(|| {
                            format!(
                                "no compatible Launcher download found in {LAUNCHER_REPO}@{}",
                                gh.tag
                            )
                        })?
                        .clone();
                if !is_allowed_launcher_update_url(&selected.download_url) {
                    return Err(
                        "Launcher release asset URL is not on the allowed HTTPS update host list"
                            .to_owned(),
                    );
                }
                let sums_asset = find_sha256sums_asset(&gh.assets).ok_or_else(|| {
                    format!(
                        "SHA256SUMS.txt missing from {LAUNCHER_REPO}@{}; refusing to run an unverified update",
                        gh.tag
                    )
                })?;
                let raw_sums = fetch_sha256sums_text(&sums_asset.download_url)?;
                let expected = parse_sha256sums(&raw_sums, &selected.name).ok_or_else(|| {
                    format!(
                        "SHA-256 checksum not found for {}; refusing to run an unverified update",
                        selected.name
                    )
                })?;
                (selected, expected)
            }
        }
    };

    let updates_dir = data_dir.join("updates");
    fs::create_dir_all(&updates_dir).map_err(|e| format!("failed creating updates folder: {e}"))?;
    let safe_name = asset_name_from_url(&asset.name, "launcher-update");
    let dest_file = updates_dir.join(&safe_name);
    let _ = fs::remove_file(&dest_file);

    on_progress(InstallProgress {
        tool: "launcher".to_owned(),
        stage: "download".to_owned(),
        percent: 22,
        message: format!("Downloading {safe_name}..."),
    });

    let verified_sha256 = download_launcher_asset_verified(
        &asset.download_url,
        &dest_file,
        &expected_sha256,
        asset.size,
        |pct| {
            let scaled = 22 + (pct * 68) / 100;
            on_progress(InstallProgress {
                tool: "launcher".to_owned(),
                stage: "download".to_owned(),
                percent: scaled,
                message: format!("Downloading {safe_name} ({pct}%)..."),
            });
        },
    )?;

    on_progress(InstallProgress {
        tool: "launcher".to_owned(),
        stage: "verify".to_owned(),
        percent: 94,
        message: "SHA-256 verified. Preparing update...".to_owned(),
    });

    #[cfg(windows)]
    {
        std::process::Command::new(&dest_file)
            .spawn()
            .map_err(|e| format!("failed launching verified installer: {e}"))?;
        on_progress(InstallProgress {
            tool: "launcher".to_owned(),
            stage: "done".to_owned(),
            percent: 100,
            message: format!("Verified installer started for v{}.", release_info.version),
        });
        Ok(LauncherUpdateResult {
            version: release_info.version.clone(),
            tag: release_info.tag.clone(),
            asset_name: safe_name,
            installed_path: dest_file.display().to_string(),
            sha256: verified_sha256,
            sha256_verified: true,
            action: "installer_launched".to_owned(),
            should_exit: true,
            message: format!(
                "Started verified installer for Launcher v{} (SHA-256 verified). Closing Launcher so the update can complete.",
                release_info.version
            ),
        })
    }

    #[cfg(not(windows))]
    {
        if let Some(target_appimage) = appimage_env {
            replace_appimage_atomic(&dest_file, &target_appimage)?;
            let _ = fs::remove_file(&dest_file);
            std::process::Command::new(&target_appimage)
                .spawn()
                .map_err(|e| format!("failed relaunching updated AppImage: {e}"))?;
            on_progress(InstallProgress {
                tool: "launcher".to_owned(),
                stage: "done".to_owned(),
                percent: 100,
                message: format!(
                    "Updated AppImage to v{} (SHA-256 verified).",
                    release_info.version
                ),
            });
            return Ok(LauncherUpdateResult {
                version: release_info.version.clone(),
                tag: release_info.tag.clone(),
                asset_name: safe_name,
                installed_path: target_appimage.display().to_string(),
                sha256: verified_sha256,
                sha256_verified: true,
                action: "appimage_replaced".to_owned(),
                should_exit: true,
                message: format!(
                    "Updated AnotherLayer Launcher to v{} (SHA-256 verified). Restarting now.",
                    release_info.version
                ),
            });
        }

        let _ = std::process::Command::new("xdg-open")
            .arg(&updates_dir)
            .spawn();
        on_progress(InstallProgress {
            tool: "launcher".to_owned(),
            stage: "done".to_owned(),
            percent: 100,
            message: format!("Downloaded verified update {safe_name} (SHA-256 verified)."),
        });
        Ok(LauncherUpdateResult {
            version: release_info.version.clone(),
            tag: release_info.tag.clone(),
            asset_name: safe_name.clone(),
            installed_path: dest_file.display().to_string(),
            sha256: verified_sha256,
            sha256_verified: true,
            action: "downloaded_opened".to_owned(),
            should_exit: false,
            message: format!(
                "Downloaded verified package {safe_name} (SHA-256 verified) and opened the updates folder."
            ),
        })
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
        "github.com"
            | "api.github.com"
            | "objects.githubusercontent.com"
            | "release-assets.githubusercontent.com"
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

fn fetch_github_api_release(
    owner_repo: &str,
    fallback_tag: Option<&str>,
) -> Result<ReleaseMetadata, String> {
    let agent = crate::http::build_agent(METADATA_TIMEOUT_SECS)?;

    let list_url = format!("https://api.github.com/repos/{owner_repo}/releases?per_page=10");
    match agent
        .get(&list_url)
        .set("Accept", "application/vnd.github+json")
        .call()
    {
        Ok(resp) if resp.status() == 200 => {
            if let Ok(releases) = resp.into_json::<Vec<GhRelease>>() {
                if let Some(best) = select_best_gh_release(releases) {
                    return Ok(best);
                }
            }
        }
        Ok(resp) if matches!(resp.status(), 403 | 429) => {
            return Err(format_github_api_status_error(
                owner_repo,
                fallback_tag,
                resp.status(),
                resp.header("x-ratelimit-remaining"),
            ));
        }
        Err(ref e) if is_rate_limit_error(e) => {
            return Err(format_github_api_error(owner_repo, fallback_tag, e));
        }
        _ => {}
    }

    if let Some(tag) = fallback_tag.map(str::trim).filter(|t| !t.is_empty()) {
        return fetch_github_api_release_by_tag(owner_repo, tag);
    }

    let latest_url = format!("https://api.github.com/repos/{owner_repo}/releases/latest");
    let resp = agent
        .get(&latest_url)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format_github_api_error(owner_repo, None, &e))?;
    if resp.status() != 200 {
        return Err(format_github_api_status_error(
            owner_repo,
            None,
            resp.status(),
            resp.header("x-ratelimit-remaining"),
        ));
    }
    let rel: GhRelease = resp
        .into_json()
        .map_err(|e| format!("invalid GitHub release JSON: {e}"))?;
    Ok(convert_gh_release(rel))
}

fn resolve_release_direct_first(
    owner_repo: &str,
    target_tag: Option<&str>,
    fallback_tag: Option<&str>,
) -> Result<ResolvedRelease, String> {
    if let Some(exact) = target_tag.map(str::trim).filter(|t| !t.is_empty()) {
        if let Ok(resolved) = fetch_direct_release_by_tag(owner_repo, exact) {
            return Ok(resolved);
        }
        return Ok(ResolvedRelease {
            metadata: fetch_github_api_release_by_tag(owner_repo, exact)?,
            checksums: HashMap::new(),
        });
    }

    if let Ok(latest_tag) = resolve_latest_tag_via_redirect(owner_repo) {
        if let Ok(resolved) = fetch_direct_release_by_tag(owner_repo, &latest_tag) {
            return Ok(resolved);
        }
    }

    if let Some(fb) = fallback_tag.map(str::trim).filter(|t| !t.is_empty()) {
        if let Ok(resolved) = fetch_direct_release_by_tag(owner_repo, fb) {
            return Ok(resolved);
        }
    }

    Ok(ResolvedRelease {
        metadata: fetch_github_api_release(owner_repo, fallback_tag)?,
        checksums: HashMap::new(),
    })
}

/// Queries GitHub Releases for `owner_repo`, preferring direct GitHub Releases CDN redirects
/// and `SHA256SUMS.txt` (zero `api.github.com` quota) and supporting prerelease-only repos.
pub fn fetch_github_release(
    owner_repo: &str,
    fallback_tag: Option<&str>,
) -> Result<ReleaseMetadata, String> {
    Ok(resolve_release_direct_first(owner_repo, None, fallback_tag)?.metadata)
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
    if !is_allowed_release_redirect_url(resp.get_url()) {
        return Err("SHA256SUMS redirect URL is not an allowed GitHub HTTPS URL".to_owned());
    }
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
    if !is_allowed_release_redirect_url(resp.get_url()) {
        return Err("download redirected to a disallowed host".to_owned());
    }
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
    on_progress: impl FnMut(InstallProgress),
) -> Result<InstallResult, String> {
    install_tool_from_repo_checked(
        tool_id,
        display_name,
        owner_repo,
        None,
        fallback_tag,
        false,
        expected_binaries,
        bin_dir,
        on_progress,
    )
}

/// Downloads, SHA-256 verifies, extracts, and atomically installs a tool under `bin_dir`,
/// optionally targeting an exact channel tag and requiring a published SHA-256 checksum.
#[allow(clippy::too_many_arguments)]
pub fn install_tool_from_repo_checked(
    tool_id: &str,
    display_name: &str,
    owner_repo: &str,
    target_tag: Option<&str>,
    fallback_tag: Option<&str>,
    require_sha256: bool,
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

    let resolved = resolve_release_direct_first(owner_repo, target_tag, fallback_tag)?;
    let release = resolved.metadata;
    let asset = select_tool_asset(owner_repo, &release.assets).ok_or_else(|| {
        format!(
            "no compatible download found in {owner_repo}@{}",
            release.tag
        )
    })?;

    let expected_sha256 = if let Some(hash) = resolved
        .checksums
        .get(&asset.name.to_ascii_lowercase())
        .cloned()
    {
        Some(hash)
    } else if let Some(sums_asset) = find_sha256sums_asset(&release.assets) {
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

    if require_sha256 && expected_sha256.is_none() {
        return Err(format!(
            "SHA-256 checksum not found for {}; refusing automatic update",
            asset.name
        ));
    }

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
    fn launcher_update_url_allowlist_and_platform_selection() {
        assert!(is_allowed_launcher_update_url(
            "https://github.com/Androtim/AnotherLayer-Launcher/releases/download/v0.1.6/AnotherLayer-Launcher_0.1.6_x64-setup.exe"
        ));
        assert!(is_allowed_launcher_update_url(
            "https://anotherlayer.dev/launcher/AnotherLayer-Launcher_0.1.6_x64-setup.exe"
        ));
        assert!(!is_allowed_launcher_update_url(
            "http://github.com/Androtim/AnotherLayer-Launcher/releases/download/v0.1.6/a.exe"
        ));
        assert!(!is_allowed_launcher_update_url(
            "https://github.com/evil/AnotherLayer-Launcher/releases/download/v0.1.6/a.exe"
        ));
        assert!(!is_allowed_launcher_update_url(
            "https://github.com/Androtim/AnotherLayer/releases/download/build-2/a.zip"
        ));
        assert!(!is_allowed_launcher_update_url(
            "https://evil-anotherlayer.dev/launcher/a.exe"
        ));
        assert!(!is_allowed_launcher_update_url(
            "https://anotherlayer.dev.evil.com/launcher/a.exe"
        ));
        assert!(!is_allowed_launcher_update_url("https://anotherlayer.dev/"));
        assert!(!is_allowed_launcher_update_url("https://example.com/a.exe"));

        let assets = vec![
            ReleaseAsset {
                name: "AnotherLayer-Launcher_0.1.6_x64_en-US.msi".into(),
                download_url: "https://github.com/Androtim/AnotherLayer-Launcher/releases/download/v0.1.6/AnotherLayer-Launcher_0.1.6_x64_en-US.msi".into(),
                size: 10,
            },
            ReleaseAsset {
                name: "AnotherLayer-Launcher_0.1.6_x64-setup.exe".into(),
                download_url: "https://github.com/Androtim/AnotherLayer-Launcher/releases/download/v0.1.6/AnotherLayer-Launcher_0.1.6_x64-setup.exe".into(),
                size: 20,
            },
            ReleaseAsset {
                name: "AnotherLayer-Launcher_0.1.6_amd64.AppImage".into(),
                download_url: "https://github.com/Androtim/AnotherLayer-Launcher/releases/download/v0.1.6/AnotherLayer-Launcher_0.1.6_amd64.AppImage".into(),
                size: 30,
            },
            ReleaseAsset {
                name: "AnotherLayer-Launcher_0.1.6_amd64.deb".into(),
                download_url: "https://github.com/Androtim/AnotherLayer-Launcher/releases/download/v0.1.6/AnotherLayer-Launcher_0.1.6_amd64.deb".into(),
                size: 40,
            },
        ];

        assert_eq!(
            select_launcher_platform_asset(&assets, true, false).map(|a| a.name.as_str()),
            Some("AnotherLayer-Launcher_0.1.6_x64-setup.exe")
        );
        assert_eq!(
            select_launcher_platform_asset(&assets, false, true).map(|a| a.name.as_str()),
            Some("AnotherLayer-Launcher_0.1.6_amd64.AppImage")
        );
        assert_eq!(
            select_launcher_platform_asset(&assets, false, false).map(|a| a.name.as_str()),
            Some("AnotherLayer-Launcher_0.1.6_amd64.deb")
        );
    }

    #[test]
    fn launcher_sha256_verification_accepts_match_and_deletes_tampered_file() {
        let root = temp_dir("launcher_sha");
        let payload = b"AnotherLayer-Launcher verified bytes";
        let expected = {
            let mut h = Sha256::new();
            h.update(payload);
            sha256_hex_from_bytes(&h.finalize())
        };

        let good = root.join("setup.exe");
        fs::write(&good, payload).unwrap();
        assert_eq!(
            verify_file_sha256(&good, &expected.to_ascii_uppercase()).unwrap(),
            expected
        );
        assert!(good.is_file());

        // Invalid or empty checksum must fail.
        assert!(verify_file_sha256(&good, "").is_err());
        assert!(verify_file_sha256(&good, "not-a-valid-hash").is_err());

        // Mismatched hash must fail AND remove the tampered file.
        let bad = root.join("tampered.exe");
        fs::write(&bad, b"tampered bytes").unwrap();
        assert!(verify_file_sha256(&bad, &expected).is_err());
        assert!(!bad.exists(), "tampered file must be deleted immediately");

        // Atomic AppImage replacement swaps file contents cleanly.
        let target = root.join("AnotherLayer-Launcher.AppImage");
        fs::write(&target, b"old-appimage").unwrap();
        replace_appimage_atomic(&good, &target).unwrap();
        assert_eq!(fs::read(&target).unwrap(), payload);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resolves_launcher_asset_from_catalog_only_with_valid_url_and_sha256() {
        let good_sha = "1".repeat(64);
        let rel = catalog::ReleaseInfo {
            version: "0.1.6".to_owned(),
            tag: "v0.1.6".to_owned(),
            release_url: "https://github.com/Androtim/AnotherLayer-Launcher/releases/tag/v0.1.6"
                .to_owned(),
            notes: None,
            assets: Some(catalog::ReleaseAssets {
                windows: Some(catalog::PlatformAssetInfo {
                    url: "https://anotherlayer.dev/launcher/AnotherLayer-Launcher_0.1.6_x64-setup.exe".to_owned(),
                    sha256: Some(good_sha.clone()),
                }),
                linux_appimage: Some(catalog::PlatformAssetInfo {
                    url: "https://evil.example.com/bad.AppImage".to_owned(),
                    sha256: Some(good_sha.clone()),
                }),
                linux_deb: Some(catalog::PlatformAssetInfo {
                    url: "https://anotherlayer.dev/launcher/AnotherLayer-Launcher_0.1.6_amd64.deb".to_owned(),
                    sha256: None,
                }),
                linux_tar: None,
            }),
        };

        let (win_asset, win_sha) =
            resolve_launcher_asset_from_catalog(&rel, true, false).expect("valid windows asset");
        assert_eq!(win_asset.name, "AnotherLayer-Launcher_0.1.6_x64-setup.exe");
        assert_eq!(win_sha, good_sha);

        assert!(
            resolve_launcher_asset_from_catalog(&rel, false, true).is_none(),
            "disallowed host must be rejected"
        );
        assert!(
            resolve_launcher_asset_from_catalog(&rel, false, false).is_none(),
            "asset missing mandatory SHA-256 must be rejected"
        );
    }

    #[test]
    fn resolves_direct_sha256sums_for_all_three_repos_without_github_api() {
        // Exact SHA256SUMS.txt formats served from github.com/.../releases/download/<tag>/SHA256SUMS.txt
        let core_sums = "\
8d973195ab45dae5ab730a9523c2e99ecdfd0922aba5a97eb157a47be297f653  AnotherLayer-build-3-windows-x86_64.zip
f9aff069d7816eade70055dd2d4d5db24a083275f84571bdb2ddd25112270f6d  AnotherLayer-build-3-linux-x86_64.tar.gz
";
        let (core_rel, core_sums_map) =
            release_metadata_from_sha256sums(ANOTHERLAYER_REPO, "build-3", core_sums)
                .expect("core direct metadata");
        assert_eq!(core_rel.tag, "build-3");
        let core_win = select_platform_asset(&core_rel.assets, true).expect("core windows zip");
        assert_eq!(core_win.name, "AnotherLayer-build-3-windows-x86_64.zip");
        assert_eq!(
            core_win.download_url,
            "https://github.com/Androtim/AnotherLayer/releases/download/build-3/AnotherLayer-build-3-windows-x86_64.zip"
        );
        assert_eq!(
            core_sums_map
                .get(&core_win.name.to_ascii_lowercase())
                .map(String::as_str),
            Some("8d973195ab45dae5ab730a9523c2e99ecdfd0922aba5a97eb157a47be297f653")
        );
        let core_linux = select_platform_asset(&core_rel.assets, false).expect("core linux tar.gz");
        assert_eq!(core_linux.name, "AnotherLayer-build-3-linux-x86_64.tar.gz");
        assert_eq!(
            core_sums_map
                .get(&core_linux.name.to_ascii_lowercase())
                .map(String::as_str),
            Some("f9aff069d7816eade70055dd2d4d5db24a083275f84571bdb2ddd25112270f6d")
        );
        assert!(core_rel
            .assets
            .iter()
            .all(|a| !a.download_url.contains("api.github.com")));
        assert!(find_sha256sums_asset(&core_rel.assets).is_some());

        let lb_sums = "\
aefc41472d9541d419cabd8c348c30c50447eaa02d5aeb2a2ec330e6e87f3a28  LayerBench-v0.4.1-windows-x86_64.zip
d46f55bcddc1739f15e7b4624589839ce3cf34c77a2aa63a91bac39ae9cde4c9  LayerBench-v0.4.1-linux-x86_64.tar.gz
";
        let (lb_rel, lb_sums_map) =
            release_metadata_from_sha256sums(LAYERBENCH_REPO, "v0.4.1", lb_sums)
                .expect("layerbench direct metadata");
        let lb_asset = select_tool_asset(LAYERBENCH_REPO, &lb_rel.assets)
            .expect("layerbench always selects windows guest zip");
        assert_eq!(lb_asset.name, "LayerBench-v0.4.1-windows-x86_64.zip");
        assert_eq!(
            lb_asset.download_url,
            "https://github.com/Androtim/LayerBench/releases/download/v0.4.1/LayerBench-v0.4.1-windows-x86_64.zip"
        );
        assert_eq!(
            lb_sums_map
                .get(&lb_asset.name.to_ascii_lowercase())
                .map(String::as_str),
            Some("aefc41472d9541d419cabd8c348c30c50447eaa02d5aeb2a2ec330e6e87f3a28")
        );

        let launcher_sums = "\
de489f5c53f6e81548aba020b22bc7b565acd04a5c216f742a9f1b5591483acf  AnotherLayer.Launcher_0.1.5_amd64.AppImage
5ae9ffc83a76dfc1fcddca735a2b98e970f55342e6d0c58708b5ee73b0fe31cc  AnotherLayer.Launcher_0.1.5_amd64.deb
9c800d956380897a7dd8cd6b5b04d7dea23bed81c877a9c949e32c58984f1407  AnotherLayer.Launcher_0.1.5_x64-setup.exe
cce99d383e2a0643db986a4e51975a32b3a2c87c42afab2ec10448f343970bec  AnotherLayer.Launcher_0.1.5_x64_en-US.msi
";
        let (ln_rel, ln_sums_map) =
            release_metadata_from_sha256sums(LAUNCHER_REPO, "v0.1.5-alpha.2", launcher_sums)
                .expect("launcher direct metadata");
        let ln_win = select_launcher_platform_asset(&ln_rel.assets, true, false)
            .expect("launcher windows setup");
        assert_eq!(ln_win.name, "AnotherLayer.Launcher_0.1.5_x64-setup.exe");
        assert!(is_allowed_launcher_update_url(&ln_win.download_url));
        assert_eq!(
            ln_sums_map
                .get(&ln_win.name.to_ascii_lowercase())
                .map(String::as_str),
            Some("9c800d956380897a7dd8cd6b5b04d7dea23bed81c877a9c949e32c58984f1407")
        );
        let ln_appimage =
            select_launcher_platform_asset(&ln_rel.assets, false, true).expect("launcher appimage");
        assert_eq!(
            ln_appimage.name,
            "AnotherLayer.Launcher_0.1.5_amd64.AppImage"
        );
        let ln_deb =
            select_launcher_platform_asset(&ln_rel.assets, false, false).expect("launcher deb");
        assert_eq!(ln_deb.name, "AnotherLayer.Launcher_0.1.5_amd64.deb");
    }

    #[test]
    fn rejects_unsafe_sha256sums_entries_and_bad_tags() {
        let mixed = "\
# comment line
0000000000000000000000000000000000000000000000000000000000000000  ../escape.zip
1111111111111111111111111111111111111111111111111111111111111111  sub/dir.zip
2222222222222222222222222222222222222222222222222222222222222222  bad%20name.zip
notahash  valid.zip
3333333333333333333333333333333333333333333333333333333333333333 *./Good-windows-x86_64.zip
";
        let entries = parse_sha256sums_entries(mixed);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, "Good-windows-x86_64.zip");

        assert!(release_metadata_from_sha256sums(ANOTHERLAYER_REPO, "../bad", mixed).is_err());
        assert!(
            release_metadata_from_sha256sums(ANOTHERLAYER_REPO, "build-3", "# empty\n").is_err()
        );
    }

    #[test]
    fn parses_github_releases_latest_redirect_locations() {
        assert_eq!(
            parse_tag_from_releases_redirect(
                "https://github.com/Androtim/LayerBench/releases/tag/v0.4.1",
                LAYERBENCH_REPO
            )
            .as_deref(),
            Some("v0.4.1")
        );
        assert_eq!(
            parse_tag_from_releases_redirect(
                "https://github.com/Androtim/AnotherLayer/releases/tag/build-3?ref=latest",
                ANOTHERLAYER_REPO
            )
            .as_deref(),
            Some("build-3")
        );
        // Prerelease-only repos redirect to /releases with no tag
        assert!(parse_tag_from_releases_redirect(
            "https://github.com/Androtim/AnotherLayer/releases",
            ANOTHERLAYER_REPO
        )
        .is_none());
        // Disallowed hosts or mismatched repos are rejected
        assert!(parse_tag_from_releases_redirect(
            "https://evil.example.com/Androtim/LayerBench/releases/tag/v0.4.1",
            LAYERBENCH_REPO
        )
        .is_none());
        assert!(parse_tag_from_releases_redirect(
            "https://github.com/evil/LayerBench/releases/tag/v0.4.1",
            LAYERBENCH_REPO
        )
        .is_none());
    }

    #[test]
    fn allows_github_release_assets_redirect_host() {
        let signed = "https://release-assets.githubusercontent.com/github-production-release-asset/123/abc?sp=r&sv=2018-11-09&sig=xyz&jwt=tok";
        assert!(is_allowed_redirect_host(signed));
        assert!(is_allowed_release_redirect_url(signed));
        assert!(is_allowed_release_url(
            "https://release-assets.githubusercontent.com/github-production-release-asset/123/abc"
        ));
        assert!(!is_allowed_release_redirect_url(
            "https://github.com@evil.example.com/file.zip"
        ));
        assert!(!is_allowed_release_redirect_url(
            "http://release-assets.githubusercontent.com/file.zip"
        ));
    }

    #[test]
    fn formats_friendly_github_api_403_and_error_messages() {
        let rate_403 =
            format_github_api_status_error(ANOTHERLAYER_REPO, Some("build-3"), 403, Some("0"));
        assert!(rate_403.contains("60 requests/hour"));
        assert!(rate_403.contains("https://github.com/Androtim/AnotherLayer/releases"));
        assert!(rate_403.contains("retry"));
        assert!(!rate_403.contains('\u{2014}'));

        let rate_403_no_hdr =
            format_github_api_status_error(LAUNCHER_REPO, Some("v0.1.5-alpha.2"), 403, None);
        assert!(rate_403_no_hdr.contains("60 requests/hour"));
        assert!(!rate_403_no_hdr.contains('\u{2014}'));

        let rate_429 =
            format_github_api_status_error(LAYERBENCH_REPO, Some("v0.4.1"), 429, Some("5"));
        assert!(rate_429.contains("60 requests/hour"));

        let denied_403 =
            format_github_api_status_error(ANOTHERLAYER_REPO, Some("build-3"), 403, Some("42"));
        assert!(denied_403.contains("denied access"));
        assert!(!denied_403.contains('\u{2014}'));

        let server_500 = format_github_api_status_error(ANOTHERLAYER_REPO, None, 500, None);
        assert!(server_500.contains("HTTP 500"));
        assert!(!server_500.contains('\u{2014}'));
    }

    #[test]
    #[ignore = "hits live GitHub Releases CDN (zero api.github.com quota)"]
    fn live_direct_sha256sums_smoke_all_three_repos() {
        let core = fetch_direct_release_by_tag(ANOTHERLAYER_REPO, "build-3")
            .expect("direct build-3 SHA256SUMS.txt");
        let core_win = select_platform_asset(&core.metadata.assets, true).expect("core win zip");
        assert_eq!(core_win.name, "AnotherLayer-build-3-windows-x86_64.zip");
        assert!(core
            .checksums
            .contains_key(&core_win.name.to_ascii_lowercase()));

        let lb_tag = resolve_latest_tag_via_redirect(LAYERBENCH_REPO)
            .expect("LayerBench latest tag via redirect");
        let lb = fetch_direct_release_by_tag(LAYERBENCH_REPO, &lb_tag)
            .expect("direct LayerBench SHA256SUMS.txt");
        let lb_win = select_tool_asset(LAYERBENCH_REPO, &lb.metadata.assets)
            .expect("LayerBench windows zip");
        assert!(lb.checksums.contains_key(&lb_win.name.to_ascii_lowercase()));

        let ln = fetch_direct_release_by_tag(LAUNCHER_REPO, "v0.1.5-alpha.2")
            .expect("direct Launcher SHA256SUMS.txt");
        let ln_win = select_launcher_platform_asset(&ln.metadata.assets, true, false)
            .expect("Launcher windows setup");
        assert!(ln.checksums.contains_key(&ln_win.name.to_ascii_lowercase()));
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
