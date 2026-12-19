import { api, LAUNCHER_VERSION } from "../api";
import { hasDismissedBanners, resetDismissedBanners } from "../components/banners";
import {
  locateAlRunAndRefresh,
  locateLayerBenchAndRefresh,
  startCoreInstall,
  startLauncherUpdate,
  startLayerBenchInstall,
} from "../components/install";
import { iconSvg } from "../icons";
import { store } from "../state";
import type {
  LauncherSettings,
  ReleaseChannel,
  RemoteCatalog,
  ThemePreference,
  UpdateCheckResult,
} from "../types";
import { esc } from "../utils/html";
import { formatCoreBadge, getCoreVersion } from "../utils/version";

function channelTitle(ch: string): string {
  switch (ch) {
    case "stable":
      return "Stable";
    case "beta":
      return "Beta";
    default:
      return "Alpha";
  }
}

function getChannelAvailability(
  catalog: RemoteCatalog,
  updateCheck: UpdateCheckResult | null
): { stable: boolean; beta: boolean; alpha: boolean; defaultChannel: string } {
  if (updateCheck) {
    return {
      stable: updateCheck.channelAvailability.stable,
      beta: updateCheck.channelAvailability.beta,
      alpha: updateCheck.channelAvailability.alpha,
      defaultChannel: updateCheck.defaultChannel,
    };
  }
  return {
    stable: Boolean(catalog.channels?.stable),
    beta: Boolean(catalog.channels?.beta),
    alpha: true,
    defaultChannel: catalog.defaultChannel || "alpha",
  };
}

function describeChannel(
  selected: ReleaseChannel,
  availability: { stable: boolean; beta: boolean; alpha: boolean; defaultChannel: string },
  updateCheck: UpdateCheckResult | null
): { comingSoon: boolean; text: string } {
  if (updateCheck?.channelComingSoon && updateCheck.channelNotice) {
    return { comingSoon: true, text: updateCheck.channelNotice };
  }
  if (selected === "auto") {
    const active = channelTitle(updateCheck?.effectiveChannel || availability.defaultChannel);
    return {
      comingSoon: false,
      text: `Follows the recommended channel (currently ${active}).`,
    };
  }
  if (selected === "stable") {
    if (!availability.stable) {
      return {
        comingSoon: true,
        text: "Stable is coming soon. Alpha is currently active during public testing.",
      };
    }
    return { comingSoon: false, text: "Receives verified stable releases only." };
  }
  if (selected === "beta") {
    if (!availability.beta) {
      return {
        comingSoon: true,
        text: "Beta is coming soon. Alpha is currently active during public testing.",
      };
    }
    return { comingSoon: false, text: "Receives early beta releases ahead of stable." };
  }
  return {
    comingSoon: false,
    text: "Public testing builds with the latest features.",
  };
}

export function renderSettingsPage(): string {
  const {
    settings,
    updateCheck,
    autoUpdateNote,
    launcherUpdateNote,
    hardware,
    tools,
    catalog,
    installState,
  } = store.get();
  const dismissedAny = hasDismissedBanners();
  const alBusy = installState.activeTool === "anotherlayer";
  const lbBusy = installState.activeTool === "layerbench";
  const launcherBusy = installState.activeTool === "launcher";
  const anyBusy = installState.activeTool !== null;
  const lbVersion = catalog.latest.layerbench.version || "0.4.1";

  const availability = getChannelAvailability(catalog, updateCheck);
  const channelDesc = describeChannel(settings.releaseChannel, availability, updateCheck);

  return `
    <div class="page-inner settings-compact">
      <div class="page-header" style="margin-bottom: 14px;">
        <div class="page-header-copy">
          <h1>Settings</h1>
        </div>
        <span class="eyebrow">${esc(formatCoreBadge(catalog))}</span>
      </div>

      <h2 class="section-title" style="margin-top: 8px;">Appearance</h2>
      <div class="panel">
        <div class="row">
          ${iconSvg("light")}
          <div class="row-copy">
            <b>Theme</b>
          </div>
          <select id="setting-theme" aria-label="Theme">
            <option value="system" ${settings.theme === "system" ? "selected" : ""}>System</option>
            <option value="light" ${settings.theme === "light" ? "selected" : ""}>Light</option>
            <option value="dark" ${settings.theme === "dark" ? "selected" : ""}>Dark</option>
          </select>
        </div>
        <div class="row">
          ${iconSvg("settings")}
          <div class="row-copy">
            <b>Language</b>
          </div>
          <select id="setting-language" aria-label="Language">
            <option value="English" selected>English</option>
          </select>
        </div>
      </div>

      <h2 class="section-title">Updates</h2>
      <div class="panel">
        <div class="row">
          ${iconSvg("refresh")}
          <div class="row-copy">
            <div class="flex" style="gap: 8px;">
              <b>Release channel</b>
              ${channelDesc.comingSoon ? `<span class="badge badge-warn">Coming soon</span>` : ""}
            </div>
            <p>${esc(channelDesc.text)}</p>
          </div>
          <select id="setting-release-channel" aria-label="Release channel">
            <option value="auto" ${settings.releaseChannel === "auto" ? "selected" : ""}>Auto (Recommended)</option>
            <option value="stable" ${settings.releaseChannel === "stable" ? "selected" : ""}>${availability.stable ? "Stable" : "Stable (Coming soon)"}</option>
            <option value="beta" ${settings.releaseChannel === "beta" ? "selected" : ""}>${availability.beta ? "Beta" : "Beta (Coming soon)"}</option>
            <option value="alpha" ${settings.releaseChannel === "alpha" ? "selected" : ""}>Alpha</option>
          </select>
        </div>
        <div class="row">
          ${iconSvg("shield")}
          <div class="row-copy">
            <b>Auto-update AnotherLayer Core</b>
            <p>Automatically installs verified Core updates on startup when no test or app is running.</p>
          </div>
          <input
            type="checkbox"
            role="switch"
            id="setting-auto-update-core"
            aria-label="Auto-update AnotherLayer Core"
            ${settings.autoUpdateCore ? "checked" : ""}
          />
        </div>
        <div class="row row-wrap">
          ${iconSvg("cube")}
          <div class="row-copy">
            <b>AnotherLayer core · ${esc(getCoreVersion(catalog))}</b>
            <p>Launcher v${LAUNCHER_VERSION} · All updates are SHA-256 verified before running.</p>
          </div>
          <button type="button" data-action="check-updates" ${anyBusy ? "disabled" : ""}>Check for updates</button>
        </div>
        ${
          autoUpdateNote
            ? `
            <div class="row update-note-row">
              ${iconSvg("check")}
              <div class="row-copy">
                <b>${esc(autoUpdateNote)}</b>
              </div>
              <span class="badge badge-ok">Verified</span>
            </div>
          `
            : ""
        }
        ${
          launcherUpdateNote
            ? `
            <div class="row update-note-row">
              ${iconSvg("check")}
              <div class="row-copy">
                <b>${esc(launcherUpdateNote)}</b>
              </div>
              <span class="badge badge-ok">Verified</span>
            </div>
          `
            : ""
        }
        ${
          updateCheck
            ? `
            <div class="row row-wrap update-status-row">
              ${iconSvg(updateCheck.upToDate ? "check" : "alert")}
              <div class="row-copy">
                <div class="flex" style="gap: 8px; flex-wrap: wrap;">
                  <b>${updateCheck.upToDate ? "You are up to date" : `Update available: ${esc(updateCheck.latestLabel)}`}</b>
                  <span class="badge ${updateCheck.upToDate ? "badge-ok" : "badge-warn"}">
                    ${updateCheck.catalogSource === "live" ? "Live check" : "Offline cache"}
                  </span>
                </div>
                <p>${esc(updateCheck.note)}</p>
                ${
                  launcherBusy || alBusy || lbBusy
                    ? `<progress class="inline-progress" max="100" value="${installState.percent}"></progress>
                       <p>${esc(installState.message)}</p>`
                    : ""
                }
                ${
                  !updateCheck.launcherUpToDate ||
                  !updateCheck.coreUpToDate ||
                  !updateCheck.layerbenchUpToDate
                    ? `
                    <div class="update-actions">
                      ${
                        !updateCheck.launcherUpToDate
                          ? `<button type="button" class="btn-sm btn-primary" data-action="update-launcher" ${anyBusy ? "disabled" : ""}>
                              ${launcherBusy ? `Updating Launcher (${installState.percent}%)` : `Update Launcher to v${esc(updateCheck.launcherLatestVersion)}`}
                            </button>`
                          : ""
                      }
                      ${
                        !updateCheck.coreUpToDate
                          ? `<button type="button" class="btn-sm ${updateCheck.launcherUpToDate ? "btn-primary" : ""}" data-action="update-core" ${anyBusy ? "disabled" : ""}>
                              ${alBusy ? `Updating Core (${installState.percent}%)` : `Update Core to ${esc(updateCheck.coreLatestVersion)}`}
                            </button>`
                          : ""
                      }
                      ${
                        !updateCheck.layerbenchUpToDate
                          ? `<button type="button" class="btn-sm" data-action="update-layerbench" ${anyBusy ? "disabled" : ""}>
                              ${lbBusy ? `Updating LayerBench (${installState.percent}%)` : `Update LayerBench to v${esc(updateCheck.layerbenchLatestVersion)}`}
                            </button>`
                          : ""
                      }
                    </div>
                  `
                    : ""
                }
                <div class="update-links">
                  <span class="update-version-item">
                    Launcher: <b>v${esc(updateCheck.launcherLatestVersion)}</b>
                    <a href="${esc(updateCheck.launcherReleaseUrl)}" data-external-link="${esc(updateCheck.launcherReleaseUrl)}">Releases ${iconSvg("external")}</a>
                  </span>
                  <span class="update-version-item">
                    Core: <b>${esc(updateCheck.coreLatestVersion)}</b>
                    <a href="${esc(updateCheck.coreReleaseUrl)}" data-external-link="${esc(updateCheck.coreReleaseUrl)}">Releases ${iconSvg("external")}</a>
                  </span>
                  <span class="update-version-item">
                    LayerBench: <b>v${esc(updateCheck.layerbenchLatestVersion)}</b>
                    <a href="${esc(updateCheck.layerbenchReleaseUrl)}" data-external-link="${esc(updateCheck.layerbenchReleaseUrl)}">Releases ${iconSvg("external")}</a>
                  </span>
                </div>
              </div>
            </div>
          `
            : ""
        }
        ${
          dismissedAny
            ? `
            <div class="row">
              ${iconSvg("info")}
              <div class="row-copy">
                <b>Announcements</b>
                <p>Some announcement banners are currently hidden.</p>
              </div>
              <button type="button" class="btn-link" data-action="reset-banners">Reset dismissed banners</button>
            </div>
          `
            : ""
        }
      </div>

      <h2 class="section-title">Core tools & paths</h2>
      <div class="panel">
        <div class="row row-wrap">
          ${iconSvg("run")}
          <div class="row-copy">
            <div class="flex" style="gap: 8px;">
              <b>AnotherLayer core (al-run)</b>
              <span class="badge ${hardware.alRunAvailable ? "badge-ok" : "badge-muted"}">
                ${hardware.alRunAvailable ? "Installed" : "Not installed"}
              </span>
            </div>
            <p class="mono-file">${esc(tools?.alRunPath || settings.alRunPath || "al-run")}</p>
            ${
              alBusy
                ? `<progress class="inline-progress" max="100" value="${installState.percent}"></progress>
                   <p>${esc(installState.message)}</p>`
                : ""
            }
          </div>
          <div class="flex">
            <button type="button" class="btn-sm btn-primary" data-action="settings-install-core" ${anyBusy ? "disabled" : ""}>
              ${alBusy ? `Installing (${installState.percent}%)` : hardware.alRunAvailable ? "Update / Reinstall" : "Install Latest"}
            </button>
            <button type="button" class="btn-sm" data-action="settings-locate-core" ${alBusy ? "disabled" : ""}>
              Locate...
            </button>
          </div>
        </div>
        <div class="row row-wrap">
          ${iconSvg("cube")}
          <div class="row-copy">
            <div class="flex" style="gap: 8px;">
              <b>LayerBench v${esc(lbVersion)}</b>
              <span class="badge ${hardware.layerBenchFound ? "badge-ok" : "badge-muted"}">
                ${hardware.layerBenchFound ? "Installed" : "Not installed"}
              </span>
            </div>
            <p class="mono-file">${esc(tools?.layerBenchPath || settings.layerBenchPath || "Not set")}</p>
            ${
              lbBusy
                ? `<progress class="inline-progress" max="100" value="${installState.percent}"></progress>
                   <p>${esc(installState.message)}</p>`
                : ""
            }
          </div>
          <div class="flex">
            <button type="button" class="btn-sm btn-primary" data-action="settings-install-layerbench" ${anyBusy ? "disabled" : ""}>
              ${lbBusy ? `Installing (${installState.percent}%)` : hardware.layerBenchFound ? "Update / Reinstall" : `Install v${esc(lbVersion)}`}
            </button>
            <button type="button" class="btn-sm" data-action="settings-locate-layerbench" ${lbBusy ? "disabled" : ""}>
              Locate...
            </button>
          </div>
        </div>
        <div class="row">
          ${iconSvg("run")}
          <div class="row-copy">
            <b>al-run binary path</b>
          </div>
          <input
            id="setting-al-run"
            type="text"
            aria-label="al-run binary path"
            value="${esc(settings.alRunPath)}"
            style="width: min(360px, 42vw);"
          />
        </div>
        <div class="row">
          ${iconSvg("folder")}
          <div class="row-copy">
            <b>reports/ folder</b>
          </div>
          <input
            id="setting-reports-dir"
            type="text"
            aria-label="reports folder"
            value="${esc(settings.reportsDir)}"
            style="width: min(360px, 42vw);"
          />
        </div>
        <div class="row">
          ${iconSvg("folder")}
          <div class="row-copy">
            <b>plugins/ folder</b>
          </div>
          <input
            id="setting-plugins-dir"
            type="text"
            aria-label="plugins folder"
            value="${esc(settings.pluginsDir)}"
            style="width: min(360px, 42vw);"
          />
        </div>
      </div>

      <h2 class="section-title">Plugins</h2>
      <div class="panel">
        <div class="row">
          ${iconSvg("shield")}
          <div class="row-copy">
            <b>Always open in Safe Mode</b>
            <p>Disable all installed plugins when launching apps.</p>
          </div>
          <input
            type="checkbox"
            role="switch"
            id="setting-safe-mode"
            aria-label="Always open in Safe Mode"
            ${settings.alwaysSafeMode ? "checked" : ""}
          />
        </div>
      </div>

      <h2 class="section-title">Privacy</h2>
      <div class="panel">
        <div class="row">
          ${iconSvg("chip")}
          <div class="row-copy">
            <b>Share anonymous usage stats</b>
            <p>Sends only GPU vendor, OS, and AnotherLayer version once per session once enabled in Beta. Never sends app names, file paths, or usernames. Off by default and inactive in alpha.</p>
          </div>
          <input
            type="checkbox"
            role="switch"
            id="setting-share-stats"
            aria-label="Share anonymous usage stats"
            ${settings.shareAnonymousStats ? "checked" : ""}
          />
        </div>
      </div>
    </div>
  `;
}

function updateSettings(patch: Partial<LauncherSettings>): void {
  const next = { ...store.get().settings, ...patch };
  store.update({ settings: next });
  void api.saveSettings(next);
}

export function bindSettingsEvents(root: HTMLElement): void {
  root.querySelector<HTMLSelectElement>("#setting-theme")?.addEventListener("change", (e) => {
    const theme = (e.target as HTMLSelectElement).value as ThemePreference;
    updateSettings({ theme });
  });

  root
    .querySelector<HTMLSelectElement>("#setting-release-channel")
    ?.addEventListener("change", async (e) => {
      const releaseChannel = (e.target as HTMLSelectElement).value as ReleaseChannel;
      const next = { ...store.get().settings, releaseChannel };
      store.update({ settings: next, launcherUpdateNote: null });
      await api.saveSettings(next);
      try {
        const result = await api.checkForUpdates(releaseChannel);
        store.update({ updateCheck: result });
      } catch (err) {
        store.showToast(`Update check failed: ${String(err)}`);
      }
    });

  root
    .querySelector<HTMLInputElement>("#setting-auto-update-core")
    ?.addEventListener("change", (e) => {
      updateSettings({ autoUpdateCore: (e.target as HTMLInputElement).checked });
    });

  root.querySelector('[data-action="check-updates"]')?.addEventListener("click", async () => {
    try {
      const result = await api.checkForUpdates(store.get().settings.releaseChannel);
      store.update({ updateCheck: result });
    } catch (err) {
      store.showToast(`Update check failed: ${String(err)}`);
    }
  });

  root.querySelector('[data-action="update-launcher"]')?.addEventListener("click", () => {
    void startLauncherUpdate();
  });

  root.querySelector('[data-action="update-core"]')?.addEventListener("click", () => {
    const targetLabel = store.get().updateCheck?.coreLatestVersion;
    void startCoreInstall({ targetVersionLabel: targetLabel });
  });

  root.querySelector('[data-action="update-layerbench"]')?.addEventListener("click", () => {
    void startLayerBenchInstall();
  });

  root.querySelector('[data-action="reset-banners"]')?.addEventListener("click", () => {
    resetDismissedBanners();
    store.showToast("Dismissed banners restored");
  });

  root.querySelector('[data-action="settings-install-core"]')?.addEventListener("click", () => {
    void startCoreInstall();
  });

  root.querySelector('[data-action="settings-locate-core"]')?.addEventListener("click", () => {
    void locateAlRunAndRefresh();
  });

  root.querySelector('[data-action="settings-install-layerbench"]')?.addEventListener("click", () => {
    void startLayerBenchInstall();
  });

  root.querySelector('[data-action="settings-locate-layerbench"]')?.addEventListener("click", () => {
    void locateLayerBenchAndRefresh();
  });

  root.querySelector<HTMLInputElement>("#setting-al-run")?.addEventListener("input", (e) => {
    updateSettings({ alRunPath: (e.target as HTMLInputElement).value });
  });

  const reportsDir = root.querySelector<HTMLInputElement>("#setting-reports-dir");
  reportsDir?.addEventListener("input", (e) => {
    // Keep focus while typing and discard entries from the previous directory.
    const settings = { ...store.get().settings, reportsDir: (e.target as HTMLInputElement).value };
    store.setQuiet({ settings, reports: [] });
  });
  reportsDir?.addEventListener("change", async () => {
    const settings = store.get().settings;
    try {
      await api.saveSettings(settings);
      const reports = await api.listReports();
      if (store.get().settings.reportsDir !== settings.reportsDir) return;
      if (store.get().activeTab === "settings") store.setQuiet({ reports });
      else store.update({ reports });
    } catch (err) {
      store.showToast(`Cannot update the reports folder: ${String(err)}`);
    }
  });

  root.querySelector<HTMLInputElement>("#setting-plugins-dir")?.addEventListener("input", (e) => {
    updateSettings({ pluginsDir: (e.target as HTMLInputElement).value });
  });

  root.querySelector<HTMLInputElement>("#setting-safe-mode")?.addEventListener("change", (e) => {
    updateSettings({ alwaysSafeMode: (e.target as HTMLInputElement).checked });
  });

  root.querySelector<HTMLInputElement>("#setting-share-stats")?.addEventListener("change", (e) => {
    updateSettings({ shareAnonymousStats: (e.target as HTMLInputElement).checked });
  });
}
