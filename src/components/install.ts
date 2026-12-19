import { api } from "../api";
import { openModal } from "./modal";
import { store } from "../state";

export async function startCoreInstall(options?: {
  auto?: boolean;
  targetVersionLabel?: string;
}): Promise<void> {
  const isAuto = options?.auto === true;
  if (store.get().installState.activeTool !== null) return;
  if (isAuto) {
    const snap = store.get();
    if (snap.testRun.phase === "running" || snap.appRun.phase === "running") {
      return;
    }
  }

  store.update({
    installState: {
      activeTool: "anotherlayer",
      percent: 5,
      message: isAuto
        ? "Auto-updating AnotherLayer Core..."
        : "Checking latest AnotherLayer release on GitHub...",
      error: null,
    },
  });

  try {
    const res = await api.installAnotherLayerCore(
      (progress) => {
        store.update({
          installState: {
            activeTool: "anotherlayer",
            percent: progress.percent,
            message: progress.message,
            error: null,
          },
        });
      },
      { requireSha256: isAuto }
    );

    const versionLabel = options?.targetVersionLabel || res.install.version || res.install.tag;
    const badge = res.install.sha256Verified ? " (SHA-256 verified)" : "";
    const autoNote = isAuto
      ? `Updated AnotherLayer Core to ${versionLabel}${badge}`
      : null;

    store.update({
      hardware: res.hardware,
      tools: res.tools,
      settings: res.settings,
      autoUpdateNote: autoNote ?? store.get().autoUpdateNote,
      installState: {
        activeTool: null,
        percent: 100,
        message: "",
        error: null,
      },
    });
    store.showToast(
      isAuto
        ? `Updated AnotherLayer Core to ${versionLabel}${badge}`
        : `Installed AnotherLayer ${res.install.tag}${badge}`
    );

    try {
      const refreshed = await api.checkForUpdates(res.settings.releaseChannel);
      store.update({ updateCheck: refreshed });
    } catch {
      // Keep previous status if offline right after install.
    }
  } catch (err) {
    const msg = String(err);
    store.update({
      installState: {
        activeTool: null,
        percent: 0,
        message: "",
        error: msg,
      },
    });
    if (isAuto) {
      store.showToast("Auto-update paused. You can update Core manually in Settings.");
    } else {
      openModal({
        title: "AnotherLayer install failed",
        body: msg,
      });
    }
  }
}

export async function startLauncherUpdate(): Promise<void> {
  if (store.get().installState.activeTool !== null) return;
  store.update({
    launcherUpdateNote: null,
    installState: {
      activeTool: "launcher",
      percent: 5,
      message: "Preparing Launcher update...",
      error: null,
    },
  });

  try {
    const res = await api.installLauncherUpdate((progress) => {
      store.update({
        installState: {
          activeTool: "launcher",
          percent: progress.percent,
          message: progress.message,
          error: null,
        },
      });
    });

    store.update({
      launcherUpdateNote: res.message,
      installState: {
        activeTool: null,
        percent: 100,
        message: "",
        error: null,
      },
    });
    store.showToast(
      res.shouldExit
        ? `Launcher v${res.version} verified. Updating now...`
        : `Launcher v${res.version} downloaded (SHA-256 verified)`
    );
  } catch (err) {
    const msg = String(err);
    store.update({
      launcherUpdateNote: null,
      installState: {
        activeTool: null,
        percent: 0,
        message: "",
        error: msg,
      },
    });
    openModal({
      title: "Launcher update failed",
      body: msg,
    });
  }
}

export async function startLayerBenchInstall(): Promise<void> {
  if (store.get().installState.activeTool !== null) return;
  store.update({
    installState: {
      activeTool: "layerbench",
      percent: 5,
      message: "Checking latest LayerBench release on GitHub...",
      error: null,
    },
  });

  try {
    const res = await api.installLayerBench((progress) => {
      store.update({
        installState: {
          activeTool: "layerbench",
          percent: progress.percent,
          message: progress.message,
          error: null,
        },
      });
    });

    store.update({
      hardware: res.hardware,
      tools: res.tools,
      settings: res.settings,
      installState: {
        activeTool: null,
        percent: 100,
        message: "",
        error: null,
      },
    });
    const badge = res.install.sha256Verified ? " (SHA-256 verified)" : "";
    store.showToast(`Installed LayerBench ${res.install.tag}${badge}`);

    try {
      const refreshed = await api.checkForUpdates(res.settings.releaseChannel);
      store.update({ updateCheck: refreshed });
    } catch {
      // Ignore refresh errors.
    }
  } catch (err) {
    const msg = String(err);
    store.update({
      installState: {
        activeTool: null,
        percent: 0,
        message: "",
        error: msg,
      },
    });
    openModal({
      title: "LayerBench install failed",
      body: msg,
    });
  }
}

export async function locateAlRunAndRefresh(): Promise<void> {
  const picked = await api.locateAlRun();
  if (!picked) {
    store.showToast("al-run selection cancelled");
    return;
  }
  const nextSettings = { ...store.get().settings, alRunPath: picked };
  store.update({ settings: nextSettings });
  const [hardware, tools] = await Promise.all([
    api.getHardwareStatus(),
    api.detectInstalledTools(),
  ]);
  store.update({ hardware, tools });
  store.showToast("AnotherLayer core located");
}

export async function locateLayerBenchAndRefresh(): Promise<void> {
  const picked = await api.locateLayerBench();
  if (!picked) {
    store.showToast("LayerBench selection cancelled");
    return;
  }
  const nextSettings = { ...store.get().settings, layerBenchPath: picked };
  const hw = store.get().hardware;
  store.update({
    settings: nextSettings,
    hardware: {
      ...hw,
      layerBenchFound: true,
      layerBenchPath: picked,
    },
  });
  const tools = await api.detectInstalledTools();
  store.update({ tools });
  store.showToast("LayerBench located");
}
