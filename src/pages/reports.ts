import { api, REPO_URLS } from "../api";
import {
  renderBundleFeedback,
  runExportReportsBundle,
} from "../components/bundle";
import { openModal } from "../components/modal";
import { iconSvg } from "../icons";
import { isSelectableReportFile, store, syncReportSelection } from "../state";
import { esc } from "../utils/html";
import { formatCoreBadge } from "../utils/version";

function getSelectableReports() {
  return store.get().reports.filter((r) => isSelectableReportFile(r.fileName));
}

function getSelectedSelectableNames(): string[] {
  const { selectedReportFiles } = store.get();
  return getSelectableReports()
    .map((r) => r.fileName)
    .filter((name) => selectedReportFiles.has(name));
}

export function renderReportsPage(): string {
  const { reports, catalog, bundleBusy } = store.get();
  const selectable = getSelectableReports();
  const selectedNames = getSelectedSelectableNames();
  const selectableCount = selectable.length;
  const selectedCount = selectedNames.length;
  const allSelected = selectableCount > 0 && selectedCount === selectableCount;
  const canBundle = selectedCount > 0 && !bundleBusy;
  const bundleLabel = bundleBusy ? "Saving..." : `Save .zip (${selectedCount})`;
  const bundleTitle =
    selectedCount === 0
      ? "Select at least one report to export"
      : `Export ${selectedCount} selected report${selectedCount === 1 ? "" : "s"} as a .zip bundle`;
  const bundleFeedback = renderBundleFeedback();

  return `
    <div class="page-inner">
      <div class="page-header">
        <div class="page-header-copy">
          <h1>Reports</h1>
          <span class="eyebrow">${esc(formatCoreBadge(catalog))}</span>
        </div>
        <div class="page-header-actions">
          <button
            type="button"
            class="btn-primary"
            data-action="export-reports-bundle"
            title="${esc(bundleTitle)}"
            ${canBundle ? "" : "disabled"}
          >
            ${iconSvg("archive")}
            <span>${esc(bundleLabel)}</span>
          </button>
          <button type="button" data-action="open-reports-folder">
            ${iconSvg("folder")}
            <span>Open reports folder</span>
          </button>
          <button type="button" data-action="copy-all-reports" ${reports.length === 0 ? "disabled" : ""}>
            ${iconSvg("copy")}
            <span>Copy summary for GitHub</span>
          </button>
        </div>
      </div>

      ${bundleFeedback}

      <div class="flex between reports-toolbar">
        <div class="flex" style="gap: 10px;">
          <h2 class="section-title" style="margin: 0;">reports/</h2>
          ${
            selectableCount > 0
              ? `<small class="reports-selection-meta">${selectedCount} of ${selectableCount} selected</small>`
              : ""
          }
        </div>
        ${
          selectedCount > 0
            ? `<button type="button" class="btn-sm btn-danger" data-action="delete-selected-reports">Delete selected (${selectedCount})</button>`
            : ""
        }
      </div>

      <div class="panel">
        <div class="report-row report-header">
          <div class="report-check-cell">
            <input
              type="checkbox"
              id="select-all-reports"
              data-action="toggle-all-reports"
              aria-label="Select all reports"
              title="${allSelected ? "Deselect all reports" : "Select all reports"}"
              ${allSelected ? "checked" : ""}
              ${selectableCount === 0 ? "disabled" : ""}
            />
          </div>
          <span>File</span>
          <span>Saved</span>
          <span class="col-hide-sm">Size</span>
          <span class="col-hide-sm">Status</span>
          <span>Actions</span>
        </div>

        ${
          reports.length > 0
            ? reports
                .map((r) => {
                  const badgeClass =
                    r.statusLabel === "Passed" || r.statusLabel === "Saved"
                      ? "badge-ok"
                      : "badge-warn";
                  const canSelect = isSelectableReportFile(r.fileName);
                  const isChecked = canSelect && selectedNames.includes(r.fileName);
                  return `
                  <div class="report-row">
                    <div class="report-check-cell">
                      ${
                        canSelect
                          ? `<input
                              type="checkbox"
                              data-select-report="${esc(r.fileName)}"
                              aria-label="Select ${esc(r.fileName)}"
                              ${isChecked ? "checked" : ""}
                            />`
                          : `<span class="report-check-spacer" aria-hidden="true"></span>`
                      }
                    </div>
                    <div class="flex" style="min-width: 0;">
                      ${iconSvg("reports")}
                      <span class="mono-file" style="overflow: hidden; text-overflow: ellipsis; white-space: nowrap;">${esc(r.fileName)}</span>
                    </div>
                    <span style="font-size: 13.5px; color: var(--ink-muted);">${esc(r.savedLabel)}</span>
                    <span class="col-hide-sm" style="font-size: 13.5px; color: var(--ink-muted);">${esc(r.sizeLabel)}</span>
                    <span class="col-hide-sm"><span class="badge ${badgeClass}">${esc(r.statusLabel)}</span></span>
                    <div class="flex">
                      <button type="button" class="btn-sm" data-view-report="${esc(r.fileName)}">View</button>
                      <button type="button" class="btn-sm btn-danger" data-delete-report="${esc(r.fileName)}">Delete</button>
                    </div>
                  </div>
                `;
                })
                .join("")
            : `<p class="row">No reports saved yet.</p>`
        }
      </div>

      <div class="actions-row" style="justify-content: flex-start; margin-top: 18px; gap: 20px;">
        <a href="${REPO_URLS.anotherLayerIssues}" data-external-link="${REPO_URLS.anotherLayerIssues}">
          <span>Submit report on GitHub</span>
          ${iconSvg("external")}
        </a>
        <a href="${REPO_URLS.fluxer}" data-external-link="${REPO_URLS.fluxer}">
          <span>Need help? Ask in Fluxer</span>
          ${iconSvg("external")}
        </a>
      </div>
    </div>
  `;
}

export function bindReportsEvents(root: HTMLElement): void {
  const selectAllEl = root.querySelector<HTMLInputElement>('[data-action="toggle-all-reports"]');
  if (selectAllEl) {
    const selectableCount = getSelectableReports().length;
    const selectedCount = getSelectedSelectableNames().length;
    selectAllEl.indeterminate = selectedCount > 0 && selectedCount < selectableCount;
    selectAllEl.addEventListener("change", () => {
      const next = new Set<string>();
      if (selectAllEl.checked) {
        for (const r of getSelectableReports()) {
          next.add(r.fileName);
        }
      }
      store.update({
        selectedReportFiles: next,
        reportSelectionInitialized: true,
      });
    });
  }

  root.querySelectorAll<HTMLInputElement>("[data-select-report]").forEach((cb) => {
    cb.addEventListener("change", () => {
      const fileName = cb.dataset.selectReport!;
      const next = new Set(store.get().selectedReportFiles);
      if (cb.checked) {
        next.add(fileName);
      } else {
        next.delete(fileName);
      }
      store.update({
        selectedReportFiles: next,
        reportSelectionInitialized: true,
      });
    });
  });

  root.querySelector('[data-action="export-reports-bundle"]')?.addEventListener("click", () => {
    const chosen = getSelectedSelectableNames();
    if (chosen.length === 0) return;
    void runExportReportsBundle(chosen);
  });

  root.querySelector('[data-action="delete-selected-reports"]')?.addEventListener("click", () => {
    const chosen = getSelectedSelectableNames();
    if (chosen.length === 0) return;
    const unit = chosen.length === 1 ? "file" : "files";
    openModal({
      title: `Delete ${chosen.length} selected ${unit}?`,
      body: `The following ${unit} will be removed from reports/:\n${chosen.join("\n")}`,
      confirmLabel: "Delete",
      onConfirm: async () => {
        for (const fileName of chosen) {
          await api.deleteReport(fileName);
        }
        const removeSet = new Set(chosen);
        const prev = store.get();
        const reports = prev.reports.filter((r) => !removeSet.has(r.fileName));
        const synced = syncReportSelection(
          prev.reports,
          reports,
          prev.selectedReportFiles,
          prev.reportSelectionInitialized
        );
        store.update({ reports, ...synced });
        store.showToast(`Deleted ${chosen.length} ${unit}`);
      },
    });
  });

  root.querySelector('[data-action="open-reports-folder"]')?.addEventListener("click", async () => {
    await api.openReportsFolder();
    store.showToast("Opened reports/ folder");
  });

  root.querySelector('[data-action="copy-all-reports"]')?.addEventListener("click", async () => {
    const { reports } = store.get();
    const text = reports.map((r) => r.summary).join("\n");
    const copied = await api.copyToClipboard(text);
    if (copied) {
      store.showToast("Summary copied for GitHub");
    } else {
      openModal({ title: "Copy summary for GitHub", body: text });
    }
  });

  root.querySelectorAll<HTMLButtonElement>("[data-view-report]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const fileName = btn.dataset.viewReport!;
      const item = store.get().reports.find((r) => r.fileName === fileName);
      if (!item) return;
      openModal({
        title: item.fileName,
        body: item.previewText || item.summary,
      });
    });
  });

  root.querySelectorAll<HTMLButtonElement>("[data-delete-report]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const fileName = btn.dataset.deleteReport!;
      openModal({
        title: "Delete report?",
        body: `${fileName} will be deleted from reports/.`,
        confirmLabel: "Delete",
        onConfirm: async () => {
          await api.deleteReport(fileName);
          const prev = store.get();
          const reports = prev.reports.filter((r) => r.fileName !== fileName);
          const synced = syncReportSelection(
            prev.reports,
            reports,
            prev.selectedReportFiles,
            prev.reportSelectionInitialized
          );
          store.update({ reports, ...synced });
          store.showToast(`Deleted ${fileName}`);
        },
      });
    });
  });
}
