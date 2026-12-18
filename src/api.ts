import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppProfile,
  HardwareStatus,
  InstalledPlugin,
  LauncherSettings,
  ReportEntry,
  TestKind,
  UpdateCheckResult,
} from "./types";

export const REPO_URLS = {
  anotherLayer: "https://github.com/Androtim/AnotherLayer",
  anotherLayerIssues: "https://github.com/Androtim/AnotherLayer/issues/new/choose",
  anotherLayerReleases: "https://github.com/Androtim/AnotherLayer/releases",
  layerBench: "https://github.com/Androtim/LayerBench",
  layerBenchReleases: "https://github.com/Androtim/LayerBench/releases",
  site: "https://anotherlayer.dev/",
  progress: "https://anotherlayer.dev/progress/",
  fluxer: "https://fluxer.gg/MMCYhEF7",
} as const;

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const DEMO_PLUGINS: InstalledPlugin[] = [
  {
    id: "window-layout",
    name: "Window Layout",
    version: "0.1.0",
    capabilities: ["Overlay"],
    sha256Verified: true,
    enabled: true,
    source: "local",
    description: "Remembers window bounds between test sessions.",
  },
  {
    id: "audio-monitor",
    name: "Audio Monitor",
    version: "0.1.0",
    capabilities: ["Telemetry"],
    sha256Verified: true,
    enabled: false,
    source: "local",
    description: "Logs WASAPI and PulseAudio device sample rate switches.",
  },
];

const DEMO_REPORTS: ReportEntry[] = [
  {
    fileName: "hardware-report.md",
    savedLabel: "Today, 14:24",
    sizeLabel: "8 KB",
    statusLabel: "Passed",
    summary: "hardware-report.md · Quick Check passed · Intel Arc B580 (12 GB) · 14:24",
    previewText:
      "# AnotherLayer Quick Check\nGPU: Intel Arc B580 (12 GB)\nVulkan: 1.4.364\nAudio: WASAPI 48000 Hz 2ch\nInput: Ready\nResult: Passed (300/300 frames)",
    isImage: false,
  },
  {
    fileName: "layerbench-report.json",
    savedLabel: "Today, 14:32",
    sizeLabel: "64 KB",
    statusLabel: "Passed",
    summary: "layerbench-report.json · All 102/102 checks passed · Intel Arc B580 (12 GB) · 14:32",
    previewText:
      '{\n  "layerbench": "0.4.1",\n  "passed": 102,\n  "total": 102,\n  "gpu": "Intel Arc B580 (12 GB)",\n  "vulkan": "1.4.364"\n}',
    isImage: false,
  },
  {
    fileName: "gpu-soak.json",
    savedLabel: "Today, 13:50",
    sizeLabel: "12 KB",
    statusLabel: "Passed",
    summary: "gpu-soak.json · Memory soak passed · Intel Arc B580 (12 GB) · 13:50",
    previewText:
      '{\n  "duration_minutes": 30,\n  "vram_drift_mib": 0.0,\n  "status": "passed"\n}',
    isImage: false,
  },
  {
    fileName: "layerbench_frame.png",
    savedLabel: "Today, 14:32",
    sizeLabel: "2.1 MB",
    statusLabel: "Saved",
    summary: "layerbench_frame.png · Benchmark capture · 14:32",
    previewText: "Captured frame from LayerBench v0.4.1 (saved in reports/layerbench_frame.png).",
    isImage: true,
  },
];

let demoTimer: number | undefined;
let demoReportsState = [...DEMO_REPORTS];
let demoPluginsState = DEMO_PLUGINS.map((p) => ({ ...p }));

export interface TestStreamHandlers {
  onProgress: (progress: number, total: number, logLine: string) => void;
  onFinished: (ok: boolean, summaryTitle: string, summaryDetail: string, reportFile: string | null) => void;
}

export const api = {
  async getHardwareStatus(): Promise<HardwareStatus> {
    if (isTauri()) {
      return invoke<HardwareStatus>("get_hardware_status");
    }
    const params = new URLSearchParams(window.location.search);
    const warn = params.get("hw") === "warn";
    const missingBench = params.get("missing_bench") === "1";
    return {
      gpuName: "Intel Arc B580",
      vramGbLabel: "12 GB",
      vendor: "Intel",
      vulkanVersion: warn ? "1.3.275" : "1.4.364",
      vulkanOk: !warn,
      driverWarning: warn,
      driverUrl: "https://www.intel.com/content/www/us/en/download-center/home.html",
      driverLinkLabel: "Official Intel driver page",
      alRunAvailable: true,
      layerBenchFound: !missingBench,
      layerBenchPath: missingBench ? null : "LayerBench.exe",
    };
  },

  async locateLayerBench(): Promise<string | null> {
    if (isTauri()) {
      return invoke<string | null>("locate_layerbench");
    }
    return "LayerBench.exe";
  },

  async startTest(kind: TestKind, handlers: TestStreamHandlers): Promise<UnlistenFn> {
    if (isTauri()) {
      const unlistenProg = await listen<{ progress: number; total: number; line: string }>(
        "test-progress",
        (event) => {
          handlers.onProgress(event.payload.progress, event.payload.total, event.payload.line);
        }
      );
      const unlistenDone = await listen<{
        ok: boolean;
        summaryTitle: string;
        summaryDetail: string;
        reportFile: string | null;
      }>("test-finished", (event) => {
        handlers.onFinished(
          event.payload.ok,
          event.payload.summaryTitle,
          event.payload.summaryDetail,
          event.payload.reportFile
        );
      });
      await invoke("start_test", { kind });
      return () => {
        unlistenProg();
        unlistenDone();
      };
    }

    window.clearInterval(demoTimer);
    let step = 0;
    const total = 102;
    const label =
      kind === "quick"
        ? "Quick Check"
        : kind === "benchmark"
          ? "LayerBench"
          : "30-Min Memory Soak";
    demoTimer = window.setInterval(() => {
      step += 6;
      if (step < total) {
        handlers.onProgress(step, total, `${label}: step ${step}/${total}`);
        return;
      }
      window.clearInterval(demoTimer);
      const now = new Date().toTimeString().slice(0, 5);
      const reportFile =
        kind === "quick"
          ? "hardware-report.md"
          : kind === "benchmark"
            ? "layerbench-report.json"
            : "gpu-soak.json";
      const title =
        kind === "quick"
          ? "Quick Check passed"
          : kind === "benchmark"
            ? "All 102/102 checks passed"
            : "Memory soak passed";
      handlers.onFinished(true, title, `${label} · ${now} · Saved in reports/`, reportFile);
    }, 90);

    return () => window.clearInterval(demoTimer);
  },

  async cancelTest(): Promise<void> {
    if (isTauri()) {
      await invoke("cancel_test");
      return;
    }
    window.clearInterval(demoTimer);
  },

  async loadProfiles(): Promise<AppProfile[]> {
    if (isTauri()) {
      return invoke<AppProfile[]>("load_profiles");
    }
    return [];
  },

  async saveProfiles(profiles: AppProfile[]): Promise<void> {
    if (isTauri()) {
      await invoke("save_profiles", { profiles });
    }
  },

  async browseExecutable(): Promise<string | null> {
    if (isTauri()) {
      return invoke<string | null>("browse_executable");
    }
    return null;
  },

  async launchApp(profile: AppProfile, safeMode: boolean): Promise<string> {
    if (isTauri()) {
      return invoke<string>("launch_app", { profile, safeMode });
    }
    return safeMode
      ? `Demo preview: would launch ${profile.name} in Safe Mode (plugins off).`
      : `Demo preview: would launch ${profile.name} via al-run.`;
  },

  async listPlugins(): Promise<InstalledPlugin[]> {
    if (isTauri()) {
      return invoke<InstalledPlugin[]>("list_plugins");
    }
    return demoPluginsState.map((p) => ({ ...p }));
  },

  async validatePluginRepoUrl(url: string): Promise<{ ok: boolean; error?: string; repoLabel?: string }> {
    if (isTauri()) {
      return invoke<{ ok: boolean; error?: string; repoLabel?: string }>("validate_plugin_repo_url", {
        url,
      });
    }
    const trimmed = url.trim();
    const validHost =
      /^https:\/\/(github\.com|gitlab\.com|codeberg\.org)\/[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+/.test(
        trimmed
      );
    if (!validHost) {
      return { ok: false, error: "Could not find a valid plugin release" };
    }
    return {
      ok: false,
      error: "Could not find a valid plugin release",
    };
  },

  async installLocalPlugin(kind: "zip" | "folder"): Promise<InstalledPlugin | null> {
    if (isTauri()) {
      return invoke<InstalledPlugin | null>("install_local_plugin", { kind });
    }
    return null;
  },

  async setPluginEnabled(id: string, enabled: boolean): Promise<void> {
    if (isTauri()) {
      await invoke("set_plugin_enabled", { id, enabled });
      return;
    }
    demoPluginsState = demoPluginsState.map((p) => (p.id === id ? { ...p, enabled } : p));
  },

  async uninstallPlugins(ids: string[]): Promise<void> {
    if (isTauri()) {
      await invoke("uninstall_plugins", { ids });
      return;
    }
    const removeSet = new Set(ids);
    demoPluginsState = demoPluginsState.filter((p) => !removeSet.has(p.id));
  },

  async listReports(): Promise<ReportEntry[]> {
    if (isTauri()) {
      return invoke<ReportEntry[]>("list_reports");
    }
    return [...demoReportsState];
  },

  async deleteReport(fileName: string): Promise<void> {
    if (isTauri()) {
      await invoke("delete_report", { fileName });
      return;
    }
    demoReportsState = demoReportsState.filter((r) => r.fileName !== fileName);
  },

  async openReportsFolder(): Promise<void> {
    if (isTauri()) {
      await invoke("open_reports_folder");
    }
  },

  async loadSettings(): Promise<LauncherSettings | null> {
    if (isTauri()) {
      return invoke<LauncherSettings>("load_settings");
    }
    return null;
  },

  async saveSettings(settings: LauncherSettings): Promise<void> {
    if (isTauri()) {
      await invoke("save_settings", { settings });
    }
  },

  async checkForUpdates(): Promise<UpdateCheckResult> {
    if (isTauri()) {
      return invoke<UpdateCheckResult>("check_for_updates");
    }
    return {
      upToDate: true,
      currentLabel: "Public Alpha · Build 2",
      latestLabel: "Public Alpha · Build 2",
      releaseUrl: REPO_URLS.anotherLayerReleases,
      note: "You are on the latest verified build. Updates never install silently.",
    };
  },

  async openExternalUrl(url: string): Promise<void> {
    if (isTauri()) {
      await invoke("open_external_url", { url });
      return;
    }
    window.open(url, "_blank", "noopener,noreferrer");
  },

  async copyToClipboard(text: string): Promise<boolean> {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      return false;
    }
  },
};
