import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/layout.css";
import "./styles/components.css";

import { api, isTauri } from "./api";
import { bindBannerEvents, renderBanners } from "./components/banners";
import { startCoreInstall } from "./components/install";
import { bindModalEvents, renderModalShell } from "./components/modal";
import { renderSidebar, resolveDarkMode } from "./components/sidebar";
import { bindStatusBarEvents, renderStatusBar } from "./components/statusbar";
import { bindPluginsEvents, renderPluginsPage } from "./pages/plugins";
import { bindReportsEvents, renderReportsPage } from "./pages/reports";
import { bindRunEvents, renderRunPage } from "./pages/run";
import { bindSettingsEvents, renderSettingsPage } from "./pages/settings";
import { bindTestsEvents, renderTestsPage } from "./pages/tests";
import { store, syncReportSelection } from "./state";
import {
  getBenchmarkPresetMeta,
  type BenchmarkPreset,
  type NavTab,
  type ThemePreference,
} from "./types";

function applyThemeAttribute(theme: ThemePreference): void {
  const isDark = resolveDarkMode(theme);
  document.documentElement.setAttribute("data-theme", isDark ? "dark" : "light");
}

function renderApp(): void {
  const appRoot = document.getElementById("app");
  if (!appRoot) return;

  const state = store.get();
  applyThemeAttribute(state.settings.theme);

  let pageHtml = "";
  switch (state.activeTab) {
    case "tests":
      pageHtml = renderTestsPage();
      break;
    case "run":
      pageHtml = renderRunPage();
      break;
    case "plugins":
      pageHtml = renderPluginsPage();
      break;
    case "reports":
      pageHtml = renderReportsPage();
      break;
    case "settings":
      pageHtml = renderSettingsPage();
      break;
  }

  const bannersHtml = renderBanners(state.catalog.banners);

  appRoot.innerHTML = `
    <div class="shell">
      ${renderSidebar(state.activeTab, state.settings.theme)}
      <main class="main-pane" id="main-pane">
        ${bannersHtml ? `<div class="page-inner banner-slot">${bannersHtml}</div>` : ""}
        ${pageHtml}
      </main>
      ${renderStatusBar(state.hardware, state.installState, state.catalog)}
    </div>
    <div class="toast" role="status" aria-live="polite">${state.toastMessage}</div>
    ${renderModalShell()}
  `;

  bindShellEvents(appRoot);
  bindStatusBarEvents(appRoot);
  bindModalEvents();

  const mainPane = document.getElementById("main-pane");
  if (mainPane) {
    bindBannerEvents(mainPane, renderApp);
    switch (state.activeTab) {
      case "tests":
        bindTestsEvents(mainPane);
        break;
      case "run":
        bindRunEvents(mainPane);
        break;
      case "plugins":
        bindPluginsEvents(mainPane);
        break;
      case "reports":
        bindReportsEvents(mainPane);
        break;
      case "settings":
        bindSettingsEvents(mainPane);
        break;
    }
  }
}

function bindShellEvents(root: HTMLElement): void {
  root.querySelectorAll<HTMLButtonElement>("[data-nav-tab]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const tab = btn.dataset.navTab as NavTab;
      store.update({ activeTab: tab });
    });
  });

  root.querySelector('[data-action="toggle-theme"]')?.addEventListener("click", () => {
    const current = store.get().settings.theme;
    const next: ThemePreference = resolveDarkMode(current) ? "light" : "dark";
    const nextSettings = { ...store.get().settings, theme: next };
    store.update({ settings: nextSettings });
    void api.saveSettings(nextSettings);
  });

  root.querySelectorAll<HTMLAnchorElement>("[data-external-link]").forEach((link) => {
    link.addEventListener("click", (e) => {
      e.preventDefault();
      const url = link.dataset.externalLink;
      if (url) {
        void api.openExternalUrl(url);
      }
    });
  });
}

async function bootstrap(): Promise<void> {
  const params = new URLSearchParams(window.location.search);
  const tabParam = params.get("tab");
  const themeParam = params.get("theme");
  const simRunParam = !isTauri() ? params.get("sim_run") : null;
  const simTestParam = !isTauri() ? params.get("sim_test") : null;
  const presetParam = !isTauri() ? params.get("preset") : null;
  const simBundleParam = !isTauri() ? params.get("sim_bundle") : null;
  const unselectParam = !isTauri() ? params.get("unselect") : null;
  const simUpdatesParam = !isTauri() ? params.get("sim_updates") : null;
  const channelParam = !isTauri() ? params.get("channel") : null;

  const validTabs: NavTab[] = ["tests", "run", "plugins", "reports", "settings"];
  if (tabParam && validTabs.includes(tabParam as NavTab)) {
    store.mutate((draft) => {
      draft.activeTab = tabParam as NavTab;
    });
  }
  if (themeParam === "light" || themeParam === "dark" || themeParam === "system") {
    store.mutate((draft) => {
      draft.settings.theme = themeParam;
    });
  }
  if (simRunParam === "ok" || simRunParam === "fail" || simRunParam === "running") {
    store.mutate((draft) => {
      draft.appRun =
        simRunParam === "fail"
          ? {
              phase: "failed",
              profileName: "LayerBench v0.4.1",
              executablePath: "C:\\Games\\LayerBench\\LayerBench.exe",
              workingDir: "C:\\Games\\LayerBench",
              safeMode: false,
              pid: null,
              exitCode: 1,
              durationMs: 1420,
              error: "Process exited with code 1. Check the stderr lines below.",
              logs: [
                { stream: "system", line: "Launching LayerBench v0.4.1 (Standard)..." },
                { stream: "stdout", line: "[al-run] Starting C:\\Games\\LayerBench\\LayerBench.exe" },
                { stream: "stdout", line: "[al-run] Working directory: C:\\Games\\LayerBench" },
                { stream: "stdout", line: "[vulkan] Initialized Intel Arc B580 (Vulkan 1.4.364)" },
                { stream: "stderr", line: "[loader] Failed to load sibling library: d3dcompiler_47.dll" },
                { stream: "stderr", line: "[al-run] Guest process exited unexpectedly (code 1)" },
              ],
              truncatedCount: 0,
            }
          : simRunParam === "running"
            ? {
                phase: "running",
                profileName: "LayerBench v0.4.1",
                executablePath: "C:\\Games\\LayerBench\\LayerBench.exe",
                workingDir: "C:\\Games\\LayerBench",
                safeMode: false,
                pid: 48120,
                exitCode: null,
                durationMs: null,
                error: null,
                logs: [
                  { stream: "system", line: "Launching LayerBench v0.4.1 (Standard)..." },
                  { stream: "stdout", line: "[al-run] Starting C:\\Games\\LayerBench\\LayerBench.exe" },
                  { stream: "stdout", line: "[al-run] Working directory: C:\\Games\\LayerBench" },
                  { stream: "stdout", line: "[vulkan] Initialized Intel Arc B580 (Vulkan 1.4.364)" },
                  { stream: "stdout", line: "[audio] WASAPI 48000 Hz stereo stream ready" },
                  { stream: "stdout", line: "[runtime] Swapchain created: 1920x1080 BGRA8 (mailbox)" },
                  { stream: "stderr", line: "[compat] Warning: optional telemetry hook skipped" },
                  { stream: "stdout", line: "[runtime] Frame 180 rendered (60.0 FPS)" },
                ],
                truncatedCount: 0,
              }
            : {
                phase: "exited",
                profileName: "LayerBench v0.4.1",
                executablePath: "C:\\Games\\LayerBench\\LayerBench.exe",
                workingDir: "C:\\Games\\LayerBench",
                safeMode: false,
                pid: null,
                exitCode: 0,
                durationMs: 2840,
                error: null,
                logs: [
                  { stream: "system", line: "Launching LayerBench v0.4.1 (Standard)..." },
                  { stream: "stdout", line: "[al-run] Starting C:\\Games\\LayerBench\\LayerBench.exe" },
                  { stream: "stdout", line: "[al-run] Working directory: C:\\Games\\LayerBench" },
                  { stream: "stdout", line: "[vulkan] Initialized Intel Arc B580 (Vulkan 1.4.364)" },
                  { stream: "stdout", line: "[audio] WASAPI 48000 Hz stereo stream ready" },
                  { stream: "stdout", line: "[runtime] Swapchain created: 1920x1080 BGRA8 (mailbox)" },
                  { stream: "stderr", line: "[compat] Warning: optional telemetry hook skipped" },
                  { stream: "stdout", line: "[runtime] Closed cleanly (102/102 checks passed)" },
                ],
                truncatedCount: 0,
              };
    });
  }

  if (presetParam === "standard" || presetParam === "heavy" || presetParam === "extreme") {
    store.mutate((draft) => {
      draft.benchmarkPreset = presetParam as BenchmarkPreset;
    });
  }

  if (simBundleParam === "1") {
    store.mutate((draft) => {
      const excluded = new Set(
        unselectParam
          ? unselectParam
              .split(",")
              .map((s) => s.trim())
              .filter(Boolean)
          : []
      );
      const includedFiles = [
        "compat-report.txt",
        "gpu-soak.json",
        "hardware-report.md",
        "layerbench-report.json",
        "layerbench_frame.png",
      ].filter((name) => !excluded.has(name));
      draft.lastBundle = {
        fileName: "anotherlayer-reports-20261219-233700.zip",
        fullPath: "reports/anotherlayer-reports-20261219-233700.zip",
        fileCount: includedFiles.length,
        sizeBytes: 1_940_000,
        sizeLabel: "1.9 MB",
        includedFiles,
      };
    });
  }

  if (
    simTestParam === "soak_running" ||
    simTestParam === "quick_done" ||
    simTestParam === "bench_done"
  ) {
    store.mutate((draft) => {
      draft.testRun =
        simTestParam === "soak_running"
          ? {
              phase: "running",
              kind: "soak",
              preset: draft.benchmarkPreset,
              progress: 24,
              total: 102,
              summaryTitle: "30-Min Memory Soak in progress",
              summaryDetail: "Starting...",
              logs: [
                "Starting 30-Min Memory Soak...",
                "Samples update every 60 seconds ([M00/30] through [M30/30]). Quiet pauses between ticks are normal.",
                "[M00/30] Baseline VRAM 412 MiB / 12288 MiB",
                "[M01/30] Sample VRAM 414 MiB (+2 MiB)",
              ],
              lastReportFile: null,
            }
          : simTestParam === "bench_done"
            ? (() => {
                const presetMeta = getBenchmarkPresetMeta(draft.benchmarkPreset);
                return {
                  phase: "done" as const,
                  kind: "benchmark" as const,
                  preset: draft.benchmarkPreset,
                  progress: 102,
                  total: 102,
                  summaryTitle: `Benchmark completed (${presetMeta.label})`,
                  summaryDetail: `${presetMeta.label} preset finished. Saved ${presetMeta.reportFile} and ${presetMeta.screenshotFile} in reports/.`,
                  logs: [],
                  lastReportFile: presetMeta.reportFile,
                };
              })()
            : {
                phase: "done",
                kind: "quick",
                preset: draft.benchmarkPreset,
                progress: 102,
                total: 102,
                summaryTitle: "Quick Check passed",
                summaryDetail:
                  "All checks passed. Saved hardware-report.md and any capture files in C:\\Users\\Example\\AppData\\Local\\AnotherLayer\\reports.",
                logs: [],
                lastReportFile: "hardware-report.md",
              };
    });
  }

  if (
    channelParam === "auto" ||
    channelParam === "stable" ||
    channelParam === "beta" ||
    channelParam === "alpha"
  ) {
    store.mutate((draft) => {
      draft.settings.releaseChannel = channelParam;
    });
  }
  if (simUpdatesParam === "1" || simUpdatesParam === "available" || simUpdatesParam === "coming_soon") {
    const reqChannel = store.get().settings.releaseChannel;
    void api.checkForUpdates(reqChannel).then((res) => {
      store.update({ updateCheck: res });
    });
  }

  store.subscribe(renderApp);
  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
    if (store.get().settings.theme === "system") {
      renderApp();
    }
  });

  renderApp();

  try {
    const [hardware, tools, savedSettings, plugins, reports, profiles] = await Promise.all([
      api.getHardwareStatus(),
      api.detectInstalledTools(),
      api.loadSettings(),
      api.listPlugins(),
      api.listReports(),
      api.loadProfiles(),
    ]);

    store.mutate((draft) => {
      draft.hardware = hardware;
      draft.tools = tools;
      if (savedSettings) {
        draft.settings = {
          ...draft.settings,
          ...savedSettings,
          theme:
            themeParam === "light" || themeParam === "dark" || themeParam === "system"
              ? themeParam
              : savedSettings.theme,
        };
      }
      draft.plugins = plugins;
      const synced = syncReportSelection(
        draft.reports,
        reports,
        draft.selectedReportFiles,
        draft.reportSelectionInitialized
      );
      if (unselectParam) {
        for (const name of unselectParam.split(",").map((s) => s.trim()).filter(Boolean)) {
          synced.selectedReportFiles.delete(name);
        }
      }
      draft.reports = reports;
      draft.selectedReportFiles = synced.selectedReportFiles;
      draft.reportSelectionInitialized = synced.reportSelectionInitialized;
      if (profiles.length > 0) {
        draft.profiles = profiles;
        draft.selectedProfileId = profiles[0].id;
      }
    });
  } catch (err) {
    store.showToast(`Initialization note: ${String(err)}`);
  }

  try {
    const catalog = await api.fetchRemoteCatalog();
    store.update({
      catalog,
      officialPlugins: catalog.officialPlugins,
    });
    const updateCheck = await api.checkForUpdates(store.get().settings.releaseChannel);
    store.update({ updateCheck });

    if (isTauri()) {
      const snap = store.get();
      if (
        snap.settings.autoUpdateCore &&
        updateCheck.catalogSource === "live" &&
        !updateCheck.coreUpToDate &&
        snap.hardware.alRunAvailable &&
        snap.testRun.phase !== "running" &&
        snap.appRun.phase !== "running" &&
        snap.installState.activeTool === null
      ) {
        void startCoreInstall({
          auto: true,
          targetVersionLabel: updateCheck.coreLatestVersion,
        });
      }
    }
  } catch {
    // Offline fallback remains active automatically.
  }
}

void bootstrap();
