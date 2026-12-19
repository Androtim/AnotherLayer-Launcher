import { startCoreInstall } from "../components/install";
import { iconSvg } from "../icons";
import type { HardwareStatus, RemoteCatalog, ToolInstallState } from "../types";
import { esc } from "../utils/html";
import { formatCoreBadge } from "../utils/version";

export function renderStatusBar(
  hardware: HardwareStatus,
  installState: ToolInstallState,
  catalog?: RemoteCatalog | null
): string {
  const coreBadge = esc(formatCoreBadge(catalog));
  if (!hardware.probeComplete) {
    return `
      <footer class="statusbar" role="status">
        <div class="statusbar-main">
          ${iconSvg("chip")}
          <span>Checking hardware...</span>
        </div>
        <span class="statusbar-meta">${coreBadge}</span>
      </footer>
    `;
  }

  if (!hardware.alRunAvailable) {
    const busy = installState.activeTool === "anotherlayer";
    const statusText = busy
      ? esc(installState.message || "Installing AnotherLayer core...")
      : "AnotherLayer core (al-run) not installed yet";
    return `
      <footer class="statusbar is-setup" role="status">
        <div class="statusbar-main">
          ${iconSvg("cube")}
          <span>${statusText}</span>
          <button
            type="button"
            class="btn-sm btn-primary"
            data-action="statusbar-install-core"
            ${installState.activeTool !== null ? "disabled" : ""}
          >
            ${busy ? `Installing (${installState.percent}%)` : "Install AnotherLayer"}
          </button>
        </div>
        <span class="statusbar-meta">${coreBadge}</span>
      </footer>
    `;
  }

  if (hardware.driverWarning) {
    return `
      <footer class="statusbar is-warn" role="status">
        <div class="statusbar-main">
          ${iconSvg("alert")}
          <span>Driver may be outdated · Vulkan 1.4 recommended (detected ${esc(hardware.vulkanVersion)})</span>
          <a href="${esc(hardware.driverUrl)}" data-external-link="${esc(hardware.driverUrl)}">
            ${esc(hardware.driverLinkLabel)}
            ${iconSvg("external")}
          </a>
        </div>
        <span class="statusbar-meta">${esc(hardware.gpuName)}${hardware.vramGbLabel ? ` (${esc(hardware.vramGbLabel)})` : ""}</span>
      </footer>
    `;
  }

  const vramSuffix = hardware.vramGbLabel ? ` (${esc(hardware.vramGbLabel)})` : "";
  const isReady = hardware.vulkanOk;
  return `
    <footer class="statusbar" role="status">
      <div class="statusbar-main">
        ${iconSvg("chip")}
        <span>${esc(hardware.gpuName)}${vramSuffix}${hardware.vulkanVersion !== "Not checked" ? ` · Vulkan ${esc(hardware.vulkanVersion)}` : ""}</span>
        ${
          isReady
            ? `<span class="badge badge-ok">
                ${iconSvg("check")}
                Ready
              </span>`
            : `<span class="badge badge-muted">Installed</span>`
        }
      </div>
      <span class="statusbar-meta">${coreBadge}</span>
    </footer>
  `;
}

export function bindStatusBarEvents(root: HTMLElement): void {
  root.querySelector('[data-action="statusbar-install-core"]')?.addEventListener("click", () => {
    void startCoreInstall();
  });
}
