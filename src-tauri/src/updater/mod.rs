use serde::{Deserialize, Serialize};

pub const ANOTHERLAYER_RELEASES_URL: &str = "https://github.com/Androtim/AnotherLayer/releases";
pub const CURRENT_BUILD_TAG: &str = "build-2";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub up_to_date: bool,
    pub current_label: String,
    pub latest_label: String,
    pub release_url: String,
    pub note: String,
}

/// Evaluates a release tag against the current local build.
/// Updates never install silently; users review and download from GitHub Releases.
#[must_use]
pub fn evaluate_release_tag(current_tag: &str, latest_tag: &str) -> UpdateCheckResult {
    let clean_current = current_tag.trim();
    let clean_latest = latest_tag.trim();
    let up_to_date = clean_current.eq_ignore_ascii_case(clean_latest);
    if up_to_date {
        UpdateCheckResult {
            up_to_date: true,
            current_label: "Public Alpha · Build 2".to_owned(),
            latest_label: clean_latest.to_owned(),
            release_url: ANOTHERLAYER_RELEASES_URL.to_owned(),
            note: "You are on the latest verified build. Updates never install silently."
                .to_owned(),
        }
    } else {
        UpdateCheckResult {
            up_to_date: false,
            current_label: "Public Alpha · Build 2".to_owned(),
            latest_label: clean_latest.to_owned(),
            release_url: format!("{ANOTHERLAYER_RELEASES_URL}/tag/{clean_latest}"),
            note: "Review the release notes and SHA-256 checksums before downloading.".to_owned(),
        }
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
}
