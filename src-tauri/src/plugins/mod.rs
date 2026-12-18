use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

pub const AL_PLUGIN_ABI_VERSION: u32 = 1;
pub const MAX_MANIFEST_BYTES: u64 = 128 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InstalledPlugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub capabilities: Vec<String>,
    pub sha256_verified: bool,
    pub enabled: bool,
    pub source: String,
    pub description: String,
}

fn default_plugin_status() -> String {
    "coming_soon".to_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OfficialPluginEntry {
    pub id: String,
    pub name: String,
    pub capability: String,
    pub description: String,
    #[serde(alias = "repo_url")]
    pub repo_url: String,
    #[serde(default)]
    pub published: bool,
    #[serde(default = "default_plugin_status")]
    pub status: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default, alias = "download_url")]
    pub download_url: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub abi_version: u32,
    pub entry_library: String,
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub description: Option<String>,
}

fn default_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RepoValidationResult {
    pub ok: bool,
    pub error: Option<String>,
    pub repo_label: Option<String>,
}

/// Official plugins developed separately from core; none are installed by default.
#[must_use]
pub fn official_catalog() -> Vec<OfficialPluginEntry> {
    vec![
        OfficialPluginEntry {
            id: "anotherlayer-overlay".to_owned(),
            name: "In-App Overlay".to_owned(),
            capability: "Overlay".to_owned(),
            description: "Adjust basic display settings while an app is running.".to_owned(),
            repo_url: "https://github.com/Androtim/AnotherLayer-Plugin-Overlay".to_owned(),
            published: false,
            status: "coming_soon".to_owned(),
            version: None,
            download_url: None,
            sha256: None,
        },
        OfficialPluginEntry {
            id: "anotherlayer-telemetry-hud".to_owned(),
            name: "Telemetry HUD".to_owned(),
            capability: "Telemetry".to_owned(),
            description: "Lightweight frame-time graph and memory readout.".to_owned(),
            repo_url: "https://github.com/Androtim/AnotherLayer-Plugin-Telemetry".to_owned(),
            published: false,
            status: "coming_soon".to_owned(),
            version: None,
            download_url: None,
            sha256: None,
        },
        OfficialPluginEntry {
            id: "anotherlayer-input-mapper".to_owned(),
            name: "Input Mapper".to_owned(),
            capability: "Input".to_owned(),
            description: "Custom controller profiles and dead-zone tuning.".to_owned(),
            repo_url: "https://github.com/Androtim/AnotherLayer-Plugin-Input".to_owned(),
            published: false,
            status: "coming_soon".to_owned(),
            version: None,
            download_url: None,
            sha256: None,
        },
        OfficialPluginEntry {
            id: "anotherlayer-upscaler-hook".to_owned(),
            name: "Upscaler Hook".to_owned(),
            capability: "Upscaler".to_owned(),
            description: "Connect optional open-source image scaling backends.".to_owned(),
            repo_url: "https://github.com/Androtim/AnotherLayer-Plugin-Upscaler".to_owned(),
            published: false,
            status: "coming_soon".to_owned(),
            version: None,
            download_url: None,
            sha256: None,
        },
    ]
}

/// Validates that a plugin repository URL uses `https://` on GitHub, GitLab, or Codeberg.
pub fn validate_plugin_repo_url(raw: &str) -> Result<(String, String), String> {
    let trimmed = raw.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .ok_or_else(|| "Could not find a valid plugin release".to_owned())?;

    if rest.contains('@')
        || rest.contains('?')
        || rest.contains('#')
        || rest.chars().any(char::is_whitespace)
    {
        return Err("Could not find a valid plugin release".to_owned());
    }

    let mut parts = rest.split('/');
    let host = parts.next().unwrap_or("");
    let owner = parts.next().unwrap_or("");
    let repo = parts.next().unwrap_or("");

    let allowed_host = matches!(host, "github.com" | "gitlab.com" | "codeberg.org");
    if !allowed_host || !is_clean_repo_segment(owner) || !is_clean_repo_segment(repo) {
        return Err("Could not find a valid plugin release".to_owned());
    }

    let clean_repo = repo.strip_suffix(".git").unwrap_or(repo);
    Ok((host.to_owned(), format!("{owner}/{clean_repo}")))
}

fn is_clean_repo_segment(seg: &str) -> bool {
    !seg.is_empty()
        && seg != "."
        && seg != ".."
        && seg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

pub fn validate_plugin_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.len() > 64 {
        return Err("plugin `id` must be 1..=64 bytes".to_owned());
    }
    if id == "." || id == ".." || id.contains("..") || id.contains(['/', '\\', ':']) {
        return Err(format!(
            "plugin `id` `{id}` contains disallowed path characters"
        ));
    }
    let ok = id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    if !ok || id.starts_with('.') {
        return Err(format!("plugin `id` `{id}` contains invalid characters"));
    }
    Ok(())
}

pub fn validate_entry_library(entry: &str) -> Result<(), String> {
    if entry.trim() != entry || entry.is_empty() {
        return Err("plugin `entry_library` must be a non-empty plain filename".to_owned());
    }
    if entry == "." || entry == ".." || entry.contains("..") || entry.contains(['/', '\\', ':']) {
        return Err(format!(
            "plugin `entry_library` `{entry}` must not contain path separators"
        ));
    }
    Ok(())
}

pub fn parse_and_validate_manifest(input: &str) -> Result<PluginManifest, String> {
    let mut manifest: PluginManifest =
        serde_json::from_str(input).map_err(|e| format!("invalid plugin.json: {e}"))?;

    validate_plugin_id(&manifest.id)?;
    if manifest.name.trim().is_empty() || manifest.name.chars().any(char::is_control) {
        return Err("plugin `name` must be non-empty clean text".to_owned());
    }
    if manifest.version.trim().is_empty() || manifest.version.chars().any(char::is_control) {
        return Err("plugin `version` must be non-empty clean text".to_owned());
    }
    if manifest.abi_version != AL_PLUGIN_ABI_VERSION {
        return Err(format!(
            "unsupported abi_version {} (expected {AL_PLUGIN_ABI_VERSION})",
            manifest.abi_version
        ));
    }
    validate_entry_library(&manifest.entry_library)?;

    let mut normalized_caps = Vec::with_capacity(manifest.capabilities.len());
    for cap in &manifest.capabilities {
        let label = match cap.trim().to_ascii_lowercase().as_str() {
            "upscaler" => "Upscaler",
            "overlay" => "Overlay",
            "input" => "Input",
            "telemetry" => "Telemetry",
            other => return Err(format!("unknown capability `{other}`")),
        };
        normalized_caps.push(label.to_owned());
    }
    manifest.capabilities = normalized_caps;

    if let Some(ref hex) = manifest.sha256 {
        if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("plugin `sha256` must be a 64-character hex string".to_owned());
        }
        manifest.sha256 = Some(hex.to_ascii_lowercase());
    }

    Ok(manifest)
}

#[must_use]
pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Ensures `candidate` is not a symlink and resolves strictly inside `root`.
pub fn ensure_contained_path(root: &Path, candidate: &Path) -> Result<PathBuf, String> {
    let canon_root = fs::canonicalize(root)
        .map_err(|e| format!("failed to resolve plugins root {}: {e}", root.display()))?;
    let meta = fs::symlink_metadata(candidate)
        .map_err(|e| format!("failed to inspect {}: {e}", candidate.display()))?;
    if meta.file_type().is_symlink() {
        return Err("symlinks are disallowed inside plugins/".to_owned());
    }
    let canon_cand = fs::canonicalize(candidate)
        .map_err(|e| format!("failed to resolve {}: {e}", candidate.display()))?;
    if !canon_cand.starts_with(&canon_root) {
        return Err("path escapes plugins/ directory".to_owned());
    }
    Ok(canon_cand)
}

pub fn list_installed_plugins(plugins_dir: &Path) -> Result<Vec<InstalledPlugin>, String> {
    if !plugins_dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let entries = fs::read_dir(plugins_dir)
        .map_err(|e| format!("failed reading {}: {e}", plugins_dir.display()))?;

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        if ensure_contained_path(plugins_dir, &path).is_err() {
            continue;
        }
        let manifest_path = path.join("plugin.json");
        let Ok(m_meta) = fs::symlink_metadata(&manifest_path) else {
            continue;
        };
        if m_meta.file_type().is_symlink() || !m_meta.is_file() || m_meta.len() > MAX_MANIFEST_BYTES
        {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(manifest) = parse_and_validate_manifest(&raw) else {
            continue;
        };
        let lib_path = path.join(&manifest.entry_library);
        let sha256_verified = match (&manifest.sha256, fs::read(&lib_path)) {
            (Some(expected), Ok(bytes)) => compute_sha256_hex(&bytes) == *expected,
            _ => false,
        };

        out.push(InstalledPlugin {
            id: manifest.id,
            name: manifest.name,
            version: manifest.version,
            capabilities: manifest.capabilities,
            sha256_verified,
            enabled: manifest.enabled,
            source: "local".to_owned(),
            description: manifest.description.unwrap_or_default(),
        });
    }

    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

pub fn set_plugin_enabled(plugins_dir: &Path, id: &str, enabled: bool) -> Result<(), String> {
    validate_plugin_id(id)?;
    let plugin_dir = plugins_dir.join(id);
    let contained = ensure_contained_path(plugins_dir, &plugin_dir)?;
    let manifest_path = contained.join("plugin.json");
    let raw = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("failed reading {}: {e}", manifest_path.display()))?;
    let mut manifest = parse_and_validate_manifest(&raw)?;
    manifest.enabled = enabled;
    let updated = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("failed serializing plugin.json: {e}"))?;
    fs::write(&manifest_path, updated)
        .map_err(|e| format!("failed writing {}: {e}", manifest_path.display()))
}

pub fn uninstall_plugins(plugins_dir: &Path, ids: &[String]) -> Result<(), String> {
    for id in ids {
        validate_plugin_id(id)?;
        let plugin_dir = plugins_dir.join(id);
        if plugin_dir.exists() {
            let contained = ensure_contained_path(plugins_dir, &plugin_dir)?;
            fs::remove_dir_all(&contained)
                .map_err(|e| format!("failed removing plugin `{id}`: {e}"))?;
        }
    }
    Ok(())
}

pub fn install_plugin_from_folder(
    plugins_dir: &Path,
    source_dir: &Path,
) -> Result<InstalledPlugin, String> {
    let manifest_path = source_dir.join("plugin.json");
    let meta = fs::symlink_metadata(&manifest_path)
        .map_err(|_| "selected folder does not contain plugin.json".to_owned())?;
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > MAX_MANIFEST_BYTES {
        return Err("plugin.json must be a regular file within size limits".to_owned());
    }
    let raw = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("failed reading plugin.json: {e}"))?;
    let manifest = parse_and_validate_manifest(&raw)?;

    let src_lib = source_dir.join(&manifest.entry_library);
    let lib_meta = fs::symlink_metadata(&src_lib)
        .map_err(|_| format!("entry_library `{}` not found", manifest.entry_library))?;
    if lib_meta.file_type().is_symlink() || !lib_meta.is_file() || lib_meta.len() == 0 {
        return Err("entry_library must be a non-empty regular file".to_owned());
    }

    let lib_bytes = fs::read(&src_lib).map_err(|e| format!("failed reading library: {e}"))?;
    let sha256_verified = if let Some(expected) = &manifest.sha256 {
        let actual = compute_sha256_hex(&lib_bytes);
        if &actual != expected {
            return Err("SHA-256 mismatch for entry_library".to_owned());
        }
        true
    } else {
        false
    };

    fs::create_dir_all(plugins_dir)
        .map_err(|e| format!("failed creating plugins directory: {e}"))?;
    let dest_dir = plugins_dir.join(&manifest.id);
    if dest_dir.exists() {
        fs::remove_dir_all(&dest_dir)
            .map_err(|e| format!("failed replacing existing plugin: {e}"))?;
    }
    fs::create_dir_all(&dest_dir).map_err(|e| format!("failed creating plugin directory: {e}"))?;
    fs::write(dest_dir.join("plugin.json"), &raw)
        .map_err(|e| format!("failed copying plugin.json: {e}"))?;
    fs::write(dest_dir.join(&manifest.entry_library), &lib_bytes)
        .map_err(|e| format!("failed copying entry_library: {e}"))?;

    Ok(InstalledPlugin {
        id: manifest.id,
        name: manifest.name,
        version: manifest.version,
        capabilities: manifest.capabilities,
        sha256_verified,
        enabled: manifest.enabled,
        source: "local".to_owned(),
        description: manifest.description.unwrap_or_default(),
    })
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
        let dir = std::env::temp_dir().join(format!("al_launcher_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn validates_allowed_git_hosts_only() {
        assert!(validate_plugin_repo_url("https://github.com/Androtim/al-overlay").is_ok());
        assert!(validate_plugin_repo_url("https://gitlab.com/user/plugin").is_ok());
        assert!(validate_plugin_repo_url("https://codeberg.org/user/plugin").is_ok());

        assert!(validate_plugin_repo_url("http://github.com/user/plugin").is_err());
        assert!(validate_plugin_repo_url("https://evil.example.com/user/plugin").is_err());
        assert!(validate_plugin_repo_url("file:///tmp/plugin").is_err());
    }

    #[test]
    fn validates_manifest_and_rejects_traversal() {
        let valid = r#"{
            "id": "demo-overlay",
            "name": "Demo Overlay",
            "version": "0.1.0",
            "abi_version": 1,
            "entry_library": "demo_overlay.dll",
            "capabilities": ["overlay"]
        }"#;
        let parsed = parse_and_validate_manifest(valid).expect("valid manifest");
        assert_eq!(parsed.capabilities, vec!["Overlay"]);

        let bad_abi = valid.replace("\"abi_version\": 1", "\"abi_version\": 2");
        assert!(parse_and_validate_manifest(&bad_abi).is_err());

        let bad_entry = valid.replace("demo_overlay.dll", "../evil.dll");
        assert!(parse_and_validate_manifest(&bad_entry).is_err());
    }

    #[test]
    fn installs_toggles_and_uninstalls_with_sha256() {
        let root = temp_dir("plugins_test");
        let src = root.join("src");
        let plugins_dir = root.join("plugins");
        fs::create_dir_all(&src).unwrap();

        let lib_bytes = b"dummy-plugin-binary";
        let sha = compute_sha256_hex(lib_bytes);
        let manifest = format!(
            r#"{{
                "id": "sample-hud",
                "name": "Sample HUD",
                "version": "0.1.0",
                "abi_version": 1,
                "entry_library": "sample_hud.dll",
                "capabilities": ["telemetry"],
                "sha256": "{sha}",
                "enabled": false
            }}"#
        );
        fs::write(src.join("plugin.json"), manifest).unwrap();
        fs::write(src.join("sample_hud.dll"), lib_bytes).unwrap();

        let installed = install_plugin_from_folder(&plugins_dir, &src).expect("installs cleanly");
        assert!(installed.sha256_verified);
        assert!(!installed.enabled);

        set_plugin_enabled(&plugins_dir, "sample-hud", true).expect("toggle on");
        let listed = list_installed_plugins(&plugins_dir).expect("lists");
        assert_eq!(listed.len(), 1);
        assert!(listed[0].enabled);

        uninstall_plugins(&plugins_dir, &["sample-hud".to_owned()]).expect("uninstalls");
        assert!(list_installed_plugins(&plugins_dir).unwrap().is_empty());

        let _ = fs::remove_dir_all(&root);
    }
}
