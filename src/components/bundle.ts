import { api } from "../api";
import { iconSvg } from "../icons";
import { store } from "../state";
import { esc } from "../utils/html";

export function formatBundleConfirmation(fileName: string, fileCount: number, sizeLabel: string): string {
  const unit = fileCount === 1 ? "file" : "files";
  return `Saved ${fileName} (${fileCount} ${unit}, ${sizeLabel}) in reports/.`;
}

export function renderBundleFeedback(): string {
  const { lastBundle, bundleError } = store.get();
  if (bundleError) {
    return `
      <div class="bundle-feedback is-error" role="status">
        ${iconSvg("alert")}
        <span>${esc(bundleError)}</span>
      </div>
    `;
  }
  if (!lastBundle) {
    return "";
  }
  return `
    <div class="bundle-feedback" role="status">
      ${iconSvg("check")}
      <span>${esc(formatBundleConfirmation(lastBundle.fileName, lastBundle.fileCount, lastBundle.sizeLabel))}</span>
    </div>
  `;
}

export function hasBundleableReports(): boolean {
  return store.get().reports.some((r) => !r.fileName.toLowerCase().endsWith(".zip"));
}

export async function runExportReportsBundle(): Promise<void> {
  if (store.get().bundleBusy) return;
  store.update({ bundleBusy: true, bundleError: null });
  try {
    const result = await api.exportReportsBundle();
    const reports = await api.listReports();
    store.update({
      bundleBusy: false,
      lastBundle: result,
      bundleError: null,
      reports,
    });
    const unit = result.fileCount === 1 ? "file" : "files";
    store.showToast(`Saved ${result.fileName} (${result.fileCount} ${unit})`);
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    store.update({
      bundleBusy: false,
      bundleError: message,
    });
    store.showToast("Could not create .zip bundle");
  }
}
