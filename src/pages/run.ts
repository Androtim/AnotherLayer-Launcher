import { api } from "../api";
import { iconSvg } from "../icons";
import { MAX_APP_RUN_LOGS, store } from "../state";
import type { AppProfile, AppRunLogEntry, AppRunState } from "../types";
import { esc } from "../utils/html";
import { formatCoreBadge } from "../utils/version";

let activeRunUnlisten: (() => void) | null = null;

function isBuiltInLayerBench(profile: AppProfile): boolean {
  return profile.id === "layerbench" && profile.executablePath.trim().toLowerCase() === "layerbench.exe";
}

// Keep the saved placeholder so the backend can resolve it again after an update.
function displayExecutable(profile: AppProfile): string {
  if (!isBuiltInLayerBench(profile)) return profile.executablePath;
  const { tools, hardware } = store.get();
  return tools?.layerBenchPath || hardware.layerBenchPath || profile.executablePath;
}

function formatDuration(ms: number | null): string {
  if (ms === null || Number.isNaN(ms)) return "";
  if (ms < 1000) return `${Math.max(0, Math.round(ms))} ms`;
  return `${(ms / 1000).toFixed(ms < 10000 ? 1 : 0)}s`;
}

function formatLogLineText(entry: AppRunLogEntry): string {
  if (entry.stream === "stderr") return `[stderr] ${entry.line}`;
  return entry.line;
}

function formatStatusBadge(appRun: AppRunState): { label: string; className: string } {
  switch (appRun.phase) {
    case "running":
      return { label: "Running", className: "badge-tag" };
    case "exited":
      return { label: "Exited 0", className: "badge-ok" };
    case "stopped":
      return { label: "Stopped", className: "badge-muted" };
    case "failed":
      return {
        label: appRun.exitCode !== null ? `Failed (code ${appRun.exitCode})` : "Failed",
        className: "badge-danger",
      };
    default:
      return { label: "", className: "badge-muted" };
  }
}

function renderLogLineHtml(entry: AppRunLogEntry): string {
  const cls =
    entry.stream === "stderr"
      ? "log-line log-line-stderr"
      : entry.stream === "system"
        ? "log-line log-line-system"
        : "log-line";
  const prefix = entry.stream === "stderr" ? "[stderr] " : "";
  return `<span class="${cls}">${esc(prefix + entry.line)}</span>`;
}

function renderLaunchOutputCard(appRun: AppRunState): string {
  if (appRun.phase === "idle") {
    return "";
  }

  const badge = formatStatusBadge(appRun);
  const metaParts: string[] = [];
  if (appRun.profileName) metaParts.push(appRun.profileName);
  if (appRun.safeMode) metaParts.push("Safe Mode");
  if (appRun.phase === "running" && appRun.pid !== null) {
    metaParts.push(`PID ${appRun.pid}`);
  } else if (appRun.durationMs !== null) {
    metaParts.push(formatDuration(appRun.durationMs));
  }

  const logsHtml =
    appRun.logs.length > 0
      ? appRun.logs.map(renderLogLineHtml).join("\n")
      : `<span class="log-line log-line-system">${
          appRun.phase === "running"
            ? "Waiting for output from al-run..."
            : "No output was captured."
        }</span>`;

  const isRunning = appRun.phase === "running";

  return `
    <section class="panel launch-output-card" id="launch-output-card" aria-label="Live Launch Output">
      <div class="launch-output-header">
        <div class="launch-output-title-group">
          <div class="flex" style="gap: 10px; flex-wrap: wrap;">
            <h2 class="launch-output-title">Live Launch Output</h2>
            <span class="badge ${badge.className}" id="launch-status-badge" role="status">${esc(badge.label)}</span>
          </div>
          ${
            metaParts.length > 0 || appRun.workingDir
              ? `<p class="launch-output-meta">
                  ${metaParts.length > 0 ? esc(metaParts.join(" · ")) : ""}
                  ${
                    appRun.workingDir
                      ? `${metaParts.length > 0 ? " · " : ""}<span class="mono-file">cwd: ${esc(appRun.workingDir)}</span>`
                      : ""
                  }
                </p>`
              : ""
          }
        </div>
        <div class="launch-output-actions">
          ${
            isRunning
              ? `<button type="button" class="btn-sm btn-danger" data-action="stop-app">
                  ${iconSvg("close")}
                  <span>Stop</span>
                </button>`
              : ""
          }
          <button type="button" class="btn-sm" data-action="copy-run-log">
            ${iconSvg("copy")}
            <span>Copy Log</span>
          </button>
          <button type="button" class="btn-sm" data-action="clear-run-log">
            <span>Clear</span>
          </button>
        </div>
      </div>

      ${
        appRun.error
          ? `<div class="launch-output-error" role="alert">
              ${iconSvg("alert")}
              <span>${esc(appRun.error)}</span>
            </div>`
          : ""
      }

      ${
        appRun.truncatedCount > 0
          ? `<p class="launch-output-trimmed" id="launch-log-trimmed">Showing last ${MAX_APP_RUN_LOGS} lines (${appRun.truncatedCount} earlier trimmed).</p>`
          : ""
      }

      <pre class="run-log-box launch-log-box" id="launch-log-box" tabindex="0" aria-label="Launch console output">${logsHtml}</pre>
    </section>
  `;
}

export function renderRunPage(): string {
  const { profiles, selectedProfileId, plugins, settings, hardware, catalog, appRun } = store.get();
  const profile = profiles.find((p) => p.id === selectedProfileId) ?? profiles[0];
  const enabledPluginCount = settings.alwaysSafeMode
    ? 0
    : plugins.filter((p) => p.enabled).length;
  const coreMissing = hardware.probeComplete && !hardware.alRunAvailable;
  const benchMissing = hardware.probeComplete && isBuiltInLayerBench(profile)
    && !store.get().tools?.layerBenchPath && !hardware.layerBenchPath;
  const isRunning = appRun.phase === "running";
  const launchDisabled = coreMissing || benchMissing || isRunning;
  const launchTitle = coreMissing
    ? "Install AnotherLayer core (al-run) from the Tests tab first"
    : benchMissing
      ? "Install LayerBench on the Tests tab or locate LayerBench.exe in Settings"
      : isRunning
        ? "Stop the running app before launching another"
        : "";

  return `
    <div class="page-inner">
      <div class="page-header">
        <div class="page-header-copy">
          <h1>Run App</h1>
        </div>
        <span class="eyebrow">${esc(formatCoreBadge(catalog))}</span>
      </div>

      <div class="stack">
        ${
          coreMissing || benchMissing
            ? `<div class="notice notice-action" role="status">
                <div class="flex grow" style="min-width: 0;">
                  ${iconSvg("cube")}
                  <span>${coreMissing
                    ? "AnotherLayer core (al-run) is not installed yet. Install it on the Tests tab to launch apps."
                    : "LayerBench.exe not found. Install LayerBench on the Tests tab or select the file in Settings."}</span>
                </div>
                <button type="button" class="btn-sm btn-primary" data-action="goto-tests-install">
                  <span>Open Tests tab</span>
                </button>
              </div>`
            : `<div class="notice">
                ${iconSvg("alert")}
                <span>Public Alpha: custom Windows apps are experimental and most are not supported yet.</span>
              </div>`
        }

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
              <p class="mono-file">${benchMissing ? "LayerBench.exe not found" : esc(displayExecutable(profile) || "No file selected")}</p>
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
              placeholder="${isBuiltInLayerBench(profile) ? "--auto" : "Optional"}"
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
          <button
            type="button"
            data-action="launch-safe"
            ${launchDisabled ? "disabled" : ""}
            ${launchTitle ? `title="${esc(launchTitle)}"` : ""}
          >
            ${iconSvg("shield")}
            <span>Launch in Safe Mode (plugins off)</span>
          </button>
          <button
            type="button"
            class="btn-primary"
            data-action="launch-normal"
            ${launchDisabled ? "disabled" : ""}
            ${launchTitle ? `title="${esc(launchTitle)}"` : ""}
          >
            ${iconSvg("run")}
            <span>${isRunning ? "Running..." : "Launch"}</span>
          </button>
        </div>

        ${renderLaunchOutputCard(appRun)}
      </div>
    </div>
  `;
}

function updateActiveProfile(patch: Partial<AppProfile>): void {
  const { profiles, selectedProfileId } = store.get();
  const next = profiles.map((p) => (p.id === selectedProfileId ? { ...p, ...patch } : p));
  // Replacing the whole page on each input event would discard keyboard focus.
  store.setQuiet({ profiles: next });
  void api.saveProfiles(next);
}

function appendRunLog(entry: AppRunLogEntry): void {
  const prev = store.get().appRun;
  if (prev.phase === "idle") return;

  const combined = [...prev.logs, entry];
  const overflow = Math.max(0, combined.length - MAX_APP_RUN_LOGS);
  const nextLogs = overflow > 0 ? combined.slice(overflow) : combined;
  const nextTrimmed = prev.truncatedCount + overflow;

  store.setQuiet({
    appRun: {
      ...prev,
      logs: nextLogs,
      truncatedCount: nextTrimmed,
    },
  });

  // Patch the log box directly when visible to avoid full-page re-renders on rapid stdout bursts.
  const logBox = document.getElementById("launch-log-box");
  if (!logBox) return;

  const nearBottom = logBox.scrollHeight - logBox.scrollTop - logBox.clientHeight < 48;
  logBox.innerHTML = nextLogs.map(renderLogLineHtml).join("\n");
  if (nearBottom) {
    logBox.scrollTop = logBox.scrollHeight;
  }

  const trimmedEl = document.getElementById("launch-log-trimmed");
  if (trimmedEl && nextTrimmed > 0) {
    trimmedEl.textContent = `Showing last ${MAX_APP_RUN_LOGS} lines (${nextTrimmed} earlier trimmed).`;
  } else if (!trimmedEl && nextTrimmed > 0) {
    const note = document.createElement("p");
    note.className = "launch-output-trimmed";
    note.id = "launch-log-trimmed";
    note.textContent = `Showing last ${MAX_APP_RUN_LOGS} lines (${nextTrimmed} earlier trimmed).`;
    logBox.parentElement?.insertBefore(note, logBox);
  }
}

export function bindRunEvents(root: HTMLElement): void {
  const logBox = root.querySelector<HTMLElement>("#launch-log-box");
  if (logBox && store.get().appRun.phase === "running") {
    logBox.scrollTop = logBox.scrollHeight;
  }

  root.querySelector<HTMLSelectElement>("#profile-select")?.addEventListener("change", (e) => {
    const id = (e.target as HTMLSelectElement).value;
    store.update({ selectedProfileId: id });
  });

  root.querySelector('[data-action="goto-tests-install"]')?.addEventListener("click", () => {
    store.update({ activeTab: "tests" });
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

  root.querySelector('[data-action="stop-app"]')?.addEventListener("click", async () => {
    try {
      await api.stopApp();
      const prev = store.get().appRun;
      if (prev.phase === "running") {
        store.update({
          appRun: {
            ...prev,
            phase: "stopped",
            pid: null,
            logs: [
              ...prev.logs.slice(-(MAX_APP_RUN_LOGS - 1)),
              { stream: "system", line: "Stop requested by user." },
            ],
          },
        });
      }
    } catch (err) {
      store.showToast(`Could not stop app: ${String(err)}`);
    }
  });

  root.querySelector('[data-action="copy-run-log"]')?.addEventListener("click", async () => {
    const { appRun } = store.get();
    const header = [
      `App: ${appRun.profileName || "(unknown)"}`,
      `Executable: ${appRun.executablePath || "(none)"}`,
      `Working dir: ${appRun.workingDir ?? "(default)"}`,
      `Status: ${formatStatusBadge(appRun).label}`,
      appRun.error ? `Error: ${appRun.error}` : "",
      "---",
    ]
      .filter(Boolean)
      .join("\n");
    const body = appRun.logs.map(formatLogLineText).join("\n");
    const text = body ? `${header}\n${body}` : header;
    const copied = await api.copyToClipboard(text);
    store.showToast(copied ? "Log copied" : "Could not access clipboard");
  });

  root.querySelector('[data-action="clear-run-log"]')?.addEventListener("click", () => {
    const prev = store.get().appRun;
    if (prev.phase === "running") {
      store.update({
        appRun: {
          ...prev,
          logs: [],
          truncatedCount: 0,
        },
      });
      return;
    }
    store.update({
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
    });
  });

  const handleLaunch = async (safeMode: boolean) => {
    const { profiles, selectedProfileId, settings, hardware } = store.get();
    const profile = profiles.find((p) => p.id === selectedProfileId) ?? profiles[0];
    const effectiveSafe = safeMode || settings.alwaysSafeMode;

    if (!hardware.alRunAvailable) {
      store.update({
        appRun: {
          phase: "failed",
          profileName: profile.name,
          executablePath: displayExecutable(profile),
          workingDir: null,
          safeMode: effectiveSafe,
          pid: null,
          exitCode: null,
          durationMs: null,
          error:
            "AnotherLayer core (al-run) is not installed yet. Open the Tests tab and click \"Install Latest AnotherLayer\" first.",
          logs: [],
          truncatedCount: 0,
        },
      });
      return;
    }

    activeRunUnlisten?.();
    activeRunUnlisten = null;

    store.update({
      appRun: {
        phase: "running",
        profileName: profile.name,
        executablePath: displayExecutable(profile),
        workingDir: null,
        safeMode: effectiveSafe,
        pid: null,
        exitCode: null,
        durationMs: null,
        error: null,
        logs: [
          {
            stream: "system",
            line: `Launching ${profile.name} (${effectiveSafe ? "Safe Mode" : "Standard"})...`,
          },
        ],
        truncatedCount: 0,
      },
    });

    try {
      const { result, unlisten } = await api.launchApp(profile, effectiveSafe, {
        onLog: (payload) => {
          const stream =
            payload.stream === "stderr"
              ? "stderr"
              : payload.stream === "system"
                ? "system"
                : "stdout";
          appendRunLog({ stream, line: payload.line });
        },
        onDone: async (payload) => {
          activeRunUnlisten?.();
          activeRunUnlisten = null;
          const prev = store.get().appRun;
          const wasStopped = prev.phase === "stopped" || payload.error === "Stopped by user.";
          const phase = wasStopped
            ? "stopped"
            : payload.error || (payload.exitCode !== null && payload.exitCode !== 0)
              ? "failed"
              : "exited";
          store.update({
            appRun: {
              ...prev,
              phase,
              pid: null,
              exitCode: payload.exitCode,
              durationMs: payload.durationMs,
              error: wasStopped ? null : payload.error,
            },
          });
          if (!wasStopped && isBuiltInLayerBench(profile)) {
            try {
              store.update({ reports: await api.listReports() });
            } catch (err) {
              store.showToast(`Cannot refresh reports: ${String(err)}`);
            }
          }
        },
      });

      const current = store.get().appRun;
      if (current.phase === "running") {
        activeRunUnlisten = unlisten;
        store.update({
          appRun: {
            ...current,
            pid: result.pid,
            workingDir: result.workingDir,
          },
        });
      } else {
        // A short-lived child can finish before the launch response arrives.
        unlisten();
      }
    } catch (err) {
      const prev = store.get().appRun;
      store.update({
        appRun: {
          ...prev,
          phase: "failed",
          pid: null,
          durationMs: null,
          error: String(err),
        },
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
