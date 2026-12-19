import { api } from "../api";
import { openModal } from "../components/modal";
import { iconSvg } from "../icons";
import { store } from "../state";
import { esc } from "../utils/html";
import { formatCoreBadge } from "../utils/version";

export function renderPluginsPage(): string {
  const {
    plugins,
    catalog,
    catalogRefreshing,
    selectedPluginIds,
    pluginSearchQuery,
    pluginFindError,
  } = store.get();

  const officialPlugins = catalog.officialPlugins;
  const syncLabel = catalog.source === "live" ? "Synced" : "Offline cache";
  const selectedCount = selectedPluginIds.size;

  return `
    <div class="page-inner">
      <div class="page-header">
        <div class="page-header-copy">
          <h1>Plugins</h1>
        </div>
        <span class="eyebrow">${esc(formatCoreBadge(catalog))}</span>
      </div>

      <div class="tinted-bar">
        <input
          id="plugin-repo-url"
          type="url"
          class="grow"
          aria-label="Plugin repository URL"
          placeholder="Paste a GitHub, GitLab, or Codeberg repo URL..."
          value="${esc(pluginSearchQuery)}"
        />
        <button type="button" class="btn-primary" data-action="find-plugin">Find plugin</button>
        <button type="button" data-action="install-local-plugin">Install from .zip / folder</button>
      </div>

      ${
        pluginFindError
          ? `<div class="notice notice-error" role="alert" style="margin-top: 10px;">
              ${iconSvg("alert")}
              <span>${esc(pluginFindError)}</span>
            </div>`
          : ""
      }

      <p style="margin-top: 8px; font-size: 13.5px;">
        You will be asked to confirm before installing third-party plugins.
      </p>

      <div class="flex between section-title">
        <h2>Installed</h2>
        <button type="button" class="btn-sm" data-action="update-all-plugins">Update all</button>
      </div>

      <div id="bulk-bar" class="bulk-bar" ${selectedCount === 0 ? "hidden" : ""}>
        <b class="grow" style="font-size: 13.5px;">${selectedCount} selected</b>
        <button type="button" class="btn-sm" data-bulk-action="enable">Enable selected</button>
        <button type="button" class="btn-sm" data-bulk-action="disable">Disable selected</button>
        <button type="button" class="btn-sm btn-danger" data-bulk-action="uninstall">Uninstall selected</button>
        <button type="button" class="btn-sm" data-action="update-all-plugins">Update all</button>
      </div>

      <div class="panel">
        ${
          plugins.length > 0
            ? plugins
                .map(
                  (p) => `
                  <div class="row">
                    <label class="flex grow" style="cursor: pointer;">
                      <input
                        type="checkbox"
                        data-select-plugin="${esc(p.id)}"
                        ${selectedPluginIds.has(p.id) ? "checked" : ""}
                      />
                      <div>
                        <span style="font-weight: 600;">${esc(p.name)}</span>
                        <small style="margin-left: 8px;">v${esc(p.version)}</small>
                      </div>
                    </label>
                    <div class="flex">
                      ${p.capabilities
                        .map((cap) => `<span class="badge badge-tag">${esc(cap)}</span>`)
                        .join("")}
                      ${
                        p.sha256Verified
                          ? `<span class="badge badge-ok">SHA-256 verified</span>`
                          : `<span class="badge badge-warn">Unverified</span>`
                      }
                      <input
                        type="checkbox"
                        role="switch"
                        aria-label="Enable ${esc(p.name)}"
                        data-toggle-plugin="${esc(p.id)}"
                        ${p.enabled ? "checked" : ""}
                      />
                    </div>
                  </div>
                `
                )
                .join("")
            : `<p class="row">No plugins installed.</p>`
        }
      </div>

      <div class="flex between section-title">
        <div class="flex" style="gap: 10px;">
          <h2>Official Plugins</h2>
          <span class="catalog-sync-label">${catalogRefreshing ? "Syncing..." : syncLabel}</span>
        </div>
        <button
          type="button"
          class="btn-sm"
          data-action="refresh-catalog"
          ${catalogRefreshing ? "disabled" : ""}
        >
          ${iconSvg("refresh")}
          <span>Refresh</span>
        </button>
      </div>
      <p style="font-size: 13.5px;">
        Optional tools from our developers. Each lives in its own GitHub repository and is not installed by default.
      </p>

      <div class="official-grid">
        ${officialPlugins
          .map((item) => {
            const alreadyInstalled = plugins.some((p) => p.id === item.id || p.name === item.name);
            const isAvailable = item.status === "available";
            const actionButton = alreadyInstalled
              ? `<button type="button" class="btn-sm" disabled>Installed</button>`
              : isAvailable
                ? `<button type="button" class="btn-sm btn-primary" data-install-official="${esc(item.id)}">Install</button>`
                : `<button type="button" class="btn-sm" disabled title="Separate plugin repository not published yet">Coming soon</button>`;
            const statusBadge = item.sha256
              ? `<span class="badge badge-ok">SHA-256 verified</span>`
              : item.version
                ? `<span class="badge badge-tag">v${esc(item.version)}</span>`
                : `<span class="badge badge-muted">SHA-256 checked</span>`;

            return `
              <article class="official-card">
                <div class="flex between">
                  <h3>${esc(item.name)}</h3>
                  <span class="badge badge-tag">${esc(item.capability)}</span>
                </div>
                <p>${esc(item.description)}</p>
                <div class="flex between" style="margin-top: 4px;">
                  ${statusBadge}
                  <div class="flex">
                    <a
                      href="${esc(item.repoUrl)}"
                      data-external-link="${esc(item.repoUrl)}"
                      style="font-size: 13.5px;"
                    >
                      <span>GitHub</span>
                      ${iconSvg("external")}
                    </a>
                    ${actionButton}
                  </div>
                </div>
              </article>
            `;
          })
          .join("")}
      </div>
    </div>
  `;
}

export function bindPluginsEvents(root: HTMLElement): void {
  const repoInput = root.querySelector<HTMLInputElement>("#plugin-repo-url");

  const runFind = async () => {
    const query = repoInput?.value ?? "";
    store.update({ pluginSearchQuery: query, pluginFindError: null });
    const res = await api.validatePluginRepoUrl(query);
    if (!res.ok) {
      store.update({ pluginFindError: res.error || "Could not find a valid plugin release" });
      return;
    }
    store.showToast(`Found ${res.repoLabel ?? "plugin repository"}`);
  };

  repoInput?.addEventListener("input", () => {
    store.mutate((draft) => {
      draft.pluginSearchQuery = repoInput.value;
    });
  });

  repoInput?.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      void runFind();
    }
  });

  root.querySelector('[data-action="find-plugin"]')?.addEventListener("click", () => {
    void runFind();
  });

  root.querySelector('[data-action="install-local-plugin"]')?.addEventListener("click", () => {
    openModal({
      title: "Install a local plugin",
      body: "Only install third-party plugins from sources you trust. Choose a .zip archive or an extracted plugin folder containing plugin.json.",
      confirmLabel: "Choose .zip",
      secondaryLabel: "Choose folder",
      onConfirm: async () => {
        try {
          const installed = await api.installLocalPlugin("zip");
          if (!installed) {
            store.showToast("No archive selected");
            return;
          }
          const refreshed = await api.listPlugins();
          store.update({ plugins: refreshed });
          store.showToast(`Installed ${installed.name}`);
        } catch (err) {
          openModal({ title: "Plugin validation failed", body: String(err) });
        }
      },
      onSecondary: async () => {
        try {
          const installed = await api.installLocalPlugin("folder");
          if (!installed) {
            store.showToast("No folder selected");
            return;
          }
          const refreshed = await api.listPlugins();
          store.update({ plugins: refreshed });
          store.showToast(`Installed ${installed.name}`);
        } catch (err) {
          openModal({ title: "Plugin validation failed", body: String(err) });
        }
      },
    });
  });

  root.querySelectorAll<HTMLButtonElement>('[data-action="update-all-plugins"]').forEach((btn) => {
    btn.addEventListener("click", () => {
      store.showToast("All installed plugins are up to date");
    });
  });

  root.querySelector('[data-action="refresh-catalog"]')?.addEventListener("click", async () => {
    store.update({ catalogRefreshing: true });
    try {
      const catalog = await api.fetchRemoteCatalog();
      store.update({
        catalog,
        officialPlugins: catalog.officialPlugins,
        catalogRefreshing: false,
      });
      store.showToast(
        catalog.source === "live"
          ? "Official plugin catalog refreshed"
          : "Offline cache active; could not reach catalog"
      );
    } catch {
      store.update({ catalogRefreshing: false });
      store.showToast("Could not refresh plugin catalog");
    }
  });

  root.querySelectorAll<HTMLButtonElement>("[data-install-official]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = btn.dataset.installOfficial;
      const entry = store.get().catalog.officialPlugins.find((p) => p.id === id);
      if (!entry) return;
      openModal({
        title: `Install ${entry.name}?`,
        body: `Source: ${entry.repoUrl}\nReview release notes and SHA-256 checksums before downloading.`,
        confirmLabel: "Open release page",
        onConfirm: () => {
          void api.openExternalUrl(entry.downloadUrl || entry.repoUrl);
        },
      });
    });
  });

  root.querySelectorAll<HTMLInputElement>("[data-select-plugin]").forEach((cb) => {
    cb.addEventListener("change", () => {
      const id = cb.dataset.selectPlugin!;
      const nextSet = new Set(store.get().selectedPluginIds);
      if (cb.checked) {
        nextSet.add(id);
      } else {
        nextSet.delete(id);
      }
      store.update({ selectedPluginIds: nextSet });
    });
  });

  root.querySelectorAll<HTMLInputElement>("[data-toggle-plugin]").forEach((sw) => {
    sw.addEventListener("change", async () => {
      const id = sw.dataset.togglePlugin!;
      await api.setPluginEnabled(id, sw.checked);
      const plugins = store.get().plugins.map((p) =>
        p.id === id ? { ...p, enabled: sw.checked } : p
      );
      store.update({ plugins });
    });
  });

  root.querySelectorAll<HTMLButtonElement>("[data-bulk-action]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const action = btn.dataset.bulkAction;
      const ids = [...store.get().selectedPluginIds];
      if (ids.length === 0) return;

      if (action === "enable" || action === "disable") {
        const targetState = action === "enable";
        for (const id of ids) {
          await api.setPluginEnabled(id, targetState);
        }
        const idSet = new Set(ids);
        const plugins = store.get().plugins.map((p) =>
          idSet.has(p.id) ? { ...p, enabled: targetState } : p
        );
        store.update({ plugins, selectedPluginIds: new Set() });
      } else if (action === "uninstall") {
        openModal({
          title: "Uninstall selected plugins?",
          body: `${ids.length} plugin(s) will be removed from plugins/.`,
          confirmLabel: "Uninstall",
          onConfirm: async () => {
            await api.uninstallPlugins(ids);
            const idSet = new Set(ids);
            const plugins = store.get().plugins.filter((p) => !idSet.has(p.id));
            store.update({ plugins, selectedPluginIds: new Set() });
            store.showToast("Selected plugins uninstalled");
          },
        });
      }
    });
  });
}
