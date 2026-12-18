import { api } from "../api";
import { iconSvg } from "../icons";
import { store } from "../state";
import type { LauncherSettings, ThemePreference } from "../types";
import { esc } from "../utils/html";

export function renderSettingsPage(): string {
  const { settings, updateCheck } = store.get();

  return `
    <div class="page-inner settings-compact">
      <div class="page-header" style="margin-bottom: 10px;">
        <div class="page-header-copy">
          <h1>Settings</h1>
        </div>
        <span class="eyebrow">Public Alpha · Build 2</span>
      </div>

      <h2 class="section-title" style="margin-top: 4px;">Appearance</h2>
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
            <b>AnotherLayer core · Build 2</b>
            <p>Updates require your approval and SHA-256 verification. Never silent.</p>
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
              </div>
              ${
                updateCheck.upToDate
                  ? `<span class="badge badge-ok">${esc(updateCheck.currentLabel)}</span>`
                  : `<a class="button-link btn-sm btn-primary" href="${esc(updateCheck.releaseUrl)}" data-external-link="${esc(updateCheck.releaseUrl)}">Open GitHub Release</a>`
              }
            </div>
          `
            : ""
        }
      </div>

      <h2 class="section-title">Core paths</h2>
      <div class="panel">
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
            style="width: 260px;"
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
            style="width: 260px;"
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
            style="width: 260px;"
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

  root.querySelector<HTMLInputElement>("#setting-al-run")?.addEventListener("input", (e) => {
    updateSettings({ alRunPath: (e.target as HTMLInputElement).value });
  });

  root.querySelector<HTMLInputElement>("#setting-reports-dir")?.addEventListener("input", (e) => {
    updateSettings({ reportsDir: (e.target as HTMLInputElement).value });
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
