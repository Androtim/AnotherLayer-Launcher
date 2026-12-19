import { api } from "../api";
import { openModal } from "./modal";
import { store } from "../state";

export async function startCoreInstall(): Promise<void> {
  if (store.get().installState.activeTool !== null) return;
  store.update({
    installState: {
      activeTool: "anotherlayer",
      percent: 5,
      message: "Checking latest AnotherLayer release on GitHub...",
      error: null,
    },
  });

  try {
    const res = await api.installAnotherLayerCore((progress) => {
      store.update({
        installState: {
          activeTool: "anotherlayer",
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
    store.showToast(`Installed AnotherLayer ${res.install.tag}${badge}`);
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
      title: "AnotherLayer install failed",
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
