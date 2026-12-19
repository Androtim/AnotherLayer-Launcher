# AnotherLayer Launcher

Standalone Tauri v2 desktop companion for [AnotherLayer](https://github.com/Androtim/AnotherLayer) and [LayerBench](https://github.com/Androtim/LayerBench) on Windows and Linux.

> **Public Alpha (`v0.1.2`):** Prebuilt preview installers are published on [Releases](https://github.com/Androtim/AnotherLayer-Launcher/releases). The launcher itself is intentionally barebones; optional extras live in separate opt-in plugins.

> **How this project is built:** AnotherLayer Launcher is human-directed and developed with AI coding agents, backed by human review, community contributions, automated Windows and Linux builds, and visual UI verification.

## Links

- **Website & Progress Tracker:** https://anotherlayer.dev
- **Core Runtime (`AnotherLayer`):** https://github.com/Androtim/AnotherLayer
- **3D Benchmark (`LayerBench`):** https://github.com/Androtim/LayerBench
- **Community (Fluxer):** https://fluxer.gg/fOcwWoqR
- **Hardware Testing Guide:** https://github.com/Androtim/AnotherLayer/blob/main/docs/HARDWARE_TESTING.md

## What It Does

- **Tests:** Run a 1-minute hardware Quick Check (`al-run --quick-test`), launch the 102-check LayerBench suite, or run a 30-minute memory soak (`al-run --full-test`) with live progress and logs.
- **Run App:** Pick a Windows `.exe`, save per-app profiles, set memory targets and extra arguments, or launch in Safe Mode with all plugins disabled.
- **Plugins:** Inspect installed plugins in `plugins/`, toggle or uninstall in bulk, look up releases on GitHub, GitLab, or Codeberg (arbitrary websites are rejected), verify `plugin.json` manifests (AnotherLayer ABI v1) and SHA-256 digests, and browse upcoming official plugins (none installed by default).
- **Reports:** View, copy GitHub summaries, delete, or open saved outputs in `reports/` (`hardware-report.md`, `layerbench-report.json`, `gpu-soak.json`, `layerbench_frame.png`), with direct links to [GitHub Issues](https://github.com/Androtim/AnotherLayer/issues/new/choose) and the [Fluxer community](https://fluxer.gg/fOcwWoqR).
- **Settings:** Switch Light, Dark, or System theme, check GitHub Releases manually (updates never install silently), configure `al-run`, `reports/`, and `plugins/` paths, and manage Safe Mode and Privacy (anonymous stats are strictly off by default and inactive in alpha).

## Quick Start

1. Download the latest installer from [Releases](https://github.com/Androtim/AnotherLayer-Launcher/releases) (`.exe` / `.msi` on Windows, `.AppImage` / `.deb` on Linux).
2. Click **Install Latest AnotherLayer** on the **Tests** screen (or **Settings -> Core tools & paths**) to download the latest `al-run` release with SHA-256 verification. You can also install **LayerBench** in one click or click **Locate...** to point at an existing file.
3. Click **Quick Check** to run your first hardware report.

### Find reports after an upgrade

The default `reports` folder now lives in the launcher's local app data directory. This also applies if your saved settings still use `reports`. Click **Reports → Open folder** to see the current location.

The launcher leaves older files in the original `reports` folder. To view them in the launcher, enter that folder's full path in **Settings → reports/ folder**. Future benchmarks will also save their results there. To switch back to local app data, enter `reports`.

## Project Layout

- `src/`: Vite + TypeScript frontend (`pages/`, `components/`, `styles/`, `state.ts`, `api.ts`).
- `src-tauri/src/`: Modular Rust backend (`hardware`, `runner`, `plugins`, `reports`, `profiles`, `updater`).

## Development

```bash
npm install
npm run build
```

*(On Windows PowerShell with restricted script execution, use `npm.cmd` and `npx.cmd`.)*

Rust backend checks:

```bash
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

See [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), and [SECURITY.md](SECURITY.md) before opening a PR.

## Thanks & Credits

Thanks to everyone testing hardware, reporting bugs, and contributing across [AnotherLayer](https://github.com/Androtim/AnotherLayer/blob/main/CREDITS.md) and `AnotherLayer-Launcher`:

- **[@Duty188](https://github.com/Duty188)** - Resolved detected Windows `LayerBench.exe` paths across Run App and Tests, moved default `reports/` to local app data, added atomic report staging and failed-check previews, preserved native Linux LayerBench installs alongside Windows guest binaries, and verified both launch paths on Linux + RTX 4070 ([#2](https://github.com/Androtim/AnotherLayer-Launcher/pull/2), closing [#1](https://github.com/Androtim/AnotherLayer-Launcher/issues/1)).

## License

Dual-licensed under `MIT OR Apache-2.0`. See [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
