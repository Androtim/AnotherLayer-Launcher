export type NavTab = "tests" | "run" | "plugins" | "reports" | "settings";

export type ThemePreference = "system" | "light" | "dark";

export type ReleaseChannel = "auto" | "stable" | "beta" | "alpha";

export interface ChannelAvailability {
  stable: boolean;
  beta: boolean;
  alpha: boolean;
}

export interface LauncherUpdateResult {
  version: string;
  tag: string;
  assetName: string;
  installedPath: string;
  sha256: string;
  sha256Verified: boolean;
  action: string;
  shouldExit: boolean;
  message: string;
}

export type TestKind = "quick" | "benchmark" | "soak";

export type BenchmarkPreset = "standard" | "heavy" | "extreme";

export interface BenchmarkPresetMeta {
  id: BenchmarkPreset;
  label: string;
  shortLabel: string;
  detail: string;
  badge: string;
  buttonLabel: string;
  reportFile: string;
  screenshotFile: string;
}

export const BENCHMARK_PRESETS: readonly BenchmarkPresetMeta[] = [
  {
    id: "standard",
    label: "Standard",
    shortLabel: "Standard",
    detail: "102 checks, ~20s",
    badge: "102 checks",
    buttonLabel: "Run Standard (102 checks)",
    reportFile: "layerbench-report.json",
    screenshotFile: "layerbench_frame.png",
  },
  {
    id: "heavy",
    label: "Heavy 4K",
    shortLabel: "Heavy 4K",
    detail: "Full RT, ~45s",
    badge: "~45s",
    buttonLabel: "Run Heavy 4K",
    reportFile: "layerbench-heavy-4k.json",
    screenshotFile: "layerbench_heavy_4k.png",
  },
  {
    id: "extreme",
    label: "Extreme 4K",
    shortLabel: "Extreme 4K",
    detail: "85% VRAM + RT, ~60s",
    badge: "~60s",
    buttonLabel: "Run Extreme 4K",
    reportFile: "layerbench-extreme-4k.json",
    screenshotFile: "layerbench_extreme_4k.png",
  },
] as const;

export function getBenchmarkPresetMeta(preset: BenchmarkPreset): BenchmarkPresetMeta {
  return BENCHMARK_PRESETS.find((p) => p.id === preset) ?? BENCHMARK_PRESETS[0];
}

export type TestRunPhase = "idle" | "running" | "done" | "cancelled" | "failed";

export type AppRunPhase = "idle" | "running" | "exited" | "failed" | "stopped";

export interface AppRunLogEntry {
  line: string;
  stream: "stdout" | "stderr" | "system";
}

export interface RunLogPayload {
  line: string;
  stream: string;
}

export interface RunDonePayload {
  exitCode: number | null;
  durationMs: number;
  error: string | null;
}

export interface LaunchResult {
  pid: number;
  workingDir: string | null;
  message: string;
}

export interface AppRunState {
  phase: AppRunPhase;
  profileName: string;
  executablePath: string;
  workingDir: string | null;
  safeMode: boolean;
  pid: number | null;
  exitCode: number | null;
  durationMs: number | null;
  error: string | null;
  logs: AppRunLogEntry[];
  truncatedCount: number;
}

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
  alRunPath: string | null;
  layerBenchFound: boolean;
  layerBenchPath: string | null;
  probeComplete: boolean;
}

export interface DetectedTools {
  alRunFound: boolean;
  alRunPath: string | null;
  alRunManaged: boolean;
  layerBenchFound: boolean;
  layerBenchPath: string | null;
  layerBenchManaged: boolean;
  binDir: string;
}

export interface InstallProgress {
  tool: string;
  stage: string;
  percent: number;
  message: string;
}

export interface InstallResult {
  tool: string;
  version: string;
  tag: string;
  installedPath: string;
  sha256Verified: boolean;
  sha256: string | null;
  assetName: string;
}

export interface InstallAndHardwarePayload {
  install: InstallResult;
  hardware: HardwareStatus;
  tools: DetectedTools;
  settings: LauncherSettings;
}

export interface ToolInstallState {
  activeTool: "anotherlayer" | "layerbench" | "launcher" | null;
  percent: number;
  message: string;
  error: string | null;
}

export interface TestRunState {
  phase: TestRunPhase;
  kind: TestKind;
  preset: BenchmarkPreset;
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
  status: string;
  version: string | null;
  downloadUrl: string | null;
  sha256: string | null;
}

export type BannerSeverity = "info" | "success" | "warning";

export interface BannerItem {
  id: string;
  enabled: boolean;
  severity: BannerSeverity;
  title: string;
  message: string;
  ctaLabel: string | null;
  ctaUrl: string | null;
  dismissible: boolean;
  minLauncherVersion: string | null;
  maxLauncherVersion: string | null;
  expiresAt: string | null;
}

export interface ReleaseAssets {
  windows: { url: string; sha256: string | null } | null;
  linuxAppimage: { url: string; sha256: string | null } | null;
  linuxDeb: { url: string; sha256: string | null } | null;
  linuxTar: { url: string; sha256: string | null } | null;
}

export interface ReleaseInfo {
  version: string;
  tag: string;
  releaseUrl: string;
  notes: string | null;
  assets?: ReleaseAssets | null;
}

export interface LatestReleases {
  core: ReleaseInfo;
  launcher: ReleaseInfo;
  layerbench: ReleaseInfo;
}

export interface ChannelReleases {
  core: ReleaseInfo | null;
  launcher: ReleaseInfo | null;
  layerbench: ReleaseInfo | null;
}

export interface CatalogChannels {
  stable: ChannelReleases | null;
  beta: ChannelReleases | null;
  alpha: ChannelReleases | null;
}

export interface RemoteCatalog {
  schemaVersion: number;
  updatedAt: string;
  defaultChannel: string | null;
  latest: LatestReleases;
  channels: CatalogChannels | null;
  banners: BannerItem[];
  officialPlugins: OfficialPluginEntry[];
  source: "live" | "offline_fallback";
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

export interface ExportBundleResult {
  fileName: string;
  fullPath: string;
  fileCount: number;
  sizeBytes: number;
  sizeLabel: string;
  includedFiles: string[];
}

export interface LauncherSettings {
  theme: ThemePreference;
  language: string;
  coreBuildLabel: string;
  alRunPath: string;
  layerBenchPath: string;
  reportsDir: string;
  pluginsDir: string;
  alwaysSafeMode: boolean;
  shareAnonymousStats: boolean;
  releaseChannel: ReleaseChannel;
  autoUpdateCore: boolean;
  installedCoreTag: string;
  installedLayerbenchTag: string;
}

export interface UpdateCheckResult {
  upToDate: boolean;
  currentLabel: string;
  latestLabel: string;
  releaseUrl: string;
  note: string;
  launcherUpToDate: boolean;
  launcherCurrentVersion: string;
  launcherLatestVersion: string;
  launcherLatestTag: string;
  launcherReleaseUrl: string;
  coreUpToDate: boolean;
  coreCurrentLabel: string;
  coreLatestVersion: string;
  coreLatestTag: string;
  coreReleaseUrl: string;
  layerbenchUpToDate: boolean;
  layerbenchCurrentTag: string;
  layerbenchLatestVersion: string;
  layerbenchLatestTag: string;
  layerbenchReleaseUrl: string;
  catalogSource: string;
  requestedChannel: ReleaseChannel;
  effectiveChannel: "stable" | "beta" | "alpha";
  defaultChannel: "stable" | "beta" | "alpha";
  channelComingSoon: boolean;
  channelNotice: string | null;
  channelAvailability: ChannelAvailability;
}

export interface ModalConfig {
  title: string;
  body: string;
  confirmLabel?: string;
  secondaryLabel?: string;
  onConfirm?: () => void | Promise<void>;
  onSecondary?: () => void | Promise<void>;
}
