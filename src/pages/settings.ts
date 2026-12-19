import { api, LAUNCHER_VERSION } from "../api";
import { hasDismissedBanners, resetDismissedBanners } from "../components/banners";
import {
  locateAlRunAndRefresh,
  locateLayerBenchAndRefresh,
  startCoreInstall,
  startLayerBenchInstall,
} from "../components/install";
import { iconSvg } from "../icons";
import { store } from "../state";
import type { LauncherSettings, ThemePreference } from "../types";
import { esc } from "../utils/html";
import { formatCoreBadge, getCoreVersion } from "../utils/version";

export function renderSettingsPage(): string {
  const { settings, updateCheck, hardware, tools, catalog, installState } = store.get();
  const dismissedAny = hasDismissedBanners();
  const alBusy = installState.activeTool === "anotherlayer";
  const lbBusy = installState.activeTool === "layerbench";
  const anyBusy = installState.activeTool !== null;
  const lbVersion = catalog.latest.layerbench.version || "0.4.1";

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
          ${iconSvg("cube")}
          <div class="row-copy">
            <b>AnotherLayer core · ${esc(getCoreVersion(catalog))}</b>
            <p>Launcher v${LAUNCHER_VERSION} · Updates require your approval and SHA-256 verification. Never silent.</p>
          </div>
          <button type="button" data-action="check-updates">Check for updates</button>
        </div>
        ${
          updateCheck
            ? `
            <div class="row">
              ${iconSvg(updateCheck.upToDate ? "check" : "alert")}
              <div class="row-copy">
                <b>${updateCheck.upToDate ? "You are up to date" : `Update available: ${esc(updateCheck.latestLabel)}`}</b>
                <p>${esc(updateCheck.note)}</p>
                <div class="update-links">
                  <span class="update-version-item">
                    Launcher: <b>v${esc(updateCheck.launcherLatestVersion)}</b>
                    <a href="${esc(updateCheck.launcherReleaseUrl)}" data-external-link="${esc(updateCheck.launcherReleaseUrl)}">Releases ${iconSvg("external")}</a>
                  </span>
                  <span class="update-version-item">
                    Core: <b>${esc(updateCheck.coreLatestVersion)}</b>
                    <a href="${esc(updateCheck.coreReleaseUrl)}" data-external-link="${esc(updateCheck.coreReleaseUrl)}">Releases ${iconSvg("external")}</a>
                  </span>
                </div>
              </div>
              <span class="badge ${updateCheck.upToDate ? "badge-ok" : "badge-warn"}">
                ${updateCheck.catalogSource === "live" ? "Live check" : "Offline cache"}
              </span>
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

  root.querySelector('[data-action="check-updates"]')?.addEventListener("click", async () => {
    try {
      const result = await api.checkForUpdates();
      store.update({ updateCheck: result });
    } catch (err) {
      store.showToast(`Update check failed: ${String(err)}`);
    }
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
