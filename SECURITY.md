# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `0.1.x` | Yes (Public Alpha) |

## Reporting a Vulnerability

Please **do not** report security vulnerabilities through public GitHub issues.

Email full details (affected version, reproduction steps, OS, and environment) to:

- **Email:** [contact@anotherlayer.dev](mailto:contact@anotherlayer.dev)

You can expect an initial acknowledgment within **72 hours**, followed by a triage update once reproduced.

## Security Model Notes

- **No silent auto-downloads:** Updates to `AnotherLayer` core or the launcher require explicit user confirmation.
- **Plugins are opt-in and scoped:** No plugins are installed by default. Remote repository lookups only accept `github.com`, `gitlab.com`, and `codeberg.org` URLs (arbitrary websites are rejected), manifests are validated against AnotherLayer Plugin ABI v1, and SHA-256 digests and path-containment checks are enforced.
- **Safe Mode:** Users can launch any app (or open the launcher) with all plugins disabled.
- **Strict frontend CSP & minimal telemetry:** The Tauri window enforces `default-src 'self'` with no remote scripts. Anonymous usage stats are strictly **off by default** and inactive in alpha (never collecting app names, file paths, or usernames).
