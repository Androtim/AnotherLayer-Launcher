export type NavTab = "tests" | "run" | "plugins" | "reports" | "settings";

export type ThemePreference = "system" | "light" | "dark";

export type TestKind = "quick" | "benchmark" | "soak";

export type TestRunPhase = "idle" | "running" | "done" | "cancelled" | "failed";

export interface HardwareStatus {
  gpuName: string;
  vramGbLabel: string;
  vendor: string;
  vulkanVersion: string;
  vulkanOk: boolean;
  driverWarning: boolean;
  driverUrl: string;
  driverLinkLabel: string;
  alRunAvailable: boolean;
  layerBenchFound: boolean;
  layerBenchPath: string | null;
}

export interface TestRunState {
  phase: TestRunPhase;
  kind: TestKind;
  progress: number;
  total: number;
  summaryTitle: string;
  summaryDetail: string;
  logs: string[];
  lastReportFile: string | null;
}

export interface AppProfile {
  id: string;
  name: string;
  executablePath: string;
  memoryTarget: "auto80" | "off";
  extraArgs: string;
  headless: boolean;
  waylandPointerLock: boolean;
  strictPluginSha256: boolean;
  customCacheDir: string;
}

export interface InstalledPlugin {
  id: string;
  name: string;
  version: string;
  capabilities: string[];
  sha256Verified: boolean;
  enabled: boolean;
  source: "official" | "local" | "repo";
  description: string;
}

export interface OfficialPluginEntry {
  id: string;
  name: string;
  capability: string;
  description: string;
  repoUrl: string;
  published: boolean;
}

export interface ReportEntry {
  fileName: string;
  savedLabel: string;
  sizeLabel: string;
  statusLabel: "Passed" | "Saved" | "Warning" | "Failed";
  summary: string;
  previewText: string;
  isImage: boolean;
}

export interface LauncherSettings {
  theme: ThemePreference;
  language: string;
  coreBuildLabel: string;
  alRunPath: string;
  reportsDir: string;
  pluginsDir: string;
  alwaysSafeMode: boolean;
  shareAnonymousStats: boolean;
}

export interface UpdateCheckResult {
  upToDate: boolean;
  currentLabel: string;
  latestLabel: string;
  releaseUrl: string;
  note: string;
}

export interface ModalConfig {
  title: string;
  body: string;
  confirmLabel?: string;
  secondaryLabel?: string;
  onConfirm?: () => void | Promise<void>;
  onSecondary?: () => void | Promise<void>;
}
