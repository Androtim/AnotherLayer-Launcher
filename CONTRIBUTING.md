# Contributing to AnotherLayer Launcher

Thank you for helping improve AnotherLayer Launcher!

## Architecture Overview

- **Frontend (`src/`)**: Pure TypeScript + Vite with zero framework bloat. Each tab lives in `src/pages/` (`tests.ts`, `run.ts`, `plugins.ts`, `reports.ts`, `settings.ts`), shared UI pieces live in `src/components/`, and design tokens live in `src/styles/tokens.css`.
- **Rust Backend (`src-tauri/src/`)**:
  - `hardware/`: Parses `al-run --compat-report` output and maps GPU vendors to official driver pages.
  - `runner/`: Builds validated `al-run` arguments and manages child process lifecycles.
  - `plugins/`: Validates `plugin.json` against AnotherLayer ABI v1, enforces directory containment, checks SHA-256 digests, and restricts remote lookups to `https://` URLs on `github.com`, `gitlab.com`, and `codeberg.org`.
  - `reports/`: Reads and deletes saved files strictly inside `reports/`.
  - `profiles/`: Persists per-app launch profiles and launcher settings.
  - `updater/`: Manual GitHub Releases check (no silent downloads or background updates).

## Local Checks Before Opening a PR

1. Run TypeScript check and production build:
   ```bash
   npx.cmd tsc --noEmit
   npm.cmd run build
   ```
2. Run Rust formatting, lints, and tests:
   ```bash
   cd src-tauri
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```
3. Keep all copy honest, beginner-friendly, and free of em dashes.
