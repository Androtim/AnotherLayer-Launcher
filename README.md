# AnotherLayer Launcher (v0.1.0)

Standalone Tauri v2 desktop companion for [AnotherLayer](https://github.com/Androtim/AnotherLayer) and [LayerBench](https://github.com/Androtim/LayerBench) on Windows and Linux.

## What It Does

- **Tests:** Run a 1-minute hardware Quick Check (`al-run --quick-test`), launch the 102-check LayerBench suite, or run a 30-minute memory soak (`al-run --full-test`) with live progress and logs.
- **Run App:** Pick a Windows `.exe`, save per-app profiles (`LayerBench v0.4.1`, `Godot 4.8`), set memory targets and extra arguments, or launch in Safe Mode with all plugins disabled.
- **Plugins:** Inspect installed plugins in `plugins/`, toggle or uninstall in bulk, validate GitHub/GitLab/Codeberg URLs, verify `plugin.json` manifests (matching AnotherLayer ABI v1) and SHA-256 digests, and browse upcoming official plugins.
- **Reports:** View, copy GitHub summaries, delete, or open saved outputs in `reports/` (`hardware-report.md`, `layerbench-report.json`, `gpu-soak.json`, `layerbench_frame.png`), with direct links to [GitHub Issues](https://github.com/Androtim/AnotherLayer/issues/new/choose) and the [Fluxer community](https://fluxer.gg/MMCYhEF7).
- **Settings:** Switch Light/Dark/System theme, check GitHub Releases manually (updates never install silently), configure `al-run`, `reports/`, and `plugins/` paths, and manage Safe Mode and Privacy (anonymous stats are strictly off by default and inactive in alpha).

## Project Layout

- `src/`: Vite + TypeScript frontend (`pages/`, `components/`, `styles/`, `state.ts`, `api.ts`).
- `src-tauri/src/`: Modular Rust backend (`hardware`, `runner`, `plugins`, `reports`, `profiles`, `updater`).

## Development

```bash
npm.cmd install
npm.cmd run build
```

Rust backend checks:

```bash
cd src-tauri
cargo fmt --check
cargo test
```

## License

Dual-licensed under `MIT OR Apache-2.0`. See [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
