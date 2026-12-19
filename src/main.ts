import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/layout.css";
import "./styles/components.css";

import { api } from "./api";
import { bindBannerEvents, renderBanners } from "./components/banners";
import { bindModalEvents, renderModalShell } from "./components/modal";
import { renderSidebar, resolveDarkMode } from "./components/sidebar";
import { bindStatusBarEvents, renderStatusBar } from "./components/statusbar";
import { bindPluginsEvents, renderPluginsPage } from "./pages/plugins";
import { bindReportsEvents, renderReportsPage } from "./pages/reports";
import { bindRunEvents, renderRunPage } from "./pages/run";
import { bindSettingsEvents, renderSettingsPage } from "./pages/settings";
import { bindTestsEvents, renderTestsPage } from "./pages/tests";
import { store } from "./state";
import type { NavTab, ThemePreference } from "./types";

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
      ${renderStatusBar(state.hardware, state.installState)}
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
      draft.reports = reports;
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
  } catch {
    // Offline fallback remains active automatically.
  }
}

void bootstrap();
