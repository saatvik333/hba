# Changelog

All notable changes to `hba` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.2] - 2026-12-22

### Added
- Optional `hba ai` client-side dispatcher and stdlib-only `addons/hba-ai/` Gemini add-on (free-tier-first `gemini-4-helium` compression and `gemini-decision-2` state gates).
- Python syntax and unit-test checks for `addons/hba-ai` in CI, plus tag-vs-`Cargo.toml` version verification in the release workflow.
- Live domain-policy redirect and link-click interception test in `tests/live.rs`.

### Security
- Canonicalized `DomainPolicy` parsing (`blob:`/`view-source:` unwrap, IPv4/IPv6/punycode normalization), pre-`prepare()` policy attachment, fail-closed `routes::apply_locked` and `Config::load()`, and policy checks on `history`, `reload`, `cookies --url`, and `perms grant --origin`.
- Hardened IPC, endpoint, and artifact paths: `XDG_RUNTIME_DIR` 0700/ownership validation, `0600` socket + `peer_cred()` UID checks, loopback-only `HBA_CDP`, `--user-data-dir` cross-check, NUL-aware `switches()` parsing, `0600`/`0700` private permissions and symlink checks across locks/logs/artifacts/downloads/state, and CSPRNG 128-bit untrusted content boundary markers.
- Hardened `hba ai`: strict `ai.toml` validation, absolute-path/ownership/writability checks in `src/addon.rs`, `--` and `--flag=value` argument separation, bounded UTF-8 stdin/timeout handling, JSON shape/error validation, `$XDG_RUNTIME_DIR` temp screenshots with `SIGTERM` cleanup, and suppressed secret echoing on `fill --env` and password inputs.

### Fixed
- Resolved high- and medium-severity concurrency/lifecycle issues: `close_all_gate` AB-BA deadlock prevention, tracked `Undo::finish()` and browser relaunch background tasks, `Frame.generation` and prerender adoption guards, `permissions_gate` serialization, atomic private writes for PDFs/traces/HARs/heap snapshots, `InputGuard` release paths, detached-frame subtree cleanup, `console::reconsider` on failed `console --on`, `har_stop()` error accounting, and `groups.rs` sweep/timeout/disable handling.
- Incorporated source-tree digest into `HBA_BUILD_ID` (`build.rs`) and aligned Edge flags filename (`microsoft-edge-flags.conf`), `docs/configuration.md`, `docs/architecture.md`, `SECURITY.md`, `AGENT-SETUP.md`, `README.md`, `addons/hba-ai/README.md`, and `skill/SKILL.md`.

## [0.3.1] - 2026-12-22

### Added
- Flat-design light and dark SVG banners, benchmark charts, architecture diagram, and social preview card in `docs/assets/`.
- Repository governance and automation: `SECURITY.md`, `CODE_OF_CONDUCT.md`, `CHANGELOG.md`, GitHub issue and PR templates, Dependabot config, and a tag-triggered release workflow.

### Fixed
- Fixed skill symlink path in `AGENT-SETUP.md` (`hba-src/skill` instead of `hba/skill`).
- Patched `serde_json`, `serde`, and `pin-project-lite` lockfile versions to clear RustSec advisories and yanked crate warnings.
- Stabilized the live CI test after `--no-settle click` by waiting for URL navigation before checking `get url`.

### Changed
- Redesigned `README.md` around flat-design visual panels, collapsible reference tables, and verified metrics.
- Simplified flat SVG styling by removing thick accent bars from browser tabs, summary strip, and diagram boxes.
- Expanded `Cargo.toml` package metadata (`documentation`, `keywords`, `categories`).

## [0.3.0] - 2026-12-21

### Added
- Real-profile safety guardrails: `allowed_domains`, `blocked_domains`, `deny_commands`, `--boundaries` (`content_boundaries`), and client-side credential injection with `fill --env VAR` and `type --env VAR`.
- Broad Chromium browser discovery (`browser = "auto"`, Chromium, Edge, Vivaldi, Opera, and custom `process` / `HBA_PROCESS` override).
- `hba read` for clean article extraction (-81% chars vs full snapshot on `shop.html`).
- `snap -i -c` compact interactive snapshots (-45% chars on `shop.html`).
- `shot --diff BASELINE [OUT]` pixel-diff screenshots.
- `--no-settle` flag for instant multi-step flows (warm `fill` 5 ms, `click` 49 ms on `shop.html`).

### Changed
- Hardened daemon/client runtime and trimmed `skill/SKILL.md` to 7,042 bytes (-11.7%).
- Skipped unnecessary frame waits for hidden-tab screenshots.

## [0.2.0] - 2026-11-27

### Added
- Chrome and Brave support alongside Helium, including Chromium approval connection mode (`chrome://inspect/#remote-debugging`) without stacking dialogs.
- Per-window `hba` tab groups via helper extension (`tab_groups`).
- Wire headers and cookies recorded from CDP `Network` ExtraInfo events in HAR exports.
- `js --frame` parity with `js`: top-level `await`, no `eval`, CSP-safe execution, last-statement return value.

### Fixed
- Upgrading `hba` restarts an older daemon even when the new client adds commands.
- Tab numbers persist across daemon restarts.
- Launches the browser with the configured user data directory and keeps the debugging port on `browser restart`.
- `--timeout` applies as a single deadline across the whole command.
- Website `select` uses real key presses, capitals use Shift, and click targets are re-checked after the curved pointer path.
- `snap -d` only diffs snapshots taken with matching options.
- `pdf` no longer truncates an existing file on failure; timed-out `trace stop` cleans up; cancelled extension debugger attaches do not leak.
- Bounded console message length (16K chars), 24-hour temp output cleanup, and off-thread HAR writes.

### Changed
- `state load` replaces the site's cookies and each storage area listed in the file.
- `ext rm` refuses when the session profile is not the browser's last-used profile.
- `find --role` matches whole words and drops regex advertisement.
- Live test suite runs with `cargo test --test live -- --ignored` and runs in CI against Chrome.

## [0.1.0] - 2026-11-02

### Added
- Initial Rust CLI and persistent daemon architecture driving running Helium over loopback DevTools.
- Per-session tab isolation, accessibility snapshots with refs, trusted human-paced input, console/network/mock/HAR/performance/coverage DevTools commands, unpacked extension tools, and hidden-window screenshots.

[Unreleased]: https://github.com/saatvik333/hba/compare/v0.3.1...HEAD
[0.3.1]: https://github.com/saatvik333/hba/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/saatvik333/hba/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/saatvik333/hba/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/saatvik333/hba/releases/tag/v0.1.0
