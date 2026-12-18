import type {
  AppProfile,
  HardwareStatus,
  InstalledPlugin,
  LauncherSettings,
  NavTab,
  OfficialPluginEntry,
  RemoteCatalog,
  ReportEntry,
  TestRunState,
  UpdateCheckResult,
} from "./types";

export interface AppState {
  activeTab: NavTab;
  hardware: HardwareStatus;
  testRun: TestRunState;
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
  settings: LauncherSettings;
  updateCheck: UpdateCheckResult | null;
  toastMessage: string;
}

export const INITIAL_STATE: AppState = {
  activeTab: "tests",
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
    layerBenchFound: true,
    layerBenchPath: "LayerBench.exe",
  },
  testRun: {
    phase: "done",
    kind: "benchmark",
    progress: 102,
    total: 102,
    summaryTitle: "All 102/102 checks passed",
    summaryDetail: "LayerBench · 14:32 · Saved in reports/",
    logs: [
      "Checking GPU and Vulkan 1.4 baseline",
      "Checking audio sink and controller input",
      "Running 102 LayerBench checks",
      "Saved reports/layerbench-report.json",
    ],
    lastReportFile: "layerbench-report.json",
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
  officialPlugins: [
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
  ],
  catalog: {
    schemaVersion: 1,
    updatedAt: "2026-12-18T21:00:00Z",
    latest: {
      core: {
        version: "Build 2",
        tag: "build-2",
        releaseUrl: "https://github.com/Androtim/AnotherLayer/releases/tag/build-2",
        notes: "Public Alpha Build 2 with LayerBench v0.4.1 support.",
      },
      launcher: {
        version: "0.1.1",
        tag: "v0.1.1",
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
    banners: [],
    officialPlugins: [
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
    ],
    source: "offline_fallback",
  },
  catalogRefreshing: false,
  selectedPluginIds: new Set<string>(),
  pluginSearchQuery: "",
  pluginFindError: null,
  reports: [],
  settings: {
    theme: "light",
    language: "English",
    coreBuildLabel: "Public Alpha · Build 2",
    alRunPath: "al-run",
    reportsDir: "reports/",
    pluginsDir: "plugins/",
    alwaysSafeMode: false,
    shareAnonymousStats: false,
  },
  updateCheck: null,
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
    }, 3200);
  }

  private emit(): void {
    for (const listener of this.listeners) {
      listener();
    }
  }
}

export const store = new Store();
