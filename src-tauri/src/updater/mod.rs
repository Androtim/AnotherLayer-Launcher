use crate::catalog::{self, RemoteCatalog, CURRENT_LAUNCHER_VERSION};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

pub const ANOTHERLAYER_RELEASES_URL: &str = "https://github.com/Androtim/AnotherLayer/releases";
pub const LAUNCHER_RELEASES_URL: &str =
    "https://github.com/Androtim/AnotherLayer-Launcher/releases";
pub const CURRENT_BUILD_TAG: &str = "build-2";
pub const CURRENT_BUILD_LABEL: &str = "Public Alpha · Build 2";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub up_to_date: bool,
    pub current_label: String,
    pub latest_label: String,
    pub release_url: String,
    pub note: String,
    pub launcher_up_to_date: bool,
    pub launcher_current_version: String,
    pub launcher_latest_version: String,
    pub launcher_release_url: String,
    pub core_up_to_date: bool,
    pub core_current_label: String,
    pub core_latest_version: String,
    pub core_release_url: String,
    pub catalog_source: String,
}

fn parse_build_number(tag: &str) -> Option<u64> {
    let lower = tag.trim().to_ascii_lowercase();
    lower.strip_prefix("build-")?.parse::<u64>().ok()
}

fn is_core_up_to_date(current_tag: &str, latest_tag: &str) -> bool {
    let clean_current = current_tag.trim();
    let clean_latest = latest_tag.trim();
    if clean_current.eq_ignore_ascii_case(clean_latest) {
        return true;
    }
    match (
        parse_build_number(clean_current),
        parse_build_number(clean_latest),
    ) {
        (Some(cur), Some(lat)) => cur >= lat,
        _ => false,
    }
}

/// Evaluates a release tag against the current local build.
/// Updates never install silently; users review and download from GitHub Releases.
#[must_use]
pub fn evaluate_release_tag(current_tag: &str, latest_tag: &str) -> UpdateCheckResult {
    let clean_latest = latest_tag.trim();
    let core_up_to_date = is_core_up_to_date(current_tag, clean_latest);
    let release_url = if core_up_to_date {
        ANOTHERLAYER_RELEASES_URL.to_owned()
    } else {
        format!("{ANOTHERLAYER_RELEASES_URL}/tag/{clean_latest}")
    };
    let note = if core_up_to_date {
        "You are on the latest verified build. Updates never install silently.".to_owned()
    } else {
        "Review the release notes and SHA-256 checksums before downloading.".to_owned()
    };

    UpdateCheckResult {
        up_to_date: core_up_to_date,
        current_label: CURRENT_BUILD_LABEL.to_owned(),
        latest_label: clean_latest.to_owned(),
        release_url: release_url.clone(),
        note,
        launcher_up_to_date: true,
        launcher_current_version: CURRENT_LAUNCHER_VERSION.to_owned(),
        launcher_latest_version: CURRENT_LAUNCHER_VERSION.to_owned(),
        launcher_release_url: LAUNCHER_RELEASES_URL.to_owned(),
        core_up_to_date,
        core_current_label: CURRENT_BUILD_LABEL.to_owned(),
        core_latest_version: clean_latest.to_owned(),
        core_release_url: release_url,
        catalog_source: "offline_fallback".to_owned(),
    }
}

/// Evaluates both Launcher and AnotherLayer core versions against a live or fallback catalog.
#[must_use]
pub fn evaluate_catalog_updates(
    catalog: &RemoteCatalog,
    current_launcher_version: &str,
    current_core_tag: &str,
) -> UpdateCheckResult {
    let launcher_latest = catalog.latest.launcher.version.trim();
    let launcher_up_to_date =
        match catalog::compare_semver(current_launcher_version, launcher_latest) {
            Some(Ordering::Less) => false,
            Some(Ordering::Equal | Ordering::Greater) => true,
            None => current_launcher_version
                .trim()
                .eq_ignore_ascii_case(launcher_latest),
        };

    let core_latest_tag = catalog.latest.core.tag.trim();
    let core_latest_version = if catalog.latest.core.version.trim().is_empty() {
        core_latest_tag
    } else {
        catalog.latest.core.version.trim()
    };
    let core_up_to_date = is_core_up_to_date(current_core_tag, core_latest_tag);
    let up_to_date = launcher_up_to_date && core_up_to_date;

    let (latest_label, release_url, note) = if up_to_date {
        let note = if catalog.source == "live" {
            "Both Launcher and AnotherLayer core match the latest release. Updates never install silently."
        } else {
            "Offline cache active. Connect to the internet to check for newer releases."
        };
        (
            format!("v{current_launcher_version} / {core_latest_version}"),
            catalog.latest.core.release_url.clone(),
            note.to_owned(),
        )
    } else if !launcher_up_to_date && !core_up_to_date {
        (
            format!("Launcher v{launcher_latest} & {core_latest_version}"),
            catalog.latest.launcher.release_url.clone(),
            "New Launcher and AnotherLayer core releases are available. Review SHA-256 checksums before downloading.".to_owned(),
        )
    } else if !launcher_up_to_date {
        (
            format!("Launcher v{launcher_latest}"),
            catalog.latest.launcher.release_url.clone(),
            "A newer Launcher release is available on GitHub Releases. Updates never install silently.".to_owned(),
        )
    } else {
        (
            format!("AnotherLayer {core_latest_version}"),
            catalog.latest.core.release_url.clone(),
            "A newer AnotherLayer core build is available on GitHub Releases. Review SHA-256 checksums before downloading.".to_owned(),
        )
    };

    UpdateCheckResult {
        up_to_date,
        current_label: format!("Launcher v{current_launcher_version} · {CURRENT_BUILD_LABEL}"),
        latest_label,
        release_url,
        note,
        launcher_up_to_date,
        launcher_current_version: current_launcher_version.trim().to_owned(),
        launcher_latest_version: launcher_latest.to_owned(),
        launcher_release_url: catalog.latest.launcher.release_url.clone(),
        core_up_to_date,
        core_current_label: CURRENT_BUILD_LABEL.to_owned(),
        core_latest_version: core_latest_version.to_owned(),
        core_release_url: catalog.latest.core.release_url.clone(),
        catalog_source: catalog.source.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_build_tags() {
        let same = evaluate_release_tag("build-2", "build-2");
        assert!(same.up_to_date);

        let newer = evaluate_release_tag("build-2", "build-3");
        assert!(!newer.up_to_date);
        assert!(newer.release_url.ends_with("/tag/build-3"));
    }

    #[test]
    fn evaluates_catalog_updates_for_launcher_and_core() {
        let mut cat = catalog::default_offline_catalog();
        cat.source = "live".to_owned();
        cat.latest.launcher.version = "0.1.1-alpha.1".to_owned();
        cat.latest.core.tag = "build-2".to_owned();
        cat.latest.core.version = "Build 2".to_owned();

        let current = evaluate_catalog_updates(&cat, "0.1.1", "build-2");
        assert!(current.up_to_date);
        assert!(current.launcher_up_to_date);
        assert!(current.core_up_to_date);

        cat.latest.launcher.version = "0.1.2".to_owned();
        let launcher_new = evaluate_catalog_updates(&cat, "0.1.1", "build-2");
        assert!(!launcher_new.up_to_date);
        assert!(!launcher_new.launcher_up_to_date);
        assert!(launcher_new.core_up_to_date);

        cat.latest.core.tag = "build-3".to_owned();
        cat.latest.core.version = "Build 3".to_owned();
        let both_new = evaluate_catalog_updates(&cat, "0.1.1", "build-2");
        assert!(!both_new.up_to_date);
        assert!(!both_new.launcher_up_to_date);
        assert!(!both_new.core_up_to_date);
    }
}
