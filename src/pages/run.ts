import { api } from "../api";
import { openModal } from "../components/modal";
import { iconSvg } from "../icons";
import { store } from "../state";
import type { AppProfile } from "../types";
import { esc } from "../utils/html";

export function renderRunPage(): string {
  const { profiles, selectedProfileId, plugins, settings } = store.get();
  const profile = profiles.find((p) => p.id === selectedProfileId) ?? profiles[0];
  const enabledPluginCount = settings.alwaysSafeMode
    ? 0
    : plugins.filter((p) => p.enabled).length;

  return `
    <div class="page-inner">
      <div class="page-header">
        <div class="page-header-copy">
          <h1>Run App</h1>
        </div>
        <span class="eyebrow">Public Alpha · Build 2</span>
      </div>

      <div class="stack">
        <div class="notice">
          ${iconSvg("alert")}
          <span>Public Alpha: custom Windows apps are experimental and most are not supported yet.</span>
        </div>

        <div class="tinted-bar">
          <b style="white-space: nowrap;">App profile</b>
          <select id="profile-select" class="grow" aria-label="Saved app profiles">
            ${profiles
              .map(
                (p) =>
                  `<option value="${esc(p.id)}" ${p.id === profile.id ? "selected" : ""}>${esc(p.name)}</option>`
              )
              .join("")}
          </select>
          <button type="button" data-action="browse-exe">
            ${iconSvg("folder")}
            <span>Browse...</span>
          </button>
        </div>

        <div class="panel">
          <div class="row">
            <div class="row-copy">
              <b>Executable path</b>
              <p class="mono-file">${esc(profile.executablePath || "No file selected")}</p>
            </div>
          </div>
          <div class="row">
            <div class="row-copy">
              <b>Memory target</b>
            </div>
            <select id="memory-target" aria-label="Memory target">
              <option value="auto80" ${profile.memoryTarget === "auto80" ? "selected" : ""}>Auto 80%</option>
              <option value="off" ${profile.memoryTarget === "off" ? "selected" : ""}>Off</option>
            </select>
          </div>
          <div class="row">
            <div class="row-copy">
              <b>Extra arguments</b>
            </div>
            <input
              id="extra-args"
              type="text"
              aria-label="Extra arguments"
              placeholder="Optional"
              value="${esc(profile.extraArgs)}"
              style="width: 240px;"
            />
          </div>
          <div class="row">
            <div class="row-copy">
              <b>Profile plugins</b>
            </div>
            <button type="button" class="btn-link" data-action="goto-plugins">
              <span>${
                settings.alwaysSafeMode
                  ? "0 enabled (Safe Mode)"
                  : `${enabledPluginCount} enabled`
              } &rsaquo;</span>
            </button>
          </div>
        </div>

        <details class="advanced-details">
          <summary>Advanced</summary>
          <div class="panel">
            <div class="row">
              <div class="row-copy">
                <b>Headless mode</b>
                <p>Run without opening a desktop presentation window.</p>
              </div>
              <input
                type="checkbox"
                role="switch"
                id="adv-headless"
                aria-label="Headless mode"
                ${profile.headless ? "checked" : ""}
              />
            </div>
            <div class="row">
              <div class="row-copy">
                <b>Linux Wayland pointer lock</b>
                <p>Enable relative pointer capture when running under Wayland.</p>
              </div>
              <input
                type="checkbox"
                role="switch"
                id="adv-wayland"
                aria-label="Linux Wayland pointer lock"
                ${profile.waylandPointerLock ? "checked" : ""}
              />
            </div>
            <div class="row">
              <div class="row-copy">
                <b>Strict plugin SHA-256 mode</b>
                <p>Require every enabled plugin manifest to pass SHA-256 verification.</p>
              </div>
              <input
                type="checkbox"
                role="switch"
                id="adv-strict-sha"
                aria-label="Strict plugin SHA-256 mode"
                ${profile.strictPluginSha256 ? "checked" : ""}
              />
            </div>
            <div class="row">
              <div class="row-copy">
                <b>Custom cache folder</b>
              </div>
              <input
                id="adv-cache-dir"
                type="text"
                aria-label="Custom cache folder"
                placeholder="Default folder"
                value="${esc(profile.customCacheDir)}"
                style="width: 240px;"
              />
            </div>
          </div>
        </details>

        <div class="actions-row">
          <button type="button" data-action="launch-safe">
            ${iconSvg("shield")}
            <span>Launch in Safe Mode (plugins off)</span>
          </button>
          <button type="button" class="btn-primary" data-action="launch-normal">
            ${iconSvg("run")}
            <span>Launch</span>
          </button>
        </div>
      </div>
    </div>
  `;
}

function updateActiveProfile(patch: Partial<AppProfile>): void {
  const { profiles, selectedProfileId } = store.get();
  const next = profiles.map((p) => (p.id === selectedProfileId ? { ...p, ...patch } : p));
  store.update({ profiles: next });
  void api.saveProfiles(next);
}

export function bindRunEvents(root: HTMLElement): void {
  root.querySelector<HTMLSelectElement>("#profile-select")?.addEventListener("change", (e) => {
    const id = (e.target as HTMLSelectElement).value;
    store.update({ selectedProfileId: id });
  });

  root.querySelector('[data-action="browse-exe"]')?.addEventListener("click", async () => {
    const path = await api.browseExecutable();
    if (!path) {
      store.showToast("No executable selected");
      return;
    }
    const baseName = path.split(/[\\/]/).pop() || path;
    const id = `app-${Date.now()}`;
    const newProfile: AppProfile = {
      id,
      name: baseName,
      executablePath: path,
      memoryTarget: "auto80",
      extraArgs: "",
      headless: false,
      waylandPointerLock: false,
      strictPluginSha256: false,
      customCacheDir: "",
    };
    const nextProfiles = [...store.get().profiles, newProfile];
    store.update({ profiles: nextProfiles, selectedProfileId: id });
    await api.saveProfiles(nextProfiles);
  });

  root.querySelector<HTMLSelectElement>("#memory-target")?.addEventListener("change", (e) => {
    const val = (e.target as HTMLSelectElement).value as "auto80" | "off";
    updateActiveProfile({ memoryTarget: val });
  });

  root.querySelector<HTMLInputElement>("#extra-args")?.addEventListener("input", (e) => {
    updateActiveProfile({ extraArgs: (e.target as HTMLInputElement).value });
  });

  root.querySelector<HTMLInputElement>("#adv-headless")?.addEventListener("change", (e) => {
    updateActiveProfile({ headless: (e.target as HTMLInputElement).checked });
  });

  root.querySelector<HTMLInputElement>("#adv-wayland")?.addEventListener("change", (e) => {
    updateActiveProfile({ waylandPointerLock: (e.target as HTMLInputElement).checked });
  });

  root.querySelector<HTMLInputElement>("#adv-strict-sha")?.addEventListener("change", (e) => {
    updateActiveProfile({ strictPluginSha256: (e.target as HTMLInputElement).checked });
  });

  root.querySelector<HTMLInputElement>("#adv-cache-dir")?.addEventListener("input", (e) => {
    updateActiveProfile({ customCacheDir: (e.target as HTMLInputElement).value });
  });

  root.querySelector('[data-action="goto-plugins"]')?.addEventListener("click", () => {
    store.update({ activeTab: "plugins" });
  });

  const handleLaunch = async (safeMode: boolean) => {
    const { profiles, selectedProfileId, settings } = store.get();
    const profile = profiles.find((p) => p.id === selectedProfileId) ?? profiles[0];
    const effectiveSafe = safeMode || settings.alwaysSafeMode;
    try {
      const msg = await api.launchApp(profile, effectiveSafe);
      openModal({
        title: effectiveSafe ? "Safe Mode Launch" : "Launch App",
        body: msg,
      });
    } catch (err) {
      openModal({
        title: "Launch failed",
        body: String(err),
      });
    }
  };

  root.querySelector('[data-action="launch-normal"]')?.addEventListener("click", () => {
    void handleLaunch(false);
  });

  root.querySelector('[data-action="launch-safe"]')?.addEventListener("click", () => {
    void handleLaunch(true);
  });
}
