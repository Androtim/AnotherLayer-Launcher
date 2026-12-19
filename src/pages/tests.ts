import { api } from "../api";
import {
  hasBundleableReports,
  renderBundleFeedback,
  runExportReportsBundle,
} from "../components/bundle";
import {
  locateAlRunAndRefresh,
  locateLayerBenchAndRefresh,
  startCoreInstall,
  startLayerBenchInstall,
} from "../components/install";
import { openModal } from "../components/modal";
import { iconSvg } from "../icons";
import { store, syncReportSelection } from "../state";
import {
  BENCHMARK_PRESETS,
  getBenchmarkPresetMeta,
  type BenchmarkPreset,
  type TestKind,
} from "../types";
import { esc } from "../utils/html";
import { formatCoreBadge } from "../utils/version";

let activeUnlisten: (() => void) | null = null;

function renderCoreSetupCard(): string {
  const { hardware, installState, catalog } = store.get();
  if (!hardware.probeComplete || hardware.alRunAvailable) {
    return "";
  }
  const busy = installState.activeTool === "anotherlayer";
  const otherBusy = installState.activeTool !== null && !busy;
  const coreVersion = catalog.latest.core.version || "Latest";

  return `
    <section class="setup-card" aria-label="Install AnotherLayer core">
      <span class="tile setup-tile">${iconSvg("cube")}</span>
      <div class="setup-copy">
        <h2>Install AnotherLayer core (al-run)</h2>
        <p>
          ${
            busy
              ? esc(installState.message || "Downloading and verifying release...")
              : `Download ${esc(coreVersion)} from official GitHub Releases with SHA-256 verification so you can run hardware checks and launch apps.`
          }
        </p>
        ${
          busy
            ? `<progress class="inline-progress" aria-label="Install progress" max="100" value="${installState.percent}"></progress>`
            : ""
        }
      </div>
      <div class="setup-actions">
        <button
          type="button"
          class="btn-primary"
          data-action="install-core"
          ${busy || otherBusy ? "disabled" : ""}
        >
          ${iconSvg("cube")}
          <span>${busy ? `Installing (${installState.percent}%)` : "Install Latest AnotherLayer"}</span>
        </button>
        <button
          type="button"
          data-action="locate-al-run"
          ${busy ? "disabled" : ""}
        >
          ${iconSvg("folder")}
          <span>Locate existing file...</span>
        </button>
      </div>
    </section>
  `;
}

function renderStatusCard(): string {
  const { testRun, reports, bundleBusy } = store.get();
  const isRunning = testRun.phase === "running";
  const canBundle = hasBundleableReports() && !bundleBusy;
  const bundleFeedback = renderBundleFeedback();

  if (testRun.phase === "idle") {
    if (reports.length === 0) {
      return "";
    }
    const latest = reports[0];
    const isWarn = latest.statusLabel === "Warning" || latest.statusLabel === "Failed";
    return `
      <section class="status-card" aria-label="Latest saved report">
        <div class="flex status-card-main">
          <span class="seal ${isWarn ? "is-warn" : ""}">${iconSvg(isWarn ? "alert" : "check")}</span>
          <div class="grow">
            <h3 role="status">Latest report: ${esc(latest.fileName)}</h3>
            <p style="font-size: 13.5px;">${esc(latest.summary)}</p>
          </div>
          <div class="status-actions">
            <button type="button" class="btn-sm" data-action="export-reports-bundle" ${canBundle ? "" : "disabled"}>
              ${iconSvg("archive")}
              <span>${bundleBusy ? "Saving..." : "Save .zip bundle"}</span>
            </button>
            <button type="button" class="btn-sm" data-action="open-reports-folder">
              ${iconSvg("folder")}
              <span>Open reports folder</span>
            </button>
            <button type="button" class="btn-sm" data-action="goto-reports">
              ${iconSvg("reports")}
              <span>View all (${reports.length})</span>
            </button>
          </div>
        </div>
        ${bundleFeedback}
      </section>
    `;
  }

  const pct =
    testRun.total > 0 ? Math.min(100, Math.round((testRun.progress / testRun.total) * 100)) : 0;

  const sealClass =
    testRun.phase === "running"
      ? "seal is-running"
      : testRun.phase === "done"
        ? "seal"
        : "seal is-warn";
  const sealIcon =
    testRun.phase === "done" ? "check" : testRun.phase === "running" ? "clock" : "alert";

  const statusActions =
    testRun.phase === "running"
      ? `<button type="button" data-action="cancel-test">Cancel</button>`
      : testRun.phase === "done"
        ? `
          <div class="status-actions">
            <button type="button" class="btn-sm" data-action="export-reports-bundle" ${canBundle ? "" : "disabled"}>
              ${iconSvg("archive")}
              <span>${bundleBusy ? "Saving..." : "Save .zip bundle"}</span>
            </button>
            <button type="button" class="btn-sm" data-action="open-reports-folder">
              ${iconSvg("folder")}
              <span>Open reports folder</span>
            </button>
            <button type="button" class="btn-sm" data-action="copy-test-summary">
              ${iconSvg("copy")}
              <span>Copy summary</span>
            </button>
          </div>
        `
        : `
          <button type="button" class="btn-sm" data-start-test="${testRun.kind}">
            <span>Try again</span>
          </button>
        `;

  const logText = testRun.logs.length > 0 ? testRun.logs.join("\n") : "Waiting for runner output...";
  const presetMeta = getBenchmarkPresetMeta(testRun.preset);

  return `
    <section class="status-card" aria-label="Test status">
      <div class="flex status-card-main">
        <span class="${sealClass}">${iconSvg(sealIcon)}</span>
        <div class="grow">
          <h3 role="status">${esc(testRun.summaryTitle)}</h3>
          <p style="font-size: 13.5px;">
            ${
              isRunning
                ? testRun.kind === "benchmark"
                  ? `${esc(presetMeta.label)} (${esc(presetMeta.detail)}) · ${testRun.progress} of ${testRun.total} checks (${pct}%)`
                  : `${pct}% complete`
                : esc(testRun.summaryDetail)
            }
          </p>
        </div>
        ${statusActions}
      </div>
      ${testRun.phase === "done" ? bundleFeedback : ""}
      ${
        isRunning && testRun.kind === "soak"
          ? `<p class="status-hint">Soak samples update every 60 seconds (<code>[M00/30]</code> through <code>[M30/30]</code>). It is normal for the log to stay quiet between ticks.</p>`
          : ""
      }
      ${
        isRunning
          ? `<progress aria-label="Test progress" max="${testRun.total}" value="${testRun.progress}"></progress>`
          : ""
      }
      ${
        isRunning || testRun.phase === "failed"
          ? `
            <details class="run-log-details" ${isRunning ? "open" : ""}>
              <summary>Run log</summary>
              <pre class="run-log-box">${esc(logText)}</pre>
            </details>
          `
          : ""
      }
    </section>
  `;
}

export function renderTestsPage(): string {
  const { hardware, testRun, catalog, installState, benchmarkPreset } = store.get();
  const isRunning = testRun.phase === "running";
  const coreReady = hardware.alRunAvailable;
  const lbVersion = catalog.latest.layerbench.version || "0.4.1";
  const lbInstalling = installState.activeTool === "layerbench";
  const anyInstalling = installState.activeTool !== null;
  const presetMeta = getBenchmarkPresetMeta(benchmarkPreset);

  const presetPicker = `
    <div class="preset-picker">
      <div class="preset-track" role="radiogroup" aria-label="Benchmark preset">
        ${BENCHMARK_PRESETS.map((preset) => {
          const active = preset.id === benchmarkPreset;
          return `
            <button
              type="button"
              role="radio"
              aria-checked="${active ? "true" : "false"}"
              class="preset-option ${active ? "is-active" : ""}"
              data-benchmark-preset="${preset.id}"
              ${isRunning ? "disabled" : ""}
            >
              ${esc(preset.shortLabel)}
            </button>
          `;
        }).join("")}
      </div>
      <small class="preset-caption">${esc(presetMeta.label)}: ${esc(presetMeta.detail)}</small>
    </div>
  `;

  const benchAction = hardware.layerBenchFound
    ? `
      <div class="test-action-row">
        <button
          type="button"
          class="btn-sm"
          data-start-test="benchmark"
          ${isRunning || !coreReady || anyInstalling ? "disabled" : ""}
        >
          ${iconSvg("run")}
          <span>${esc(presetMeta.buttonLabel)}</span>
        </button>
      </div>
    `
    : `
      <div class="test-action-stack">
        ${
          lbInstalling
            ? `<div class="inline-install-status">
                <small>${esc(installState.message || "Downloading LayerBench...")}</small>
                <progress aria-label="LayerBench install progress" max="100" value="${installState.percent}"></progress>
              </div>`
            : ""
        }
        <div class="test-action-row">
          <button
            type="button"
            class="btn-sm btn-primary"
            data-action="install-layerbench"
            ${anyInstalling ? "disabled" : ""}
          >
            ${iconSvg("cube")}
            <span>${lbInstalling ? `Installing (${installState.percent}%)` : `Install LayerBench v${esc(lbVersion)}`}</span>
          </button>
          <button
            type="button"
            class="btn-sm"
            data-action="locate-layerbench"
            ${lbInstalling ? "disabled" : ""}
          >
            ${iconSvg("folder")}
            <span>Locate...</span>
          </button>
        </div>
      </div>
    `;

  return `
    <div class="page-inner">
      <div class="page-header">
        <div class="page-header-copy">
          <h1>Test your hardware</h1>
          <p>Start with Quick Check. You can run a longer test whenever you like.</p>
        </div>
        <span class="eyebrow">${esc(formatCoreBadge(catalog))}</span>
      </div>

      ${renderCoreSetupCard()}

      <div class="tests-grid">
        <article class="test-card test-card-quick">
          <span class="tile">${iconSvg("tests")}</span>
          <div>
            <div class="flex between">
              <h2>Quick Check</h2>
              <small>~1 min</small>
            </div>
            <p style="margin-top: 3px;">
              Check the GPU, Vulkan, audio, and input, then open a test window.
            </p>
          </div>
          <div class="test-file">
            ${iconSvg("reports")}
            <span class="mono-file">hardware-report.md</span>
          </div>
          <button
            type="button"
            class="btn-primary test-action"
            data-start-test="quick"
            ${isRunning || !coreReady || anyInstalling ? "disabled" : ""}
            title="${coreReady ? "Run Quick Check" : "Install AnotherLayer core first"}"
          >
            ${iconSvg("run")}
            <span>Quick Check</span>
          </button>
        </article>

        <article class="test-card">
          <div class="flex between">
            <span class="tile tile-bench">${iconSvg("cube")}</span>
            <small>${hardware.layerBenchFound ? esc(presetMeta.badge) : "Not installed"}</small>
          </div>
          <div>
            <h2>Benchmark</h2>
            <p style="margin-top: 4px;">
              Choose a preset and run LayerBench v${esc(lbVersion)} automatically.
            </p>
          </div>
          ${presetPicker}
          <div class="test-file">
            ${iconSvg("reports")}
            <span class="mono-file">${esc(presetMeta.reportFile)} + ${esc(presetMeta.screenshotFile)}</span>
          </div>
          ${benchAction}
        </article>

        <article class="test-card">
          <div class="flex between">
            <span class="tile tile-soak">${iconSvg("clock")}</span>
            <small>30 min</small>
          </div>
          <div>
            <h2>Memory Soak</h2>
            <p style="margin-top: 4px;">
              Run an optional endurance test to check graphics memory over time.
            </p>
          </div>
          <div class="test-file">
            ${iconSvg("reports")}
            <span class="mono-file">gpu-soak.json</span>
          </div>
          <div class="test-action-row">
            <button
              type="button"
              class="btn-sm"
              data-start-test="soak"
              ${isRunning || !coreReady || anyInstalling ? "disabled" : ""}
              title="${coreReady ? "Run 30-minute memory soak" : "Install AnotherLayer core first"}"
            >
              ${iconSvg("run")}
              <span>30-Min Memory Soak</span>
            </button>
          </div>
        </article>
      </div>

      ${renderStatusCard()}
    </div>
  `;
}

export function bindTestsEvents(root: HTMLElement): void {
  root.querySelectorAll<HTMLButtonElement>("[data-start-test]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const kind = btn.dataset.startTest as TestKind;
      await startHardwareTest(kind);
    });
  });

  root.querySelector('[data-action="install-core"]')?.addEventListener("click", () => {
    void startCoreInstall();
  });

  root.querySelector('[data-action="install-layerbench"]')?.addEventListener("click", () => {
    void startLayerBenchInstall();
  });

  root.querySelector('[data-action="locate-al-run"]')?.addEventListener("click", () => {
    void locateAlRunAndRefresh();
  });

  root.querySelector('[data-action="locate-layerbench"]')?.addEventListener("click", () => {
    void locateLayerBenchAndRefresh();
  });

  root.querySelector('[data-action="cancel-test"]')?.addEventListener("click", async () => {
    await api.cancelTest();
    activeUnlisten?.();
    activeUnlisten = null;
    store.update({
      testRun: {
        ...store.get().testRun,
        phase: "cancelled",
        summaryTitle: "Test cancelled",
        summaryDetail: "No new report was saved.",
      },
    });
  });

  root.querySelectorAll<HTMLButtonElement>("[data-benchmark-preset]").forEach((btn) => {
    btn.addEventListener("click", () => {
      if (store.get().testRun.phase === "running") return;
      const preset = btn.dataset.benchmarkPreset as BenchmarkPreset;
      store.update({ benchmarkPreset: preset });
    });
  });

  root.querySelector('[data-action="export-reports-bundle"]')?.addEventListener("click", () => {
    void runExportReportsBundle();
  });

  root.querySelector('[data-action="open-reports-folder"]')?.addEventListener("click", async () => {
    await api.openReportsFolder();
    store.update({ activeTab: "reports" });
  });

  root.querySelector('[data-action="goto-reports"]')?.addEventListener("click", () => {
    store.update({ activeTab: "reports" });
  });

  root.querySelector('[data-action="copy-test-summary"]')?.addEventListener("click", async () => {
    const { hardware, testRun } = store.get();
    const vramPart = hardware.vramGbLabel ? ` (${hardware.vramGbLabel})` : "";
    const summary = `${testRun.lastReportFile ?? "report"} · ${testRun.summaryTitle} · ${hardware.gpuName}${vramPart} · Vulkan ${hardware.vulkanVersion}`;
    const copied = await api.copyToClipboard(summary);
    if (copied) {
      store.showToast("Summary copied");
    } else {
      openModal({ title: "Copy summary", body: summary });
    }
  });
}

async function startHardwareTest(kind: TestKind): Promise<void> {
  if (store.get().testRun.phase === "running") return;
  if (!store.get().hardware.alRunAvailable) {
    store.showToast("Install AnotherLayer core (al-run) first");
    return;
  }
  activeUnlisten?.();
  activeUnlisten = null;

  const { benchmarkPreset } = store.get();
  const presetMeta = getBenchmarkPresetMeta(benchmarkPreset);
  const title =
    kind === "quick"
      ? "Quick Check in progress"
      : kind === "benchmark"
        ? `LayerBench (${presetMeta.label}) in progress`
        : "30-Min Memory Soak in progress";

  store.update({
    testRun: {
      phase: "running",
      kind,
      preset: benchmarkPreset,
      progress: 0,
      total: 102,
      summaryTitle: title,
      summaryDetail: "Starting...",
      logs: [
        `Starting ${title.replace(" in progress", "")}...`,
        ...(kind === "soak"
          ? ["Samples update every 60 seconds ([M00/30] through [M30/30]). Quiet pauses between ticks are normal."]
          : []),
      ],
      lastReportFile: null,
    },
  });

  activeUnlisten = await api.startTest(
    kind,
    {
      onProgress: (progress, total, line) => {
        const prev = store.get().testRun;
        if (prev.phase !== "running") return;
        const nextLogs = line ? [...prev.logs.slice(-60), line] : prev.logs;
        store.update({
          testRun: {
            ...prev,
            progress,
            total,
            logs: nextLogs,
          },
        });
      },
      onFinished: async (ok, summaryTitle, summaryDetail, reportFile) => {
        activeUnlisten?.();
        activeUnlisten = null;
        const prev = store.get().testRun;
        store.update({
          testRun: {
            ...prev,
            phase: ok ? "done" : "failed",
            progress: ok ? prev.total : prev.progress,
            summaryTitle,
            summaryDetail,
            lastReportFile: reportFile,
          },
        });
        const reports = await api.listReports();
        const cur = store.get();
        const synced = syncReportSelection(
          cur.reports,
          reports,
          cur.selectedReportFiles,
          cur.reportSelectionInitialized
        );
        store.update({ reports, ...synced });
      },
    },
    benchmarkPreset
  );
}
