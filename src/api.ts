import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppProfile,
  BannerItem,
  BannerSeverity,
  BenchmarkPreset,
  DetectedTools,
  ExportBundleResult,
  HardwareStatus,
  InstallAndHardwarePayload,
  InstalledPlugin,
  InstallProgress,
  LauncherSettings,
  LauncherUpdateResult,
  LaunchResult,
  OfficialPluginEntry,
  ReleaseAssets,
  ReleaseChannel,
  ReleaseInfo,
  RemoteCatalog,
  ReportEntry,
  RunDonePayload,
  RunLogPayload,
  TestKind,
  UpdateCheckResult,
} from "./types";
import { getBenchmarkPresetMeta } from "./types";
import { DEFAULT_CORE_VERSION, formatCoreBadge } from "./utils/version";

export const LAUNCHER_VERSION = "0.1.5";

export const REPO_URLS = {
  anotherLayer: "https://github.com/Androtim/AnotherLayer",
  anotherLayerIssues: "https://github.com/Androtim/AnotherLayer/issues/new/choose",
  anotherLayerReleases: "https://github.com/Androtim/AnotherLayer/releases",
  layerBench: "https://github.com/Androtim/LayerBench",
  layerBenchReleases: "https://github.com/Androtim/LayerBench/releases",
  site: "https://anotherlayer.dev/",
  progress: "https://anotherlayer.dev/progress/",
  fluxer: "https://fluxer.gg/fOcwWoqR",
} as const;

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/**
 * Browser-only preview mock data is strictly disabled inside the real Tauri desktop app.
 */
function isPreviewMode(): boolean {
  return !isTauri();
}

function previewParams(): URLSearchParams {
  return new URLSearchParams(typeof window !== "undefined" ? window.location.search : "");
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
    fileName: "compat-report.txt",
    savedLabel: "Today, 14:24",
    sizeLabel: "4 KB",
    statusLabel: "Passed",
    summary: "compat-report.txt · Passed · 4 KB",
    previewText: "Compatibility check passed.\nVulkan 1.4.364 ready.",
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

const DEMO_CATALOG: RemoteCatalog = {
  schemaVersion: 1,
  updatedAt: "2026-12-18T21:00:00Z",
  defaultChannel: "alpha",
  latest: {
    core: {
      version: DEFAULT_CORE_VERSION,
      tag: "build-3",
      releaseUrl: "https://github.com/Androtim/AnotherLayer/releases",
      notes: `Public Alpha ${DEFAULT_CORE_VERSION} with LayerBench v0.4.1 support.`,
    },
    launcher: {
      version: LAUNCHER_VERSION,
      tag: `v${LAUNCHER_VERSION}`,
      releaseUrl: "https://github.com/Androtim/AnotherLayer-Launcher/releases",
      notes: "Hides flashing console windows on Windows, clarifies Memory Soak and Quick Check status, and stabilizes CI release tests.",
    },
    layerbench: {
      version: "0.4.1",
      tag: "v0.4.1",
      releaseUrl: "https://github.com/Androtim/LayerBench/releases/tag/v0.4.1",
      notes: null,
    },
  },
  channels: null,
  banners: [
    {
      id: "alpha-welcome-2026-12",
      enabled: true,
      severity: "info",
      title: "Public Alpha Testing Open",
      message:
        "14 GPUs across NVIDIA, AMD, and Intel Arc are now verified (including Intel Arc B580 and B390 handheld). Run Quick Check to add your rig!",
      ctaLabel: "Hardware Testing Guide",
      ctaUrl: "https://github.com/Androtim/AnotherLayer/blob/main/docs/HARDWARE_TESTING.md",
      dismissible: true,
      minLauncherVersion: null,
      maxLauncherVersion: null,
      expiresAt: null,
    },
  ],
  officialPlugins: [
    {
      id: "anotherlayer-overlay",
      name: "In-App Overlay",
      description: "Adjust basic display settings while an app is running.",
      capability: "Overlay",
      status: "coming_soon",
      published: false,
      version: null,
      repoUrl: "https://github.com/Androtim/AnotherLayer-Plugin-Overlay",
      downloadUrl: null,
      sha256: null,
    },
    {
      id: "anotherlayer-telemetry-hud",
      name: "Telemetry HUD",
      description: "Lightweight frame-time graph and memory readout.",
      capability: "Telemetry",
      status: "coming_soon",
      published: false,
      version: null,
      repoUrl: "https://github.com/Androtim/AnotherLayer-Plugin-Telemetry",
      downloadUrl: null,
      sha256: null,
    },
    {
      id: "anotherlayer-input-mapper",
      name: "Input Mapper",
      description: "Custom controller profiles and dead-zone tuning.",
      capability: "Input",
      status: "coming_soon",
      published: false,
      version: null,
      repoUrl: "https://github.com/Androtim/AnotherLayer-Plugin-Input",
      downloadUrl: null,
      sha256: null,
    },
    {
      id: "anotherlayer-upscaler-hook",
      name: "Upscaler Hook",
      description: "Connect optional open-source image scaling backends.",
      capability: "Upscaler",
      status: "coming_soon",
      published: false,
      version: null,
      repoUrl: "https://github.com/Androtim/AnotherLayer-Plugin-Upscaler",
      downloadUrl: null,
      sha256: null,
    },
  ],
  source: "live",
};

interface WirePlatformAssetInfo {
  url: string;
  sha256?: string | null;
}

interface WireReleaseAssets {
  windows?: WirePlatformAssetInfo | null;
  linux_appimage?: WirePlatformAssetInfo | null;
  linux_deb?: WirePlatformAssetInfo | null;
  linux_tar?: WirePlatformAssetInfo | null;
}

interface WireReleaseInfo {
  version: string;
  tag: string;
  release_url: string;
  notes?: string | null;
  assets?: WireReleaseAssets | null;
}

interface WireChannelReleases {
  core?: WireReleaseInfo | null;
  launcher?: WireReleaseInfo | null;
  layerbench?: WireReleaseInfo | null;
}

interface WireCatalogChannels {
  stable?: WireChannelReleases | null;
  beta?: WireChannelReleases | null;
  alpha?: WireChannelReleases | null;
}

interface WireBannerItem {
  id: string;
  enabled: boolean;
  severity: string;
  title: string;
  message: string;
  cta_label?: string | null;
  cta_url?: string | null;
  dismissible: boolean;
  min_launcher_version?: string | null;
  max_launcher_version?: string | null;
  expires_at?: string | null;
}

interface WireRemoteCatalog {
  schema_version: number;
  updated_at: string;
  default_channel?: string | null;
  latest: {
    core: WireReleaseInfo;
    launcher: WireReleaseInfo;
    layerbench: WireReleaseInfo;
  };
  channels?: WireCatalogChannels | null;
  banners: WireBannerItem[];
  official_plugins: OfficialPluginEntry[];
  source: string;
}

function mapAsset(raw?: WirePlatformAssetInfo | null): { url: string; sha256: string | null } | null {
  if (!raw || !raw.url) return null;
  return { url: raw.url, sha256: raw.sha256 ?? null };
}

function mapReleaseAssets(raw?: WireReleaseAssets | null): ReleaseAssets | null {
  if (!raw) return null;
  return {
    windows: mapAsset(raw.windows),
    linuxAppimage: mapAsset(raw.linux_appimage),
    linuxDeb: mapAsset(raw.linux_deb),
    linuxTar: mapAsset(raw.linux_tar),
  };
}

function mapReleaseInfo(raw: WireReleaseInfo): ReleaseInfo {
  return {
    version: raw.version,
    tag: raw.tag,
    releaseUrl: raw.release_url,
    notes: raw.notes ?? null,
    assets: mapReleaseAssets(raw.assets),
  };
}

function mapChannelReleases(raw?: WireChannelReleases | null) {
  if (!raw) return null;
  return {
    core: raw.core ? mapReleaseInfo(raw.core) : null,
    launcher: raw.launcher ? mapReleaseInfo(raw.launcher) : null,
    layerbench: raw.layerbench ? mapReleaseInfo(raw.layerbench) : null,
  };
}

function mapBanner(raw: WireBannerItem): BannerItem {
  const severity: BannerSeverity =
    raw.severity === "success" || raw.severity === "warning" ? raw.severity : "info";
  return {
    id: raw.id,
    enabled: raw.enabled,
    severity,
    title: raw.title,
    message: raw.message,
    ctaLabel: raw.cta_label ?? null,
    ctaUrl: raw.cta_url ?? null,
    dismissible: raw.dismissible,
    minLauncherVersion: raw.min_launcher_version ?? null,
    maxLauncherVersion: raw.max_launcher_version ?? null,
    expiresAt: raw.expires_at ?? null,
  };
}

function mapWireCatalog(raw: WireRemoteCatalog): RemoteCatalog {
  return {
    schemaVersion: raw.schema_version,
    updatedAt: raw.updated_at,
    defaultChannel: raw.default_channel ?? null,
    latest: {
      core: mapReleaseInfo(raw.latest.core),
      launcher: mapReleaseInfo(raw.latest.launcher),
      layerbench: mapReleaseInfo(raw.latest.layerbench),
    },
    channels: raw.channels
      ? {
          stable: mapChannelReleases(raw.channels.stable),
          beta: mapChannelReleases(raw.channels.beta),
          alpha: mapChannelReleases(raw.channels.alpha),
        }
      : null,
    banners: (raw.banners ?? []).map(mapBanner),
    officialPlugins: (raw.official_plugins ?? []).map((p) => ({
      ...p,
      status: p.status || (p.published ? "available" : "coming_soon"),
      version: p.version ?? null,
      downloadUrl: p.downloadUrl ?? null,
      sha256: p.sha256 ?? null,
    })),
    source: raw.source === "live" ? "live" : "offline_fallback",
  };
}

let demoTimer: number | undefined;
let demoRunTimer: number | undefined;
let demoRunDoneHandler: ((payload: RunDonePayload) => void) | null = null;
let demoReportsState = [...DEMO_REPORTS];
let demoPluginsState = DEMO_PLUGINS.map((p) => ({ ...p }));

export interface RunStreamHandlers {
  onLog: (payload: RunLogPayload) => void;
  onDone: (payload: RunDonePayload) => void;
}

export interface TestStreamHandlers {
  onProgress: (progress: number, total: number, logLine: string) => void;
  onFinished: (ok: boolean, summaryTitle: string, summaryDetail: string, reportFile: string | null) => void;
}

export const api = {
  async getHardwareStatus(): Promise<HardwareStatus> {
    if (isTauri()) {
      return invoke<HardwareStatus>("get_hardware_status");
    }
    if (!isPreviewMode()) {
      return {
        gpuName: "AnotherLayer core (al-run) not installed yet",
        vramGbLabel: "",
        vendor: "Unknown",
        vulkanVersion: "Not checked",
        vulkanOk: false,
        driverWarning: false,
        driverUrl: REPO_URLS.anotherLayerReleases,
        driverLinkLabel: "Get AnotherLayer al-run",
        alRunAvailable: false,
        alRunPath: null,
        layerBenchFound: false,
        layerBenchPath: null,
        probeComplete: true,
      };
    }

    const params = previewParams();
    const isFresh = params.get("state") === "fresh" || params.get("no_al_run") === "1";
    const warn = params.get("hw") === "warn";
    const missingBench = isFresh || params.get("missing_bench") === "1";

    if (isFresh) {
      return {
        gpuName: "AnotherLayer core (al-run) not installed yet",
        vramGbLabel: "",
        vendor: "Unknown",
        vulkanVersion: "Not checked",
        vulkanOk: false,
        driverWarning: false,
        driverUrl: REPO_URLS.anotherLayerReleases,
        driverLinkLabel: "Get AnotherLayer al-run",
        alRunAvailable: false,
        alRunPath: null,
        layerBenchFound: false,
        layerBenchPath: null,
        probeComplete: true,
      };
    }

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
      alRunPath: "C:\\Users\\Demo\\AppData\\Local\\dev.anotherlayer.launcher\\bin\\anotherlayer\\al-run.exe",
      layerBenchFound: !missingBench,
      layerBenchPath: missingBench
        ? null
        : "C:\\Users\\Demo\\AppData\\Local\\dev.anotherlayer.launcher\\bin\\layerbench\\LayerBench.exe",
      probeComplete: true,
    };
  },

  async detectInstalledTools(): Promise<DetectedTools> {
    if (isTauri()) {
      return invoke<DetectedTools>("detect_installed_tools");
    }
    const params = previewParams();
    const isFresh = params.get("state") === "fresh" || params.get("no_al_run") === "1";
    const missingBench = isFresh || params.get("missing_bench") === "1";
    return {
      alRunFound: !isFresh,
      alRunPath: isFresh
        ? null
        : "C:\\Users\\Demo\\AppData\\Local\\dev.anotherlayer.launcher\\bin\\anotherlayer\\al-run.exe",
      alRunManaged: !isFresh,
      layerBenchFound: !missingBench,
      layerBenchPath: missingBench
        ? null
        : "C:\\Users\\Demo\\AppData\\Local\\dev.anotherlayer.launcher\\bin\\layerbench\\LayerBench.exe",
      layerBenchManaged: !missingBench,
      binDir: "C:\\Users\\Demo\\AppData\\Local\\dev.anotherlayer.launcher\\bin",
    };
  },

  async installAnotherLayerCore(
    onProgress: (p: InstallProgress) => void,
    options?: { requireSha256?: boolean }
  ): Promise<InstallAndHardwarePayload> {
    if (isTauri()) {
      const unlisten = await listen<InstallProgress>("install-progress", (event) => {
        if (event.payload.tool === "anotherlayer") {
          onProgress(event.payload);
        }
      });
      try {
        return await invoke<InstallAndHardwarePayload>("install_anotherlayer_core", {
          requireSha256: options?.requireSha256 ?? false,
        });
      } finally {
        unlisten();
      }
    }

    const steps: InstallProgress[] = [
      { tool: "anotherlayer", stage: "metadata", percent: 15, message: "Checking latest AnotherLayer release on GitHub..." },
      { tool: "anotherlayer", stage: "checksum", percent: 35, message: "Fetching SHA-256 checksums for build-2..." },
      { tool: "anotherlayer", stage: "download", percent: 70, message: "Downloading AnotherLayer-build-2-windows-x86_64.zip..." },
      { tool: "anotherlayer", stage: "extract", percent: 90, message: "SHA-256 verified. Extracting files..." },
      { tool: "anotherlayer", stage: "done", percent: 100, message: "AnotherLayer (build-2) ready!" },
    ];
    for (const s of steps) {
      onProgress(s);
      await new Promise((r) => window.setTimeout(r, 120));
    }
    const alPath = "C:\\Users\\Demo\\AppData\\Local\\dev.anotherlayer.launcher\\bin\\anotherlayer\\al-run.exe";
    return {
      install: {
        tool: "anotherlayer",
        version: `AnotherLayer ${DEFAULT_CORE_VERSION} (Public Alpha)`,
        tag: "build-3",
        installedPath: alPath,
        sha256Verified: true,
        sha256: "c9285bded180a4d1222ed85b6662ae98a4a02ccbc8a22403f1d5b7ec2821fe00",
        assetName: "AnotherLayer-build-3-windows-x86_64.zip",
      },
      hardware: {
        gpuName: "Intel Arc B580",
        vramGbLabel: "12 GB",
        vendor: "Intel",
        vulkanVersion: "1.4.364",
        vulkanOk: true,
        driverWarning: false,
        driverUrl: "https://www.intel.com/content/www/us/en/download-center/home.html",
        driverLinkLabel: "Official Intel driver page",
        alRunAvailable: true,
        alRunPath: alPath,
        layerBenchFound: false,
        layerBenchPath: null,
        probeComplete: true,
      },
      tools: {
        alRunFound: true,
        alRunPath: alPath,
        alRunManaged: true,
        layerBenchFound: false,
        layerBenchPath: null,
        layerBenchManaged: false,
        binDir: "C:\\Users\\Demo\\AppData\\Local\\dev.anotherlayer.launcher\\bin",
      },
      settings: {
        theme: "light",
        language: "English",
        coreBuildLabel: formatCoreBadge(DEMO_CATALOG),
        alRunPath: alPath,
        layerBenchPath: "",
        reportsDir: "reports/",
        pluginsDir: "plugins/",
        alwaysSafeMode: false,
        shareAnonymousStats: false,
        releaseChannel: "auto",
        autoUpdateCore: true,
        installedCoreTag: "build-3",
        installedLayerbenchTag: "v0.4.1",
      },
    };
  },

  async installLayerBench(
    onProgress: (p: InstallProgress) => void
  ): Promise<InstallAndHardwarePayload> {
    if (isTauri()) {
      const unlisten = await listen<InstallProgress>("install-progress", (event) => {
        if (event.payload.tool === "layerbench") {
          onProgress(event.payload);
        }
      });
      try {
        return await invoke<InstallAndHardwarePayload>("install_layerbench");
      } finally {
        unlisten();
      }
    }

    const steps: InstallProgress[] = [
      { tool: "layerbench", stage: "metadata", percent: 20, message: "Checking latest LayerBench release on GitHub..." },
      { tool: "layerbench", stage: "download", percent: 65, message: "Downloading LayerBench-v0.4.1-windows-x86_64.zip..." },
      { tool: "layerbench", stage: "extract", percent: 90, message: "SHA-256 verified. Extracting files..." },
      { tool: "layerbench", stage: "done", percent: 100, message: "LayerBench (v0.4.1) ready!" },
    ];
    for (const s of steps) {
      onProgress(s);
      await new Promise((r) => window.setTimeout(r, 120));
    }
    const lbPath = "C:\\Users\\Demo\\AppData\\Local\\dev.anotherlayer.launcher\\bin\\layerbench\\LayerBench.exe";
    const alPath = "C:\\Users\\Demo\\AppData\\Local\\dev.anotherlayer.launcher\\bin\\anotherlayer\\al-run.exe";
    return {
      install: {
        tool: "layerbench",
        version: "LayerBench v0.4.1",
        tag: "v0.4.1",
        installedPath: lbPath,
        sha256Verified: true,
        sha256: "aefc41472d9541d419cabd8c348c30c50447eaa02d5aeb2a2ec330e6e87f3a28",
        assetName: "LayerBench-v0.4.1-windows-x86_64.zip",
      },
      hardware: {
        gpuName: "Intel Arc B580",
        vramGbLabel: "12 GB",
        vendor: "Intel",
        vulkanVersion: "1.4.364",
        vulkanOk: true,
        driverWarning: false,
        driverUrl: "https://www.intel.com/content/www/us/en/download-center/home.html",
        driverLinkLabel: "Official Intel driver page",
        alRunAvailable: true,
        alRunPath: alPath,
        layerBenchFound: true,
        layerBenchPath: lbPath,
        probeComplete: true,
      },
      tools: {
        alRunFound: true,
        alRunPath: alPath,
        alRunManaged: true,
        layerBenchFound: true,
        layerBenchPath: lbPath,
        layerBenchManaged: true,
        binDir: "C:\\Users\\Demo\\AppData\\Local\\dev.anotherlayer.launcher\\bin",
      },
      settings: {
        theme: "light",
        language: "English",
        coreBuildLabel: formatCoreBadge(DEMO_CATALOG),
        alRunPath: alPath,
        layerBenchPath: lbPath,
        reportsDir: "reports/",
        pluginsDir: "plugins/",
        alwaysSafeMode: false,
        shareAnonymousStats: false,
        releaseChannel: "auto",
        autoUpdateCore: true,
        installedCoreTag: "build-3",
        installedLayerbenchTag: "v0.4.1",
      },
    };
  },

  async installLauncherUpdate(
    onProgress: (p: InstallProgress) => void
  ): Promise<LauncherUpdateResult> {
    if (isTauri()) {
      const unlisten = await listen<InstallProgress>("install-progress", (event) => {
        if (event.payload.tool === "launcher") {
          onProgress(event.payload);
        }
      });
      try {
        return await invoke<LauncherUpdateResult>("install_launcher_update");
      } finally {
        unlisten();
      }
    }

    const steps: InstallProgress[] = [
      { tool: "launcher", stage: "metadata", percent: 12, message: "Preparing Launcher 0.1.6 update..." },
      { tool: "launcher", stage: "checksum", percent: 24, message: "Fetching SHA-256 checksums for v0.1.6..." },
      { tool: "launcher", stage: "download", percent: 72, message: "Downloading AnotherLayer-Launcher_0.1.6_x64-setup.exe..." },
      { tool: "launcher", stage: "verify", percent: 94, message: "SHA-256 verified. Preparing update..." },
      { tool: "launcher", stage: "done", percent: 100, message: "Verified installer started for v0.1.6." },
    ];
    for (const s of steps) {
      onProgress(s);
      await new Promise((r) => window.setTimeout(r, 120));
    }
    return {
      version: "0.1.6",
      tag: "v0.1.6",
      assetName: "AnotherLayer-Launcher_0.1.6_x64-setup.exe",
      installedPath: "C:\\Users\\Demo\\AppData\\Local\\dev.anotherlayer.launcher\\updates\\AnotherLayer-Launcher_0.1.6_x64-setup.exe",
      sha256: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      sha256Verified: true,
      action: "installer_launched",
      shouldExit: false,
      message: "Preview mode: verified installer would launch for Launcher v0.1.6 (SHA-256 verified).",
    };
  },

  async locateAlRun(): Promise<string | null> {
    if (isTauri()) {
      return invoke<string | null>("locate_al_run");
    }
    return null;
  },

  async locateLayerBench(): Promise<string | null> {
    if (isTauri()) {
      return invoke<string | null>("locate_layerbench");
    }
    return "LayerBench.exe";
  },

  async startTest(
    kind: TestKind,
    handlers: TestStreamHandlers,
    preset: BenchmarkPreset = "standard"
  ): Promise<UnlistenFn> {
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
      await invoke("start_test", { kind, preset });
      return () => {
        unlistenProg();
        unlistenDone();
      };
    }

    window.clearInterval(demoTimer);
    let step = 0;
    const total = 102;
    const presetMeta = getBenchmarkPresetMeta(preset);
    const label =
      kind === "quick"
        ? "Quick Check"
        : kind === "benchmark"
          ? `LayerBench (${presetMeta.label})`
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
            ? presetMeta.reportFile
            : "gpu-soak.json";
      const title =
        kind === "quick"
          ? "Quick Check passed"
          : kind === "benchmark"
            ? `Benchmark completed (${presetMeta.label})`
            : "Memory Soak completed";
      const detail =
        kind === "quick"
          ? `All checks passed. Saved hardware-report.md and any capture files in reports/ (${now}).`
          : kind === "benchmark"
            ? `${presetMeta.label} preset finished. Saved ${presetMeta.reportFile} and ${presetMeta.screenshotFile} in reports/ (${now}).`
            : `Saved gpu-soak.json in reports/ (${now}).`;
      handlers.onFinished(true, title, detail, reportFile);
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

  async launchApp(
    profile: AppProfile,
    safeMode: boolean,
    handlers: RunStreamHandlers
  ): Promise<{ result: LaunchResult; unlisten: UnlistenFn }> {
    if (isTauri()) {
      const unlistenLog = await listen<RunLogPayload>("run:log", (event) => {
        handlers.onLog(event.payload);
      });
      const unlistenDone = await listen<RunDonePayload>("run:done", (event) => {
        handlers.onDone(event.payload);
      });
      const unlisten = () => {
        unlistenLog();
        unlistenDone();
      };
      try {
        const result = await invoke<LaunchResult>("launch_app", { profile, safeMode });
        return { result, unlisten };
      } catch (err) {
        unlisten();
        throw err;
      }
    }

    window.clearInterval(demoRunTimer);
    const workingDir = profile.executablePath.includes("\\")
      ? profile.executablePath.slice(0, profile.executablePath.lastIndexOf("\\"))
      : profile.executablePath.includes("/")
        ? profile.executablePath.slice(0, profile.executablePath.lastIndexOf("/"))
        : null;
    const result: LaunchResult = {
      pid: 48120,
      workingDir,
      message: safeMode
        ? `Demo preview: launched ${profile.name} in Safe Mode (plugins off).`
        : `Demo preview: launched ${profile.name} via al-run.`,
    };
    const simMode = previewParams().get("sim_run") || "ok";
    const lines: RunLogPayload[] =
      simMode === "fail"
        ? [
            { stream: "stdout", line: `[al-run] Starting ${profile.executablePath}` },
            { stream: "stdout", line: `[al-run] Working directory: ${workingDir ?? "(default)"}` },
            { stream: "stdout", line: "[vulkan] Initialized Intel Arc B580 (Vulkan 1.4.364)" },
            { stream: "stderr", line: "[loader] Missing sibling library: d3dcompiler_47.dll" },
            { stream: "stderr", line: "[al-run] Guest process exited unexpectedly (code 1)" },
          ]
        : [
            { stream: "stdout", line: `[al-run] Starting ${profile.executablePath}` },
            { stream: "stdout", line: `[al-run] Working directory: ${workingDir ?? "(default)"}` },
            { stream: "stdout", line: "[vulkan] Initialized Intel Arc B580 (Vulkan 1.4.364)" },
            { stream: "stdout", line: "[audio] WASAPI 48000 Hz stereo stream ready" },
            { stream: "stdout", line: `[runtime] ${safeMode ? "Safe Mode: plugins disabled" : "Loaded 1 verified plugin"}` },
            { stream: "stdout", line: "[runtime] Swapchain created: 1920x1080 BGRA8 (mailbox)" },
            { stream: "stderr", line: "[compat] Warning: optional telemetry hook skipped" },
            { stream: "stdout", line: "[runtime] Running smoothly (60.0 FPS)" },
          ];

    let idx = 0;
    demoRunDoneHandler = handlers.onDone;
    demoRunTimer = window.setInterval(() => {
      if (idx < lines.length) {
        handlers.onLog(lines[idx]);
        idx += 1;
        return;
      }
      window.clearInterval(demoRunTimer);
      demoRunTimer = undefined;
      demoRunDoneHandler = null;
      handlers.onDone(
        simMode === "fail"
          ? { exitCode: 1, durationMs: 1420, error: null }
          : { exitCode: 0, durationMs: 2840, error: null }
      );
    }, 160);

    return {
      result,
      unlisten: () => {
        window.clearInterval(demoRunTimer);
        demoRunTimer = undefined;
        demoRunDoneHandler = null;
      },
    };
  },

  async stopApp(): Promise<void> {
    if (isTauri()) {
      await invoke("stop_app");
      return;
    }
    window.clearInterval(demoRunTimer);
    demoRunTimer = undefined;
    const done = demoRunDoneHandler;
    demoRunDoneHandler = null;
    done?.({ exitCode: null, durationMs: 900, error: "Stopped by user." });
  },

  async listPlugins(): Promise<InstalledPlugin[]> {
    if (isTauri()) {
      return invoke<InstalledPlugin[]>("list_plugins");
    }
    if (previewParams().get("state") === "fresh") {
      return [];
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
    if (previewParams().get("state") === "fresh") {
      return [];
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

  async exportReportsBundle(selectedFiles?: string[]): Promise<ExportBundleResult> {
    if (isTauri()) {
      return invoke<ExportBundleResult>("export_reports_bundle", {
        selectedFiles: selectedFiles ?? null,
      });
    }
    let bundleable: ReportEntry[];
    if (selectedFiles !== undefined) {
      if (selectedFiles.length === 0) {
        throw new Error("Select at least one report file to export.");
      }
      const chosen = new Set<string>();
      for (const name of selectedFiles) {
        if (!name || name === "." || name === ".." || name.includes("..") || /[\\/:]/.test(name)) {
          throw new Error(`invalid report filename \`${name}\``);
        }
        if (!name.toLowerCase().endsWith(".zip")) {
          chosen.add(name);
        }
      }
      bundleable = demoReportsState.filter((r) => chosen.has(r.fileName));
      if (bundleable.length === 0) {
        throw new Error("Select at least one non-zip report file to export.");
      }
    } else {
      bundleable = demoReportsState.filter((r) => !r.fileName.toLowerCase().endsWith(".zip"));
      if (bundleable.length === 0) {
        throw new Error(
          "No report files found in reports/ to bundle yet. Run Quick Check or Benchmark first."
        );
      }
    }
    const fileName = "anotherlayer-reports-20261219-233700.zip";
    const result: ExportBundleResult = {
      fileName,
      fullPath: `reports/${fileName}`,
      fileCount: bundleable.length,
      sizeBytes: 1_940_000,
      sizeLabel: "1.9 MB",
      includedFiles: bundleable.map((r) => r.fileName).sort(),
    };
    if (!demoReportsState.some((r) => r.fileName === fileName)) {
      demoReportsState = [
        ...demoReportsState,
        {
          fileName,
          savedLabel: "Just now",
          sizeLabel: result.sizeLabel,
          statusLabel: "Saved",
          summary: `${fileName} · Saved · ${result.sizeLabel}`,
          previewText: `Report bundle archive (${result.sizeLabel}) in reports/${fileName}`,
          isImage: false,
        },
      ];
    }
    return result;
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

  async fetchRemoteCatalog(): Promise<RemoteCatalog> {
    if (isTauri()) {
      const raw = await invoke<WireRemoteCatalog>("fetch_remote_catalog");
      return mapWireCatalog(raw);
    }
    const hideBanner = previewParams().get("no_banner") === "1";
    return {
      ...DEMO_CATALOG,
      banners: hideBanner ? [] : DEMO_CATALOG.banners.map((b) => ({ ...b })),
      officialPlugins: DEMO_CATALOG.officialPlugins.map((p) => ({ ...p })),
    };
  },

  async checkForUpdates(requestedChannel?: ReleaseChannel): Promise<UpdateCheckResult> {
    if (isTauri()) {
      return invoke<UpdateCheckResult>("check_for_updates");
    }
    const params = previewParams();
    const simUpdates = params.get("sim_updates");
    const channel: ReleaseChannel =
      requestedChannel ||
      ((params.get("channel") as ReleaseChannel | null) ?? "auto");
    const isComingSoon =
      simUpdates === "coming_soon" || channel === "stable" || channel === "beta";
    const hasUpdates = simUpdates === "1" || simUpdates === "available";
    const badge = formatCoreBadge(DEMO_CATALOG);

    if (hasUpdates) {
      return {
        upToDate: false,
        currentLabel: `Launcher v${LAUNCHER_VERSION} · ${badge}`,
        latestLabel: "Launcher v0.1.6 & Core Build 4",
        releaseUrl: "https://github.com/Androtim/AnotherLayer-Launcher/releases/tag/v0.1.6",
        note: "New Public Alpha updates are available. All updates are SHA-256 verified before running.",
        launcherUpToDate: false,
        launcherCurrentVersion: LAUNCHER_VERSION,
        launcherLatestVersion: "0.1.6",
        launcherLatestTag: "v0.1.6",
        launcherReleaseUrl: "https://github.com/Androtim/AnotherLayer-Launcher/releases/tag/v0.1.6",
        coreUpToDate: false,
        coreCurrentLabel: badge,
        coreLatestVersion: "Build 4",
        coreLatestTag: "build-4",
        coreReleaseUrl: "https://github.com/Androtim/AnotherLayer/releases/tag/build-4",
        layerbenchUpToDate: true,
        layerbenchCurrentTag: "v0.4.1",
        layerbenchLatestVersion: "0.4.1",
        layerbenchLatestTag: "v0.4.1",
        layerbenchReleaseUrl: "https://github.com/Androtim/LayerBench/releases/tag/v0.4.1",
        catalogSource: "live",
        requestedChannel: channel,
        effectiveChannel: "alpha",
        defaultChannel: "alpha",
        channelComingSoon: isComingSoon,
        channelNotice: isComingSoon
          ? `${channel === "beta" ? "Beta" : "Stable"} is coming soon. Alpha is currently active during public testing.`
          : null,
        channelAvailability: { stable: false, beta: false, alpha: true },
      };
    }

    return {
      upToDate: true,
      currentLabel: `Launcher v${LAUNCHER_VERSION} · ${badge}`,
      latestLabel: `v${LAUNCHER_VERSION} / ${DEFAULT_CORE_VERSION}`,
      releaseUrl: REPO_URLS.anotherLayerReleases,
      note: isComingSoon
        ? `${channel === "beta" ? "Beta" : "Stable"} is coming soon. Alpha is currently active during public testing. Everything on the active channel is up to date.`
        : "Launcher, AnotherLayer Core, and LayerBench match the latest Public Alpha release. All updates are SHA-256 verified.",
      launcherUpToDate: true,
      launcherCurrentVersion: LAUNCHER_VERSION,
      launcherLatestVersion: DEMO_CATALOG.latest.launcher.version,
      launcherLatestTag: DEMO_CATALOG.latest.launcher.tag,
      launcherReleaseUrl: DEMO_CATALOG.latest.launcher.releaseUrl,
      coreUpToDate: true,
      coreCurrentLabel: badge,
      coreLatestVersion: DEMO_CATALOG.latest.core.version,
      coreLatestTag: DEMO_CATALOG.latest.core.tag,
      coreReleaseUrl: DEMO_CATALOG.latest.core.releaseUrl,
      layerbenchUpToDate: true,
      layerbenchCurrentTag: "v0.4.1",
      layerbenchLatestVersion: DEMO_CATALOG.latest.layerbench.version,
      layerbenchLatestTag: DEMO_CATALOG.latest.layerbench.tag,
      layerbenchReleaseUrl: DEMO_CATALOG.latest.layerbench.releaseUrl,
      catalogSource: DEMO_CATALOG.source,
      requestedChannel: channel,
      effectiveChannel: "alpha",
      defaultChannel: "alpha",
      channelComingSoon: isComingSoon,
      channelNotice: isComingSoon
        ? `${channel === "beta" ? "Beta" : "Stable"} is coming soon. Alpha is currently active during public testing.`
        : null,
      channelAvailability: { stable: false, beta: false, alpha: true },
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
