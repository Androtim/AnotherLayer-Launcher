import { iconSvg } from "../icons";
import type { HardwareStatus } from "../types";
import { esc } from "../utils/html";

export function renderStatusBar(hardware: HardwareStatus): string {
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
        <span class="statusbar-meta">${esc(hardware.gpuName)} (${esc(hardware.vramGbLabel)})</span>
      </footer>
    `;
  }

  return `
    <footer class="statusbar" role="status">
      <div class="statusbar-main">
        ${iconSvg("chip")}
        <span>${esc(hardware.gpuName)} (${esc(hardware.vramGbLabel)}) · Vulkan ${esc(hardware.vulkanVersion)}</span>
        <span class="badge badge-ok">
          ${iconSvg("check")}
          Ready
        </span>
      </div>
      <span class="statusbar-meta">Public Alpha · Build 2</span>
    </footer>
  `;
}
