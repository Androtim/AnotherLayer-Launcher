import type {
  AppProfile,
  AppRunState,
  BenchmarkPreset,
  DetectedTools,
  ExportBundleResult,
  HardwareStatus,
  InstalledPlugin,
  LauncherSettings,
  NavTab,
  OfficialPluginEntry,
  RemoteCatalog,
  ReportEntry,
  TestRunState,
  ToolInstallState,
  UpdateCheckResult,
} from "./types";
import { DEFAULT_CORE_VERSION } from "./utils/version";

export const MAX_APP_RUN_LOGS = 500;

export interface AppState {
  activeTab: NavTab;
  hardware: HardwareStatus;
  tools: DetectedTools | null;
  installState: ToolInstallState;
  testRun: TestRunState;
  benchmarkPreset: BenchmarkPreset;
  appRun: AppRunState;
  profiles: AppProfile[];
  selectedProfileId: string;
  plugins: InstalledPlugin[];
  officialPlugins: OfficialPluginEntry[];
  catalog: RemoteCatalog;
  catalogRefreshing: boolean;
  selectedPluginIds: Set<string>;
  pluginSearchQuery: string;
  pluginFindError: string | null;
  reports: ReportEntry[];
  selectedReportFiles: Set<string>;
  reportSelectionInitialized: boolean;
  lastBundle: ExportBundleResult | null;
  bundleBusy: boolean;
  bundleError: string | null;
  settings: LauncherSettings;
  updateCheck: UpdateCheckResult | null;
  autoUpdateNote: string | null;
  launcherUpdateNote: string | null;
  toastMessage: string;
}

const DEFAULT_OFFICIAL_PLUGINS: OfficialPluginEntry[] = [
  {
    id: "anotherlayer-overlay",
    name: "In-App Overlay",
    capability: "Overlay",
    description: "Adjust basic display settings while an app is running.",
    repoUrl: "https://github.com/Androtim/AnotherLayer-Plugin-Overlay",
    published: false,
    status: "coming_soon",
    version: null,
    downloadUrl: null,
    sha256: null,
  },
  {
    id: "anotherlayer-telemetry-hud",
    name: "Telemetry HUD",
    capability: "Telemetry",
    description: "Lightweight frame-time graph and memory readout.",
    repoUrl: "https://github.com/Androtim/AnotherLayer-Plugin-Telemetry",
    published: false,
    status: "coming_soon",
    version: null,
    downloadUrl: null,
    sha256: null,
  },
  {
    id: "anotherlayer-input-mapper",
    name: "Input Mapper",
    capability: "Input",
    description: "Custom controller profiles and dead-zone tuning.",
    repoUrl: "https://github.com/Androtim/AnotherLayer-Plugin-Input",
    published: false,
    status: "coming_soon",
    version: null,
    downloadUrl: null,
    sha256: null,
  },
  {
    id: "anotherlayer-upscaler-hook",
    name: "Upscaler Hook",
    capability: "Upscaler",
    description: "Connect optional open-source image scaling backends.",
    repoUrl: "https://github.com/Androtim/AnotherLayer-Plugin-Upscaler",
    published: false,
    status: "coming_soon",
    version: null,
    downloadUrl: null,
    sha256: null,
  },
];

export const INITIAL_STATE: AppState = {
  activeTab: "tests",
  hardware: {
    gpuName: "Checking hardware...",
    vramGbLabel: "",
    vendor: "Unknown",
    vulkanVersion: "Not checked",
    vulkanOk: false,
    driverWarning: false,
    driverUrl: "https://github.com/Androtim/AnotherLayer/releases",
    driverLinkLabel: "Get AnotherLayer al-run",
    alRunAvailable: false,
    alRunPath: null,
    layerBenchFound: false,
    layerBenchPath: null,
    probeComplete: false,
  },
  tools: null,
  installState: {
    activeTool: null,
    percent: 0,
    message: "",
    error: null,
  },
  testRun: {
    phase: "idle",
    kind: "quick",
    preset: "standard",
    progress: 0,
    total: 102,
    summaryTitle: "",
    summaryDetail: "",
    logs: [],
    lastReportFile: null,
  },
  benchmarkPreset: "standard",
  appRun: {
    phase: "idle",
    profileName: "",
    executablePath: "",
    workingDir: null,
    safeMode: false,
    pid: null,
    exitCode: null,
    durationMs: null,
    error: null,
    logs: [],
    truncatedCount: 0,
  },
  profiles: [
    {
      id: "layerbench",
      name: "LayerBench v0.4.1",
      executablePath: "LayerBench.exe",
      memoryTarget: "auto80",
      extraArgs: "",
      headless: false,
      waylandPointerLock: false,
      strictPluginSha256: false,
      customCacheDir: "",
    },
    {
      id: "godot-48",
      name: "Godot 4.8",
      executablePath: "Godot_v4.8_win64.exe",
      memoryTarget: "auto80",
      extraArgs: "",
      headless: false,
      waylandPointerLock: false,
      strictPluginSha256: false,
      customCacheDir: "",
    },
  ],
  selectedProfileId: "layerbench",
  plugins: [],
  officialPlugins: DEFAULT_OFFICIAL_PLUGINS.map((p) => ({ ...p })),
  catalog: {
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
        version: "0.1.5",
        tag: "v0.1.5",
        releaseUrl: "https://github.com/Androtim/AnotherLayer-Launcher/releases",
        notes: null,
      },
      layerbench: {
        version: "0.4.1",
        tag: "v0.4.1",
        releaseUrl: "https://github.com/Androtim/LayerBench/releases/tag/v0.4.1",
        notes: null,
      },
    },
    channels: null,
    banners: [],
    officialPlugins: DEFAULT_OFFICIAL_PLUGINS.map((p) => ({ ...p })),
    source: "offline_fallback",
  },
  catalogRefreshing: false,
  selectedPluginIds: new Set<string>(),
  pluginSearchQuery: "",
  pluginFindError: null,
  reports: [],
  selectedReportFiles: new Set<string>(),
  reportSelectionInitialized: false,
  lastBundle: null,
  bundleBusy: false,
  bundleError: null,
  settings: {
    theme: "light",
    language: "English",
    coreBuildLabel: `Public Alpha · ${DEFAULT_CORE_VERSION}`,
    alRunPath: "al-run",
    layerBenchPath: "",
    reportsDir: "reports/",
    pluginsDir: "plugins/",
    alwaysSafeMode: false,
    shareAnonymousStats: false,
    releaseChannel: "auto",
    autoUpdateCore: true,
    installedCoreTag: "",
    installedLayerbenchTag: "",
  },
  updateCheck: null,
  autoUpdateNote: null,
  launcherUpdateNote: null,
  toastMessage: "",
};

type Listener = () => void;

class Store {
  private state: AppState = INITIAL_STATE;
  private listeners = new Set<Listener>();
  private toastTimer: number | undefined;

  get(): AppState {
    return this.state;
  }

  update(patch: Partial<AppState>): void {
    this.state = { ...this.state, ...patch };
    this.emit();
  }

  mutate(fn: (draft: AppState) => void): void {
    fn(this.state);
    this.emit();
  }

  subscribe(listener: Listener): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  showToast(message: string): void {
    window.clearTimeout(this.toastTimer);
    this.state = { ...this.state, toastMessage: message };
    this.emit();
    this.toastTimer = window.setTimeout(() => {
      this.state = { ...this.state, toastMessage: "" };
      this.emit();
    }, 3400);
  }

  setQuiet(patch: Partial<AppState>): void {
    this.state = { ...this.state, ...patch };
  }

  private emit(): void {
    for (const listener of this.listeners) {
      listener();
    }
  }
}

export function isSelectableReportFile(fileName: string): boolean {
  return !fileName.toLowerCase().endsWith(".zip");
}

export function syncReportSelection(
  prevReports: ReportEntry[],
  nextReports: ReportEntry[],
  prevSelected: Set<string>,
  initialized: boolean
): { selectedReportFiles: Set<string>; reportSelectionInitialized: boolean } {
  const selectable = nextReports
    .map((r) => r.fileName)
    .filter(isSelectableReportFile);

  if (!initialized) {
    return {
      selectedReportFiles: new Set(selectable),
      reportSelectionInitialized: nextReports.length > 0,
    };
  }

  const prevNames = new Set(prevReports.map((r) => r.fileName));
  const nextSelected = new Set<string>();
  for (const name of selectable) {
    if (prevSelected.has(name) || !prevNames.has(name)) {
      nextSelected.add(name);
    }
  }
  return {
    selectedReportFiles: nextSelected,
    reportSelectionInitialized: true,
  };
}

export const store = new Store();
