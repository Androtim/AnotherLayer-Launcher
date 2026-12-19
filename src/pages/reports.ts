import { api, REPO_URLS } from "../api";
import {
  hasBundleableReports,
  renderBundleFeedback,
  runExportReportsBundle,
} from "../components/bundle";
import { openModal } from "../components/modal";
import { iconSvg } from "../icons";
import { store } from "../state";
import { esc } from "../utils/html";
import { formatCoreBadge } from "../utils/version";

export function renderReportsPage(): string {
  const { reports, catalog, bundleBusy } = store.get();
  const canBundle = hasBundleableReports() && !bundleBusy;
  const bundleFeedback = renderBundleFeedback();

  return `
    <div class="page-inner">
      <div class="page-header">
        <div class="page-header-copy">
          <h1>Reports</h1>
          <span class="eyebrow">${esc(formatCoreBadge(catalog))}</span>
        </div>
        <div class="page-header-actions">
          <button type="button" class="btn-primary" data-action="export-reports-bundle" ${canBundle ? "" : "disabled"}>
            ${iconSvg("archive")}
            <span>${bundleBusy ? "Saving..." : "Save .zip bundle"}</span>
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

      <h2 class="section-title" style="margin-top: 8px;">reports/</h2>

      <div class="panel">
        <div class="report-row report-header">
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
                  return `
                  <div class="report-row">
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
  root.querySelector('[data-action="export-reports-bundle"]')?.addEventListener("click", () => {
    void runExportReportsBundle();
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
          const reports = store.get().reports.filter((r) => r.fileName !== fileName);
          store.update({ reports });
          store.showToast(`Deleted ${fileName}`);
        },
      });
    });
  });
}
