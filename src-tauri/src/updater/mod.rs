use crate::catalog::{self, ChannelAvailability, RemoteCatalog, CURRENT_LAUNCHER_VERSION};
use crate::profiles::ReleaseChannel;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

pub const ANOTHERLAYER_RELEASES_URL: &str = "https://github.com/Androtim/AnotherLayer/releases";
pub const LAUNCHER_RELEASES_URL: &str =
    "https://github.com/Androtim/AnotherLayer-Launcher/releases";
pub const LAYERBENCH_RELEASES_URL: &str = "https://github.com/Androtim/LayerBench/releases";
pub const CURRENT_BUILD_TAG: &str = "build-2";
pub const CURRENT_BUILD_LABEL: &str = "Public Alpha · Build 2";
pub const CURRENT_LAYERBENCH_TAG: &str = "v0.4.1";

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
    pub launcher_latest_tag: String,
    pub launcher_release_url: String,
    pub core_up_to_date: bool,
    pub core_current_label: String,
    pub core_latest_version: String,
    pub core_latest_tag: String,
    pub core_release_url: String,
    pub layerbench_up_to_date: bool,
    pub layerbench_current_tag: String,
    pub layerbench_latest_version: String,
    pub layerbench_latest_tag: String,
    pub layerbench_release_url: String,
    pub catalog_source: String,
    pub requested_channel: String,
    pub effective_channel: String,
    pub default_channel: String,
    pub channel_coming_soon: bool,
    pub channel_notice: Option<String>,
    pub channel_availability: ChannelAvailability,
}

fn parse_build_number(tag: &str) -> Option<u64> {
    let lower = tag.trim().to_ascii_lowercase();
    lower.strip_prefix("build-")?.parse::<u64>().ok()
}

fn channel_display_label(channel: &str) -> &'static str {
    match channel {
        "stable" => "Stable",
        "beta" => "Beta",
        _ => "Public Alpha",
    }
}

fn format_core_current_label(tag: &str) -> String {
    let clean = tag.trim();
    if let Some(num) = parse_build_number(clean) {
        format!("Build {num}")
    } else if clean.is_empty() {
        CURRENT_BUILD_LABEL.to_owned()
    } else {
        clean.to_owned()
    }
}

#[must_use]
pub fn is_core_up_to_date(current_tag: &str, latest_tag: &str) -> bool {
    let clean_current = current_tag.trim();
    let clean_latest = latest_tag.trim();
    if clean_latest.is_empty() {
        return true;
    }
    if clean_current.eq_ignore_ascii_case(clean_latest) {
        return true;
    }
    if let (Some(cur), Some(lat)) = (
        parse_build_number(clean_current),
        parse_build_number(clean_latest),
    ) {
        return cur >= lat;
    }
    if let Some(ord) = catalog::compare_semver(clean_current, clean_latest) {
        return matches!(ord, Ordering::Equal | Ordering::Greater);
    }
    false
}

#[must_use]
pub fn is_version_up_to_date(current: &str, latest: &str) -> bool {
    let clean_current = current.trim();
    let clean_latest = latest.trim();
    if clean_latest.is_empty() {
        return true;
    }
    match catalog::compare_semver(clean_current, clean_latest) {
        Some(Ordering::Less) => false,
        Some(Ordering::Equal | Ordering::Greater) => true,
        None => clean_current.eq_ignore_ascii_case(clean_latest),
    }
}

/// Evaluates a release tag against the current local build.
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
        "You are on the latest verified build. All updates are SHA-256 verified before running."
            .to_owned()
    } else {
        "A newer AnotherLayer Core build is available. All updates are SHA-256 verified before running."
            .to_owned()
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
        launcher_latest_tag: format!("v{CURRENT_LAUNCHER_VERSION}"),
        launcher_release_url: LAUNCHER_RELEASES_URL.to_owned(),
        core_up_to_date,
        core_current_label: CURRENT_BUILD_LABEL.to_owned(),
        core_latest_version: clean_latest.to_owned(),
        core_latest_tag: clean_latest.to_owned(),
        core_release_url: release_url,
        layerbench_up_to_date: true,
        layerbench_current_tag: CURRENT_LAYERBENCH_TAG.to_owned(),
        layerbench_latest_version: "0.4.1".to_owned(),
        layerbench_latest_tag: CURRENT_LAYERBENCH_TAG.to_owned(),
        layerbench_release_url: format!("{LAYERBENCH_RELEASES_URL}/tag/{CURRENT_LAYERBENCH_TAG}"),
        catalog_source: "offline_fallback".to_owned(),
        requested_channel: ReleaseChannel::Auto.as_str().to_owned(),
        effective_channel: "alpha".to_owned(),
        default_channel: "alpha".to_owned(),
        channel_coming_soon: false,
        channel_notice: None,
        channel_availability: ChannelAvailability {
            stable: false,
            beta: false,
            alpha: true,
        },
    }
}

/// Evaluates Launcher, AnotherLayer Core, and LayerBench updates for the requested channel.
#[must_use]
pub fn evaluate_catalog_updates_for_channel(
    catalog: &RemoteCatalog,
    requested_channel: ReleaseChannel,
    current_launcher_version: &str,
    current_core_tag: &str,
    current_layerbench_tag: &str,
) -> UpdateCheckResult {
    let resolved = catalog.resolve_channel(requested_channel);
    let effective_core_current_tag = if current_core_tag.trim().is_empty() {
        CURRENT_BUILD_TAG
    } else {
        current_core_tag.trim()
    };
    let effective_lb_current_tag = if current_layerbench_tag.trim().is_empty() {
        CURRENT_LAYERBENCH_TAG
    } else {
        current_layerbench_tag.trim()
    };

    let (launcher_latest_version, launcher_latest_tag, launcher_release_url, launcher_up_to_date) =
        match resolved.launcher {
            Some(ref info) => {
                let latest_v = info.version.trim();
                let latest_tag = if info.tag.trim().is_empty() {
                    format!("v{latest_v}")
                } else {
                    info.tag.trim().to_owned()
                };
                let up = is_version_up_to_date(current_launcher_version, latest_v);
                (
                    latest_v.to_owned(),
                    latest_tag,
                    info.release_url.clone(),
                    up,
                )
            }
            None => (
                current_launcher_version.trim().to_owned(),
                format!("v{}", current_launcher_version.trim()),
                LAUNCHER_RELEASES_URL.to_owned(),
                true,
            ),
        };

    let (core_latest_version, core_latest_tag, core_release_url, core_up_to_date) =
        match resolved.core {
            Some(ref info) => {
                let latest_tag = info.tag.trim();
                let latest_v = if info.version.trim().is_empty() {
                    latest_tag
                } else {
                    info.version.trim()
                };
                let up = is_core_up_to_date(effective_core_current_tag, latest_tag);
                (
                    latest_v.to_owned(),
                    latest_tag.to_owned(),
                    info.release_url.clone(),
                    up,
                )
            }
            None => (
                format_core_current_label(effective_core_current_tag),
                effective_core_current_tag.to_owned(),
                ANOTHERLAYER_RELEASES_URL.to_owned(),
                true,
            ),
        };

    let lb_latest_tag = resolved.layerbench.tag.trim();
    let lb_latest_version = if resolved.layerbench.version.trim().is_empty() {
        lb_latest_tag
    } else {
        resolved.layerbench.version.trim()
    };
    let layerbench_up_to_date = is_version_up_to_date(effective_lb_current_tag, lb_latest_tag);

    let up_to_date = launcher_up_to_date && core_up_to_date && layerbench_up_to_date;
    let ch_label = channel_display_label(&resolved.effective_channel);
    let core_current_label = format!(
        "{ch_label} · {}",
        format_core_current_label(effective_core_current_tag)
    );

    let (latest_label, release_url, note) = if up_to_date {
        let note = if catalog.source == "live" {
            if let Some(ref notice) = resolved.notice {
                format!("{notice} Everything on the active channel is up to date.")
            } else {
                format!(
                    "Launcher, AnotherLayer Core, and LayerBench match the latest {ch_label} release. All updates are SHA-256 verified."
                )
            }
        } else {
            "Offline cache active. Connect to the internet to check for newer releases.".to_owned()
        };
        (
            format!("v{current_launcher_version} / {core_latest_version}"),
            core_release_url.clone(),
            note,
        )
    } else {
        let mut parts = Vec::new();
        if !launcher_up_to_date {
            parts.push(format!("Launcher v{launcher_latest_version}"));
        }
        if !core_up_to_date {
            parts.push(format!("Core {core_latest_version}"));
        }
        if !layerbench_up_to_date {
            parts.push(format!("LayerBench v{lb_latest_version}"));
        }
        let primary_url = if !launcher_up_to_date {
            launcher_release_url.clone()
        } else if !core_up_to_date {
            core_release_url.clone()
        } else {
            resolved.layerbench.release_url.clone()
        };
        let note = if let Some(ref notice) = resolved.notice {
            format!("{notice} Updates are SHA-256 verified before running.")
        } else {
            format!("New {ch_label} updates are available. All updates are SHA-256 verified before running.")
        };
        (parts.join(" & "), primary_url, note)
    };

    UpdateCheckResult {
        up_to_date,
        current_label: format!("Launcher v{current_launcher_version} · {core_current_label}"),
        latest_label,
        release_url,
        note,
        launcher_up_to_date,
        launcher_current_version: current_launcher_version.trim().to_owned(),
        launcher_latest_version,
        launcher_latest_tag,
        launcher_release_url,
        core_up_to_date,
        core_current_label,
        core_latest_version,
        core_latest_tag,
        core_release_url,
        layerbench_up_to_date,
        layerbench_current_tag: effective_lb_current_tag.to_owned(),
        layerbench_latest_version: lb_latest_version.to_owned(),
        layerbench_latest_tag: lb_latest_tag.to_owned(),
        layerbench_release_url: resolved.layerbench.release_url,
        catalog_source: catalog.source.clone(),
        requested_channel: requested_channel.as_str().to_owned(),
        effective_channel: resolved.effective_channel,
        default_channel: resolved.default_channel,
        channel_coming_soon: resolved.coming_soon,
        channel_notice: resolved.notice,
        channel_availability: resolved.availability,
    }
}

/// Evaluates both Launcher and AnotherLayer core versions against a live or fallback catalog.
#[must_use]
pub fn evaluate_catalog_updates(
    catalog: &RemoteCatalog,
    current_launcher_version: &str,
    current_core_tag: &str,
) -> UpdateCheckResult {
    evaluate_catalog_updates_for_channel(
        catalog,
        ReleaseChannel::Auto,
        current_launcher_version,
        current_core_tag,
        CURRENT_LAYERBENCH_TAG,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{CatalogChannels, ChannelReleases, ReleaseInfo};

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
        assert!(current.layerbench_up_to_date);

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

    #[test]
    fn stable_channel_never_offers_alpha_and_coming_soon_reports_alpha() {
        let mut cat = catalog::default_offline_catalog();
        cat.source = "live".to_owned();
        cat.latest.launcher.version = "0.9.0-alpha.1".to_owned();
        cat.latest.launcher.tag = "v0.9.0-alpha.1".to_owned();
        cat.latest.core.version = "Build 9".to_owned();
        cat.latest.core.tag = "build-9".to_owned();

        // Stable is None -> coming soon, explains alpha active.
        let coming = evaluate_catalog_updates_for_channel(
            &cat,
            ReleaseChannel::Stable,
            "0.1.5",
            "build-2",
            "v0.4.1",
        );
        assert!(coming.channel_coming_soon);
        assert_eq!(coming.effective_channel, "alpha");
        assert!(!coming.launcher_up_to_date);

        // Now publish Stable with only core v1.0.0 and NO launcher release.
        cat.channels = Some(CatalogChannels {
            stable: Some(ChannelReleases {
                core: Some(ReleaseInfo {
                    version: "1.0.0".to_owned(),
                    tag: "v1.0.0".to_owned(),
                    release_url: "https://github.com/Androtim/AnotherLayer/releases/tag/v1.0.0"
                        .to_owned(),
                    notes: None,
                    assets: None,
                }),
                launcher: None,
                layerbench: None,
            }),
            beta: None,
            alpha: None,
        });
        let stable = evaluate_catalog_updates_for_channel(
            &cat,
            ReleaseChannel::Stable,
            "0.1.5",
            "build-2",
            "v0.4.1",
        );
        assert!(!stable.channel_coming_soon);
        assert_eq!(stable.effective_channel, "stable");
        assert!(!stable.core_up_to_date);
        assert_eq!(stable.core_latest_tag, "v1.0.0");
        assert!(
            stable.launcher_up_to_date,
            "Stable must never offer alpha launcher when stable launcher is absent"
        );
    }

    #[test]
    fn detects_layerbench_update_separately() {
        let mut cat = catalog::default_offline_catalog();
        cat.source = "live".to_owned();
        cat.latest.launcher.version = CURRENT_LAUNCHER_VERSION.to_owned();
        cat.latest.core.tag = "build-2".to_owned();
        cat.latest.core.version = "Build 2".to_owned();
        cat.latest.layerbench.tag = "v0.4.2".to_owned();
        cat.latest.layerbench.version = "0.4.2".to_owned();

        let res = evaluate_catalog_updates_for_channel(
            &cat,
            ReleaseChannel::Auto,
            CURRENT_LAUNCHER_VERSION,
            "build-2",
            "v0.4.1",
        );
        assert!(!res.up_to_date);
        assert!(res.launcher_up_to_date);
        assert!(res.core_up_to_date);
        assert!(!res.layerbench_up_to_date);
        assert_eq!(res.layerbench_latest_tag, "v0.4.2");
    }
}
