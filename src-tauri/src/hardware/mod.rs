use crate::installer;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HardwareStatus {
    pub gpu_name: String,
    pub vram_gb_label: String,
    pub vendor: String,
    pub vulkan_version: String,
    pub vulkan_ok: bool,
    pub driver_warning: bool,
    pub driver_url: String,
    pub driver_link_label: String,
    pub al_run_available: bool,
    #[serde(default)]
    pub al_run_path: Option<String>,
    pub layer_bench_found: bool,
    pub layer_bench_path: Option<String>,
    #[serde(default)]
    pub probe_complete: bool,
}

/// Maps a GPU vendor ID or adapter name to its official vendor driver download page.
#[must_use]
pub fn official_driver_url(vendor_hint: &str) -> (&'static str, &'static str, &'static str) {
    let lower = vendor_hint.trim().to_ascii_lowercase();
    if lower.contains("0x8086") || lower.contains("intel") {
        (
            "Intel",
            "https://www.intel.com/content/www/us/en/download-center/home.html",
            "Official Intel driver page",
        )
    } else if lower.contains("0x1002") || lower.contains("amd") || lower.contains("radeon") {
        (
            "AMD",
            "https://www.amd.com/en/support/download/drivers.html",
            "Official AMD driver page",
        )
    } else if lower.contains("0x10de") || lower.contains("nvidia") || lower.contains("geforce") {
        (
            "NVIDIA",
            "https://www.nvidia.com/en-us/drivers/",
            "Official NVIDIA driver page",
        )
    } else {
        (
            "Unknown",
            "https://docs.mesa3d.org/drivers.html",
            "Official driver guide",
        )
    }
}

/// Returns `true` when the Vulkan API version string is 1.4 or newer.
#[must_use]
pub fn is_vulkan_14_or_newer(version: &str) -> bool {
    let mut parts = version.trim().split('.');
    let major: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    major > 1 || (major == 1 && minor >= 4)
}

/// Parses `al-run --compat-report` output (either raw JSON or wrapped between
/// `--- COMPAT REPORT JSON ---` and `--- END COMPAT REPORT JSON ---`).
pub fn parse_compat_report_output(
    raw: &str,
    al_run_available: bool,
    layer_bench_path: Option<String>,
) -> Result<HardwareStatus, String> {
    let json_slice = extract_compat_json_block(raw);
    let root: serde_json::Value =
        serde_json::from_str(json_slice).map_err(|e| format!("invalid compat JSON: {e}"))?;

    let vk = root
        .get("vulkan")
        .ok_or_else(|| "compat JSON missing `vulkan` section".to_owned())?;

    let available = vk
        .get("available")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !available {
        return Ok(HardwareStatus {
            gpu_name: "Vulkan adapter unavailable".to_owned(),
            vram_gb_label: "0 GB".to_owned(),
            vendor: "Unknown".to_owned(),
            vulkan_version: "Unavailable".to_owned(),
            vulkan_ok: false,
            driver_warning: true,
            driver_url: "https://docs.mesa3d.org/drivers.html".to_owned(),
            driver_link_label: "Official driver guide".to_owned(),
            al_run_available,
            al_run_path: None,
            layer_bench_found: layer_bench_path.is_some(),
            layer_bench_path,
            probe_complete: true,
        });
    }

    let gpu_name = vk
        .get("device_name")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown GPU")
        .to_owned();
    let vendor_id = vk.get("vendor_id").and_then(|v| v.as_str()).unwrap_or("");
    let vulkan_version = vk
        .get("api_version")
        .and_then(|v| v.as_str())
        .unwrap_or("0.0.0")
        .to_owned();

    let vram_mib = vk
        .get("vram_budget_mib")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let vram_gb_label = if vram_mib > 0.0 {
        format!("{} GB", (vram_mib / 1024.0).round() as u64)
    } else {
        "Unknown VRAM".to_owned()
    };

    let vendor_hint = if vendor_id.is_empty() {
        gpu_name.as_str()
    } else {
        vendor_id
    };
    let (vendor, driver_url, driver_link_label) = official_driver_url(vendor_hint);
    let vulkan_ok = is_vulkan_14_or_newer(&vulkan_version);

    Ok(HardwareStatus {
        gpu_name,
        vram_gb_label,
        vendor: vendor.to_owned(),
        vulkan_version,
        vulkan_ok,
        driver_warning: !vulkan_ok,
        driver_url: driver_url.to_owned(),
        driver_link_label: driver_link_label.to_owned(),
        al_run_available,
        al_run_path: None,
        layer_bench_found: layer_bench_path.is_some(),
        layer_bench_path,
        probe_complete: true,
    })
}

fn extract_compat_json_block(raw: &str) -> &str {
    const START: &str = "--- COMPAT REPORT JSON ---";
    const END: &str = "--- END COMPAT REPORT JSON ---";
    if let Some(s_idx) = raw.find(START) {
        let after = &raw[s_idx + START.len()..];
        if let Some(e_idx) = after.find(END) {
            return after[..e_idx].trim();
        }
        return after.trim();
    }
    raw.trim()
}

/// Locates `LayerBench.exe` / `LayerBench` next to the launcher or in common paths.
#[must_use]
pub fn discover_layerbench(custom_path: Option<&str>) -> Option<String> {
    if let Some(p) = custom_path {
        if !p.trim().is_empty() && Path::new(p).is_file() {
            return Some(p.to_owned());
        }
    }
    let candidates = [
        "LayerBench.exe",
        "./LayerBench.exe",
        "../LayerBench/LayerBench.exe",
        "LayerBench",
        "./LayerBench",
    ];
    for c in candidates {
        if Path::new(c).is_file() {
            return Some(c.to_owned());
        }
    }
    None
}

/// Probes hardware by invoking `al-run --compat-report --no-save` if available.
pub fn probe_hardware(al_run_path: &str, known_layerbench: Option<&str>) -> HardwareStatus {
    probe_hardware_with_bin_dir(al_run_path, known_layerbench, None)
}

/// Probes hardware using resolved tool locations across configured paths, the launcher `bin/` folder, and `PATH`.
pub fn probe_hardware_with_bin_dir(
    al_run_path: &str,
    known_layerbench: Option<&str>,
    bin_dir: Option<&Path>,
) -> HardwareStatus {
    let detected = bin_dir.map(|dir| installer::detect_tools(dir, al_run_path, known_layerbench));
    let resolved_al_run = detected
        .as_ref()
        .and_then(|d| d.al_run_path.clone())
        .or_else(|| {
            let trimmed = al_run_path.trim();
            if !trimmed.is_empty() && Path::new(trimmed).is_file() {
                Some(trimmed.to_owned())
            } else {
                installer::find_on_path(trimmed)
            }
        });
    let lb = detected
        .as_ref()
        .and_then(|d| d.layer_bench_path.clone())
        .or_else(|| discover_layerbench(known_layerbench));

    if let Some(ref bin_path) = resolved_al_run {
        let output = Command::new(bin_path)
            .args(["--compat-report", "--no-save"])
            .output();

        if let Ok(out) = output {
            if out.status.success() {
                let stdout = String::from_utf8_lossy(&out.stdout);
                if let Ok(mut parsed) = parse_compat_report_output(&stdout, true, lb.clone()) {
                    parsed.al_run_path = Some(bin_path.clone());
                    return parsed;
                }
            }
        }

        // `al-run` exists on disk, but the probe output could not be parsed or failed to exit 0.
        // Do not claim the user's GPU driver is outdated without a real Vulkan version check.
        return HardwareStatus {
            gpu_name: "Hardware check did not return Vulkan info".to_owned(),
            vram_gb_label: "".to_owned(),
            vendor: "Unknown".to_owned(),
            vulkan_version: "Not checked".to_owned(),
            vulkan_ok: false,
            driver_warning: false,
            driver_url: "https://github.com/Androtim/AnotherLayer/releases".to_owned(),
            driver_link_label: "AnotherLayer releases".to_owned(),
            al_run_available: true,
            al_run_path: Some(bin_path.clone()),
            layer_bench_found: lb.is_some(),
            layer_bench_path: lb,
            probe_complete: true,
        };
    }

    HardwareStatus {
        gpu_name: "AnotherLayer core (al-run) not installed yet".to_owned(),
        vram_gb_label: "".to_owned(),
        vendor: "Unknown".to_owned(),
        vulkan_version: "Not checked".to_owned(),
        vulkan_ok: false,
        driver_warning: false,
        driver_url: "https://github.com/Androtim/AnotherLayer/releases".to_owned(),
        driver_link_label: "Get AnotherLayer al-run".to_owned(),
        al_run_available: false,
        al_run_path: None,
        layer_bench_found: lb.is_some(),
        layer_bench_path: lb,
        probe_complete: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wrapped_compat_report_ready() {
        let sample = r#"
AnotherLayer Readiness Report
--- COMPAT REPORT JSON ---
{
  "schema_version": 1,
  "vulkan": {
    "available": true,
    "device_name": "Intel(R) Arc(TM) B580 Graphics",
    "vendor_id": "0x8086",
    "api_version": "1.4.364",
    "vram_budget_mib": 12288.0
  }
}
--- END COMPAT REPORT JSON ---
"#;
        let status = parse_compat_report_output(sample, true, Some("LayerBench.exe".into()))
            .expect("should parse wrapped JSON");
        assert_eq!(status.gpu_name, "Intel(R) Arc(TM) B580 Graphics");
        assert_eq!(status.vram_gb_label, "12 GB");
        assert_eq!(status.vendor, "Intel");
        assert_eq!(status.vulkan_version, "1.4.364");
        assert!(status.vulkan_ok);
        assert!(!status.driver_warning);
        assert!(status.layer_bench_found);
    }

    #[test]
    fn detects_outdated_vulkan_and_maps_vendors() {
        let sample = r#"{
  "vulkan": {
    "available": true,
    "device_name": "AMD Radeon RX 6700 XT",
    "vendor_id": "0x1002",
    "api_version": "1.3.275",
    "vram_budget_mib": 12288.0
  }
}"#;
        let status = parse_compat_report_output(sample, true, None).expect("should parse");
        assert!(!status.vulkan_ok);
        assert!(status.driver_warning);
        assert_eq!(status.vendor, "AMD");
        assert!(status.driver_url.contains("amd.com"));
        assert!(!status.layer_bench_found);

        let (nv_vendor, nv_url, _) = official_driver_url("0x10de");
        assert_eq!(nv_vendor, "NVIDIA");
        assert!(nv_url.contains("nvidia.com"));
    }

    #[test]
    fn missing_al_run_never_shows_driver_warning() {
        let status = probe_hardware("definitely-missing-al-run-binary-xyz", None);
        assert!(!status.al_run_available);
        assert!(!status.driver_warning);
        assert!(status.probe_complete);
        assert!(status.gpu_name.contains("not installed"));
    }
}
