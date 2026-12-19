use crate::plugins::{self, OfficialPluginEntry};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::io::Read;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_CATALOG_URL: &str = "https://anotherlayer.dev/launcher/catalog.json";
pub const CURRENT_LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const CATALOG_SCHEMA_VERSION: u32 = 1;
pub const MAX_VISIBLE_BANNERS: usize = 3;
pub const MAX_OFFICIAL_PLUGINS: usize = 32;
pub const MAX_CATALOG_BYTES: u64 = 256 * 1024;
pub const FETCH_TIMEOUT_SECS: u64 = 5;

const DEFAULT_CORE_RELEASES_URL: &str = "https://github.com/Androtim/AnotherLayer/releases";
const DEFAULT_LAUNCHER_RELEASES_URL: &str =
    "https://github.com/Androtim/AnotherLayer-Launcher/releases";
const DEFAULT_LAYERBENCH_RELEASES_URL: &str = "https://github.com/Androtim/LayerBench/releases";

fn default_source() -> String {
    "live".to_owned()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemoteCatalog {
    pub schema_version: u32,
    pub updated_at: String,
    pub latest: LatestReleases,
    #[serde(default)]
    pub banners: Vec<BannerItem>,
    #[serde(default)]
    pub official_plugins: Vec<OfficialPluginEntry>,
    #[serde(default = "default_source")]
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BannerItem {
    pub id: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub severity: String,
    pub title: String,
    pub message: String,
    #[serde(default)]
    pub cta_label: Option<String>,
    #[serde(default)]
    pub cta_url: Option<String>,
    #[serde(default = "default_true")]
    pub dismissible: bool,
    #[serde(default)]
    pub min_launcher_version: Option<String>,
    #[serde(default)]
    pub max_launcher_version: Option<String>,
    #[serde(default)]
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LatestReleases {
    pub core: ReleaseInfo,
    pub launcher: ReleaseInfo,
    pub layerbench: ReleaseInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag: String,
    pub release_url: String,
    #[serde(default)]
    pub notes: Option<String>,
}

/// Safe fallback catalog returned whenever remote sync is offline or invalid.
#[must_use]
pub fn default_offline_catalog() -> RemoteCatalog {
    RemoteCatalog {
        schema_version: CATALOG_SCHEMA_VERSION,
        updated_at: "2026-12-18T21:00:00Z".to_owned(),
        latest: LatestReleases {
            core: ReleaseInfo {
                version: "Build 2".to_owned(),
                tag: "build-2".to_owned(),
                release_url: format!("{DEFAULT_CORE_RELEASES_URL}/tag/build-2"),
                notes: Some("Public Alpha Build 2 with LayerBench v0.4.1 support.".to_owned()),
            },
            launcher: ReleaseInfo {
                version: CURRENT_LAUNCHER_VERSION.to_owned(),
                tag: format!("v{CURRENT_LAUNCHER_VERSION}"),
                release_url: DEFAULT_LAUNCHER_RELEASES_URL.to_owned(),
                notes: None,
            },
            layerbench: ReleaseInfo {
                version: "0.4.1".to_owned(),
                tag: "v0.4.1".to_owned(),
                release_url: format!("{DEFAULT_LAYERBENCH_RELEASES_URL}/tag/v0.4.1"),
                notes: None,
            },
        },
        banners: Vec::new(),
        official_plugins: plugins::official_catalog(),
        source: "offline_fallback".to_owned(),
    }
}

/// Checks that a URL is a clean `https://` address with no control or shell metacharacters.
#[must_use]
pub fn is_clean_https_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    let Some(rest) = trimmed.strip_prefix("https://") else {
        return false;
    };
    if rest.is_empty()
        || rest.starts_with('/')
        || rest.chars().any(|c| {
            c.is_control()
                || c.is_whitespace()
                || matches!(c, '"' | '\'' | '&' | '|' | '<' | '>' | '^')
        })
    {
        return false;
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty() && !host.contains('@')
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedSemver<'a> {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Option<&'a str>,
}

fn parse_semver(raw: &str) -> Option<ParsedSemver<'_>> {
    let trimmed = raw.trim();
    let stripped = trimmed.strip_prefix('v').unwrap_or(trimmed);
    let no_build = stripped.split('+').next()?;
    let (core, pre) = match no_build.split_once('-') {
        Some((c, p)) => {
            if p.is_empty() {
                return None;
            }
            (c, Some(p))
        }
        None => (no_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(ParsedSemver {
        major,
        minor,
        patch,
        pre,
    })
}

fn compare_prerelease(a: &str, b: &str) -> Ordering {
    let mut a_parts = a.split('.');
    let mut b_parts = b.split('.');
    loop {
        match (a_parts.next(), b_parts.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ap), Some(bp)) => {
                let ord = match (ap.parse::<u64>(), bp.parse::<u64>()) {
                    (Ok(an), Ok(bn)) => an.cmp(&bn),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => ap.cmp(bp),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

/// Compares two semantic version strings (supporting optional leading `v` and pre-release tags).
#[must_use]
pub fn compare_semver(a: &str, b: &str) -> Option<Ordering> {
    let pa = parse_semver(a)?;
    let pb = parse_semver(b)?;
    let core_ord = (pa.major, pa.minor, pa.patch).cmp(&(pb.major, pb.minor, pb.patch));
    if core_ord != Ordering::Equal {
        return Some(core_ord);
    }
    let pre_ord = match (pa.pre, pb.pre) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(ap), Some(bp)) => compare_prerelease(ap, bp),
    };
    Some(pre_ord)
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Converts a UTC calendar date to days since 1970-01-01 (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(month);
    let d = i64::from(day);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Minimal `std`-only RFC 3339 parser returning Unix epoch seconds in UTC.
#[must_use]
pub fn parse_rfc3339_unix_secs(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.len() < 20 {
        return None;
    }
    let bytes = s.as_bytes();
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || (bytes[10] != b'T' && bytes[10] != b't' && bytes[10] != b' ')
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }
    let year = s.get(0..4)?.parse::<i64>().ok()?;
    let month = s.get(5..7)?.parse::<u32>().ok()?;
    let day = s.get(8..10)?.parse::<u32>().ok()?;
    let hour = s.get(11..13)?.parse::<u32>().ok()?;
    let min = s.get(14..16)?.parse::<u32>().ok()?;
    let sec = s.get(17..19)?.parse::<u32>().ok()?;

    if !(1..=12).contains(&month) {
        return None;
    }
    let max_day = days_in_month(year, month);
    if day < 1 || day > max_day || hour > 23 || min > 59 || sec > 60 {
        return None;
    }

    let mut rest = s.get(19..)?;
    if let Some(after_dot) = rest.strip_prefix('.') {
        let frac_end = after_dot
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(after_dot.len());
        if frac_end == 0 {
            return None;
        }
        rest = after_dot.get(frac_end..)?;
    }

    let offset_secs: i64 = if rest == "Z" || rest == "z" {
        0
    } else if rest.len() == 6 && rest.as_bytes()[3] == b':' {
        let sign = match rest.as_bytes()[0] {
            b'+' => 1_i64,
            b'-' => -1_i64,
            _ => return None,
        };
        let off_h = rest.get(1..3)?.parse::<i64>().ok()?;
        let off_m = rest.get(4..6)?.parse::<i64>().ok()?;
        if off_h > 23 || off_m > 59 {
            return None;
        }
        sign * (off_h * 3600 + off_m * 60)
    } else {
        return None;
    };

    let days = days_from_civil(year, month, day);
    let secs = days * 86_400 + i64::from(hour) * 3600 + i64::from(min) * 60 + i64::from(sec);
    Some(secs - offset_secs)
}

#[must_use]
pub fn current_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn sanitize_release_info(info: &mut ReleaseInfo, fallback_url: &str) {
    info.version = info.version.trim().to_owned();
    info.tag = info.tag.trim().to_owned();
    if !is_clean_https_url(&info.release_url) {
        info.release_url = fallback_url.to_owned();
    } else {
        info.release_url = info.release_url.trim().to_owned();
    }
    if let Some(notes) = info.notes.take() {
        let trimmed = notes.trim();
        if !trimmed.is_empty() {
            info.notes = Some(trimmed.to_owned());
        }
    }
}

fn normalize_banner_severity(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "success" => "success".to_owned(),
        "warning" | "warn" => "warning".to_owned(),
        _ => "info".to_owned(),
    }
}

/// Validates URLs, allowlists plugin hosts, gates banners by version and expiration, and applies caps.
#[must_use]
pub fn validate_and_filter_catalog(
    mut catalog: RemoteCatalog,
    current_version: &str,
    now_unix_secs: i64,
) -> RemoteCatalog {
    sanitize_release_info(&mut catalog.latest.core, DEFAULT_CORE_RELEASES_URL);
    sanitize_release_info(&mut catalog.latest.launcher, DEFAULT_LAUNCHER_RELEASES_URL);
    sanitize_release_info(
        &mut catalog.latest.layerbench,
        DEFAULT_LAYERBENCH_RELEASES_URL,
    );

    let mut filtered_banners = Vec::new();
    for mut banner in catalog.banners {
        if !banner.enabled {
            continue;
        }
        let id = banner.id.trim().to_owned();
        let title = banner.title.trim().to_owned();
        let message = banner.message.trim().to_owned();
        if id.is_empty() || title.is_empty() {
            continue;
        }

        if let Some(ref min_v) = banner.min_launcher_version {
            let trimmed = min_v.trim();
            if !trimmed.is_empty() {
                match compare_semver(current_version, trimmed) {
                    Some(Ordering::Less) | None => continue,
                    Some(Ordering::Equal | Ordering::Greater) => {}
                }
            }
        }

        if let Some(ref max_v) = banner.max_launcher_version {
            let trimmed = max_v.trim();
            if !trimmed.is_empty() {
                match compare_semver(current_version, trimmed) {
                    Some(Ordering::Greater) | None => continue,
                    Some(Ordering::Less | Ordering::Equal) => {}
                }
            }
        }

        if let Some(ref expires) = banner.expires_at {
            let trimmed = expires.trim();
            if !trimmed.is_empty() {
                let Some(expiry_epoch) = parse_rfc3339_unix_secs(trimmed) else {
                    continue;
                };
                if expiry_epoch <= now_unix_secs {
                    continue;
                }
            }
        }

        let clean_cta_url = banner
            .cta_url
            .take()
            .map(|u| u.trim().to_owned())
            .filter(|u| is_clean_https_url(u));
        let clean_cta_label = if clean_cta_url.is_some() {
            banner
                .cta_label
                .take()
                .map(|l| l.trim().to_owned())
                .filter(|l| !l.is_empty())
        } else {
            None
        };

        banner.id = id;
        banner.severity = normalize_banner_severity(&banner.severity);
        banner.title = title;
        banner.message = message;
        banner.cta_url = if clean_cta_label.is_some() {
            clean_cta_url
        } else {
            None
        };
        banner.cta_label = clean_cta_label;

        filtered_banners.push(banner);
        if filtered_banners.len() >= MAX_VISIBLE_BANNERS {
            break;
        }
    }
    catalog.banners = filtered_banners;

    let mut filtered_plugins = Vec::new();
    for mut plugin in catalog.official_plugins {
        if plugins::validate_plugin_repo_url(&plugin.repo_url).is_err() {
            continue;
        }
        plugin.repo_url = plugin.repo_url.trim().to_owned();
        plugin.status = plugin.status.trim().to_ascii_lowercase();
        if plugin.status != "available" {
            plugin.status = "coming_soon".to_owned();
        }

        plugin.download_url = plugin
            .download_url
            .take()
            .map(|u| u.trim().to_owned())
            .filter(|u| is_clean_https_url(u));

        if let Some(hex) = plugin.sha256.take() {
            let trimmed = hex.trim();
            if trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
                plugin.sha256 = Some(trimmed.to_ascii_lowercase());
            }
        }

        if plugin.status == "available" && plugin.download_url.is_none() {
            plugin.status = "coming_soon".to_owned();
        }
        plugin.published = plugin.status == "available";

        filtered_plugins.push(plugin);
        if filtered_plugins.len() >= MAX_OFFICIAL_PLUGINS {
            break;
        }
    }
    catalog.official_plugins = filtered_plugins;

    catalog
}

/// Parses raw `catalog.json` text and validates/filters it for the given launcher version and time.
pub fn parse_and_filter_catalog(
    raw_json: &str,
    current_version: &str,
    now_unix_secs: i64,
) -> Result<RemoteCatalog, String> {
    let mut parsed: RemoteCatalog =
        serde_json::from_str(raw_json).map_err(|e| format!("invalid catalog json: {e}"))?;
    if parsed.schema_version != CATALOG_SCHEMA_VERSION {
        return Err(format!(
            "unsupported catalog schema_version {}",
            parsed.schema_version
        ));
    }
    parsed.source = "live".to_owned();
    Ok(validate_and_filter_catalog(
        parsed,
        current_version,
        now_unix_secs,
    ))
}

/// Performs a read-only GET for the remote catalog and returns a detailed error on failure.
pub fn fetch_catalog_checked(url: &str) -> Result<RemoteCatalog, String> {
    if !is_clean_https_url(url) {
        return Err("catalog URL must be a clean https:// address".to_owned());
    }
    let agent = crate::http::build_agent(FETCH_TIMEOUT_SECS)?;
    let resp = agent
        .get(url)
        .call()
        .map_err(|e| format!("catalog request failed: {e}"))?;
    if resp.status() != 200 {
        return Err(format!("catalog HTTP status {}", resp.status()));
    }

    let mut raw = String::new();
    let mut reader = resp.into_reader().take(MAX_CATALOG_BYTES + 1);
    reader
        .read_to_string(&mut raw)
        .map_err(|e| format!("catalog read failed: {e}"))?;
    if raw.len() as u64 > MAX_CATALOG_BYTES {
        return Err("catalog response exceeded maximum size".to_owned());
    }

    parse_and_filter_catalog(&raw, CURRENT_LAUNCHER_VERSION, current_unix_secs())
}

/// Performs a read-only GET for the remote catalog with a 5-second timeout and zero telemetry.
/// Returns `default_offline_catalog()` on any network, HTTP, size, or parse error.
#[must_use]
pub fn fetch_catalog() -> RemoteCatalog {
    fetch_catalog_from_url(DEFAULT_CATALOG_URL)
}

#[must_use]
pub fn fetch_catalog_from_url(url: &str) -> RemoteCatalog {
    match fetch_catalog_checked(url) {
        Ok(cat) => cat,
        Err(err) => {
            eprintln!("[catalog] falling back to offline catalog: {err}");
            default_offline_catalog()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_CATALOG_JSON: &str = r#"{
      "schema_version": 1,
      "updated_at": "2026-12-18T21:00:00Z",
      "latest": {
        "core": {
          "version": "Build 2",
          "tag": "build-2",
          "release_url": "https://github.com/Androtim/AnotherLayer/releases/tag/build-2",
          "notes": "Public Alpha Build 2 with LayerBench v0.4.1 support."
        },
        "launcher": {
          "version": "0.1.1-alpha.1",
          "tag": "v0.1.1-alpha.1",
          "release_url": "https://github.com/Androtim/AnotherLayer-Launcher/releases",
          "notes": "Adds live remote banners and plugin catalog sync."
        },
        "layerbench": {
          "version": "0.4.1",
          "tag": "v0.4.1",
          "release_url": "https://github.com/Androtim/LayerBench/releases/tag/v0.4.1"
        }
      },
      "banners": [
        {
          "id": "alpha-welcome-2026-12",
          "enabled": true,
          "severity": "info",
          "title": "Public Alpha Testing Open",
          "message": "14 GPUs across NVIDIA, AMD, and Intel Arc are now verified.",
          "cta_label": "Hardware Testing Guide",
          "cta_url": "https://github.com/Androtim/AnotherLayer/blob/main/docs/HARDWARE_TESTING.md",
          "dismissible": true,
          "min_launcher_version": null,
          "max_launcher_version": null,
          "expires_at": null
        }
      ],
      "official_plugins": [
        {
          "id": "anotherlayer-overlay",
          "name": "In-App Overlay",
          "description": "Adjust basic display settings while an app is running.",
          "capability": "Overlay",
          "status": "coming_soon",
          "version": null,
          "repo_url": "https://github.com/Androtim/AnotherLayer-Plugin-Overlay",
          "download_url": null,
          "sha256": null
        }
      ]
    }"#;

    #[test]
    fn parses_full_catalog_schema() {
        let now = parse_rfc3339_unix_secs("2026-12-18T22:00:00Z").unwrap();
        let cat = parse_and_filter_catalog(SAMPLE_CATALOG_JSON, "0.1.1", now).expect("parses");
        assert_eq!(cat.schema_version, 1);
        assert_eq!(cat.source, "live");
        assert_eq!(cat.latest.core.tag, "build-2");
        assert_eq!(cat.latest.launcher.version, "0.1.1-alpha.1");
        assert_eq!(cat.latest.layerbench.version, "0.4.1");
        assert_eq!(cat.banners.len(), 1);
        assert_eq!(cat.banners[0].id, "alpha-welcome-2026-12");
        assert_eq!(cat.banners[0].severity, "info");
        assert_eq!(cat.official_plugins.len(), 1);
        assert_eq!(cat.official_plugins[0].status, "coming_soon");
        assert!(!cat.official_plugins[0].published);
    }

    #[test]
    fn filters_banners_by_enabled_expiry_and_version_range() {
        let raw = r#"{
          "schema_version": 1,
          "updated_at": "2026-12-18T21:00:00Z",
          "latest": {
            "core": { "version": "Build 2", "tag": "build-2", "release_url": "https://github.com/Androtim/AnotherLayer/releases" },
            "launcher": { "version": "0.1.1", "tag": "v0.1.1", "release_url": "https://github.com/Androtim/AnotherLayer-Launcher/releases" },
            "layerbench": { "version": "0.4.1", "tag": "v0.4.1", "release_url": "https://github.com/Androtim/LayerBench/releases" }
          },
          "banners": [
            { "id": "disabled", "enabled": false, "severity": "info", "title": "Off", "message": "Skip" },
            { "id": "expired", "enabled": true, "severity": "warning", "title": "Old", "message": "Skip", "expires_at": "2026-12-18T20:00:00Z" },
            { "id": "future", "enabled": true, "severity": "success", "title": "Live", "message": "Keep", "expires_at": "2026-12-20T00:00:00Z" },
            { "id": "too-new", "enabled": true, "severity": "info", "title": "Need 0.2", "message": "Skip", "min_launcher_version": "0.2.0" },
            { "id": "too-old", "enabled": true, "severity": "info", "title": "Only 0.1.0", "message": "Skip", "max_launcher_version": "0.1.0" },
            { "id": "exact-range", "enabled": true, "severity": "info", "title": "Match", "message": "Keep", "min_launcher_version": "0.1.1-alpha.1", "max_launcher_version": "0.1.2" },
            { "id": "extra-1", "enabled": true, "severity": "info", "title": "Third", "message": "Keep" },
            { "id": "extra-2", "enabled": true, "severity": "info", "title": "Fourth", "message": "Capped" }
          ],
          "official_plugins": []
        }"#;

        let now = parse_rfc3339_unix_secs("2026-12-18T22:00:00Z").unwrap();
        let cat = parse_and_filter_catalog(raw, "0.1.1", now).expect("parses");
        let ids: Vec<&str> = cat.banners.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, vec!["future", "exact-range", "extra-1"]);
        assert_eq!(cat.banners[0].severity, "success");
    }

    #[test]
    fn rejects_non_https_urls_and_untrusted_plugin_hosts() {
        let raw = r#"{
          "schema_version": 1,
          "updated_at": "2026-12-18T21:00:00Z",
          "latest": {
            "core": { "version": "Build 2", "tag": "build-2", "release_url": "http://insecure.example.com/core" },
            "launcher": { "version": "0.1.1", "tag": "v0.1.1", "release_url": "javascript:alert(1)" },
            "layerbench": { "version": "0.4.1", "tag": "v0.4.1", "release_url": "https://github.com/Androtim/LayerBench/releases/tag/v0.4.1" }
          },
          "banners": [
            {
              "id": "bad-cta",
              "enabled": true,
              "severity": "warning",
              "title": "Heads up",
              "message": "CTA should be dropped safely.",
              "cta_label": "Bad Link",
              "cta_url": "http://evil.example.com/drop"
            }
          ],
          "official_plugins": [
            {
              "id": "bad-host",
              "name": "Untrusted",
              "description": "Should be filtered out.",
              "capability": "Overlay",
              "status": "available",
              "repo_url": "https://evil.example.com/user/plugin",
              "download_url": "https://evil.example.com/plugin.zip"
            },
            {
              "id": "bad-download",
              "name": "Bad Download",
              "description": "Downgrades cleanly to coming_soon.",
              "capability": "Telemetry",
              "status": "available",
              "repo_url": "https://github.com/Androtim/AnotherLayer-Plugin-Telemetry",
              "download_url": "http://github.com/insecure.zip"
            },
            {
              "id": "good-codeberg",
              "name": "Good Plugin",
              "description": "Allowed host.",
              "capability": "Input",
              "status": "available",
              "repo_url": "https://codeberg.org/Androtim/input-plugin",
              "download_url": "https://codeberg.org/Androtim/input-plugin/releases/download/v0.1.0/plugin.zip",
              "sha256": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
            }
          ]
        }"#;

        let now = parse_rfc3339_unix_secs("2026-12-18T22:00:00Z").unwrap();
        let cat = parse_and_filter_catalog(raw, "0.1.1", now).expect("parses");

        assert_eq!(cat.latest.core.release_url, DEFAULT_CORE_RELEASES_URL);
        assert_eq!(
            cat.latest.launcher.release_url,
            DEFAULT_LAUNCHER_RELEASES_URL
        );
        assert!(cat.banners[0].cta_url.is_none());
        assert!(cat.banners[0].cta_label.is_none());

        assert_eq!(cat.official_plugins.len(), 2);
        assert_eq!(cat.official_plugins[0].id, "bad-download");
        assert_eq!(cat.official_plugins[0].status, "coming_soon");
        assert!(!cat.official_plugins[0].published);

        assert_eq!(cat.official_plugins[1].id, "good-codeberg");
        assert_eq!(cat.official_plugins[1].status, "available");
        assert!(cat.official_plugins[1].published);
        assert_eq!(
            cat.official_plugins[1].sha256.as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
    }

    #[test]
    fn offline_fallback_is_sane() {
        let fallback = default_offline_catalog();
        assert_eq!(fallback.schema_version, 1);
        assert_eq!(fallback.source, "offline_fallback");
        assert!(fallback.banners.is_empty());
        assert!(!fallback.official_plugins.is_empty());
        assert_eq!(fallback.latest.launcher.version, CURRENT_LAUNCHER_VERSION);
        assert!(is_clean_https_url(&fallback.latest.core.release_url));
        assert!(is_clean_https_url(&fallback.latest.launcher.release_url));
        assert!(is_clean_https_url(&fallback.latest.layerbench.release_url));
    }

    #[test]
    fn semver_and_rfc3339_edge_cases() {
        assert_eq!(
            compare_semver("0.1.1", "0.1.1-alpha.1"),
            Some(Ordering::Greater)
        );
        assert_eq!(
            compare_semver("v0.1.1-alpha.2", "0.1.1-alpha.10"),
            Some(Ordering::Less)
        );
        assert_eq!(compare_semver("0.1.1", "v0.1.1"), Some(Ordering::Equal));
        assert_eq!(compare_semver("0.1.1", "0.2.0"), Some(Ordering::Less));
        assert!(compare_semver("invalid", "0.1.1").is_none());

        let z = parse_rfc3339_unix_secs("2026-12-18T22:00:00Z").unwrap();
        let off = parse_rfc3339_unix_secs("2026-12-18T23:00:00.500+01:00").unwrap();
        assert_eq!(z, off);
        assert!(parse_rfc3339_unix_secs("2026-02-29T00:00:00Z").is_none());
    }

    #[test]
    fn live_remote_catalog_fetches_banners() {
        let cat = fetch_catalog_checked(DEFAULT_CATALOG_URL)
            .expect("live catalog fetch must succeed with TLS configured");
        assert_eq!(cat.source, "live");
        assert!(!cat.banners.is_empty(), "expected at least one live banner");
        assert!(cat.banners.iter().any(|b| b.enabled));
    }
}
