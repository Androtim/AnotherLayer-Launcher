import { ANOTHERLAYER_LOGO_SVG, iconSvg, type IconName } from "../icons";
import type { NavTab, ThemePreference } from "../types";

interface NavItemDef {
  id: NavTab;
  label: string;
  icon: IconName;
}

const PRIMARY_TABS: NavItemDef[] = [
  { id: "tests", label: "Tests", icon: "tests" },
  { id: "run", label: "Run App", icon: "run" },
  { id: "plugins", label: "Plugins", icon: "plugins" },
  { id: "reports", label: "Reports", icon: "reports" },
];

export function resolveDarkMode(theme: ThemePreference): boolean {
  if (theme === "dark") return true;
  if (theme === "light") return false;
  return window.matchMedia("(prefers-color-scheme: dark)").matches;
}

export function renderSidebar(activeTab: NavTab, theme: ThemePreference): string {
  const isDark = resolveDarkMode(theme);
  const nextLabel = isDark ? "Light" : "Dark";
  const nextIcon: IconName = isDark ? "light" : "dark";

  return `
    <aside class="sidebar" aria-label="Launcher navigation">
      <div class="brand">
        ${ANOTHERLAYER_LOGO_SVG}
        <div>
          <span class="brand-title">AnotherLayer</span>
          <span class="brand-sub">Launcher</span>
        </div>
      </div>

      <nav class="nav-primary" aria-label="Main sections">
        ${PRIMARY_TABS.map(
          (item) => `
          <button
            type="button"
            class="nav-item"
            data-nav-tab="${item.id}"
            ${activeTab === item.id ? 'aria-current="page"' : ""}
          >
            ${iconSvg(item.icon)}
            <span>${item.label}</span>
          </button>
        `
        ).join("")}
      </nav>

      <div class="sidebar-bottom" aria-label="Appearance and settings">
        <button
          type="button"
          class="nav-item"
          data-action="toggle-theme"
          aria-label="Switch to ${nextLabel} theme"
        >
          ${iconSvg(nextIcon)}
          <span>${nextLabel}</span>
        </button>

        <button
          type="button"
          class="nav-item"
          data-nav-tab="settings"
          ${activeTab === "settings" ? 'aria-current="page"' : ""}
        >
          ${iconSvg("settings")}
          <span>Settings</span>
        </button>
      </div>
    </aside>
  `;
}
