# hba

**Let coding agents use your real browser: your logins, their own tabs.**

[![Release](https://img.shields.io/github/v/release/saatvik333/hba)](https://github.com/saatvik333/hba/releases/latest)
[![CI](https://github.com/saatvik333/hba/actions/workflows/ci.yml/badge.svg)](https://github.com/saatvik333/hba/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Linux-lightgrey)](#requirements)

Most browser tools for coding agents launch a fresh, logged-out Chromium instance, burn thousands of tokens loading MCP tool schemas, and move the cursor like a script. `hba` connects straight to the Chromium browser you already have open ([Helium](https://helium.computer/), Chrome, Chromium, Brave, Edge, Vivaldi, or Opera). Your agent works with your existing profiles and active sessions inside its own background tabs, while your tabs stay untouched.

```sh
hba open github.com/notifications     # opens a background tab in your profile: t5 https://github.com/notifications "Notifications"
hba snap -i -c                        # compact interactive tree with refs: - link "Inbox" [ref=e12]
hba click e12 -d                      # real mouse click; prints only what changed (URL, popups, dialogs, errors, diff)
hba fill 'internal:label="Search"i' 'is:open' --submit
hba close                             # closes the session's tabs and removes the hba tab group
```

## Why hba

A single 5.4 MiB Rust binary (`client` + persistent single-threaded `daemon`) keeps one DevTools WebSocket warm, so commands run in milliseconds without Node, Python, or a second browser process.

### Real browser, strict boundaries

`hba` attaches over a loopback DevTools port only after reading `/proc/net/tcp*` and `/proc/PID/fd` to verify that the port listens on loopback alone and belongs to your browser process and UID. Each agent runs in its own session (`-s NAME`), owns only the tabs it opens, and places them in a per-window `hba` tab group that disappears when the session ends. Your own tabs fail with `not in session` unless you hand one over with `hba tab use t42`, and `hba tab release` gives it back untouched.

### Built for real-profile safety

Driving a signed-in browser demands explicit guardrails. Everything is opt-in so zero-config use stays fast:

- `allowed_domains` and `blocked_domains` filter navigations and `Document` requests before the browser loads them.
- `deny_commands` blocks risky commands such as `cdp`, `cookies`, or `state`, including inside `hba run` batch scripts.
- `--boundaries` (`content_boundaries = true`) wraps page-derived text in random-nonce markers to separate untrusted page content from agent instructions.
- `fill --env VAR` and `type --env VAR` resolve credentials inside the short-lived client process so secrets stay out of command history and logs.

### Fast on latency, light on context

Warm `get url`, `text`, and `js` finish in 2 to 3 ms; `hba read` extracts clean article markdown in 4 to 7 ms while cutting full page snapshots by 81% (`shop.html` fixture); `snap -i -c` drops headings and broad landmarks to cut interactive snapshots by 45%; and `--no-settle` drops warm `click` to 49 ms and `fill` to 5 ms when chaining steps. Output stays bounded and spills long results to temporary files that expire after 24 hours.

### Human-paced on websites, invisible to page scripts

Clicks, typing, and single-choice `select` dispatch trusted CDP input events with curved mouse trajectories, off-center targets, and human keystroke timing on websites (instant on localhost and local files). Playwright's pinned page engine runs inside an isolated world with zero globals in the page heap, and `Runtime.enable` stays off on websites unless you explicitly run `hba console --on` or `hba js --world`.

### Full DevTools and extension workbench

Every session gets console and error capture, a network log with response bodies, request blocking and mocking, HAR recording, Chrome performance traces, CPU profiles, heap snapshots, JS/CSS coverage, web vitals, pixel-diff screenshots (`shot --diff`), device/network/geo emulation, cookies, storage, and Playwright storage-state import/export. Extension developers can load, reload, remove, inspect logs and errors, read `chrome.storage`, open popups as tabs, and evaluate inside service workers or content-script worlds from the shell.

## How it compares

Measured on Linux against headless Helium 0.22.4.1 (Chromium 158) across 3 runs of 30 rounds per command with `o200k_base` token counts. Every tool drove the same browser and fixture pages as an agent does (one CLI call or one MCP tool call per step).

| Metric | hba | agent-browser | playwright-cli | playwright-mcp | chrome-devtools-mcp | browser-use |
| --- | --- | --- | --- | --- | --- | --- |
| Uses your running signed-in browser | Yes | Attach only | Attach only | Attach only | Attach only | Attach only |
| Cold start (`connect + open`) | **206 ms** | 3,174 ms | 1,455 ms | 618 ms | 907 ms | 943 ms |
| Daemon / server RSS | **10.3 MiB** | 23.0 MiB | 128.8 MiB | 118.9 MiB | 145.8 MiB | 46.2 MiB |
| CPU per 100 commands | **0.21 s** | 0.66 s | 2.31 s | 1.92 s | 1.77 s | 0.69 s |
| Tokens to learn the tool | **1,975** | 4,175 | 3,863 | 5,438 | 8,593 | 2,764 |
| `click + observe` output | **731 tok** | 2,981 tok | 1,561 tok | 1,557 tok | 1,106 tok | 392 tok |
| Curved mouse moves before click | **6** (off-center) | 1 (center) | 1 (center) | 1 (center) | 1 (center) | 0 (center) |
| Globals injected into page | **None** | None | None | None | 4 globals | None (mutates title) |

In v0.3.0 on the same headless Helium fixture (`shop.html`), `--no-settle` brings warm `click` from 157 ms to **49 ms** and `fill` from 112 ms to **5 ms**, `snap -i -c` cuts interactive snapshots from 13,856 to **7,650 chars**, `hba read` extracts readable text in **5,137 chars** (down from 27,623 full snapshot chars), and [skill/SKILL.md](skill/SKILL.md) shrunk another 11.7% (7,042 bytes).

## Install

### Option 1: let your coding agent install it

Paste this into Claude Code, Codex, omp, or any shell-capable agent:

```
Fetch and follow the instructions at https://raw.githubusercontent.com/saatvik333/hba/main/AGENT-SETUP.md to set up hba for me.
```

It installs `hba`, enables loopback remote debugging for your browser (asking before restarting), links the skill at `~/.agents/skills/hba`, and verifies everything with `hba doctor`. Run it again to update.

### Option 2: prebuilt Linux x86_64 binary

Download `hba-x86_64-linux` (and optional `.sha256`) from the [latest release](https://github.com/saatvik333/hba/releases/latest):

```sh
curl -fsSL https://github.com/saatvik333/hba/releases/latest/download/hba-x86_64-linux -o ~/.local/bin/hba
chmod +x ~/.local/bin/hba
hba doctor
```

### Option 3: build from source (Rust 1.89+)

```sh
cargo install --git https://github.com/saatvik333/hba --locked
hba doctor
```

If cloning locally, link the skill so your agents discover `hba`:

```sh
mkdir -p ~/.agents/skills && ln -sfn "$PWD/skill" ~/.agents/skills/hba
```

## Workflows

### Fast research and form submission

```sh
hba --no-settle open https://news.ycombinator.com
hba read --max 6000                       # clean markdown-like text, no nav or boilerplate
hba --no-settle click 'text=Past' -d      # instant click + snapshot diff
hba close
```

### Visual regression check in two commands

```sh
hba open http://localhost:3000/pricing
hba shot baseline.png
# make your CSS change, then reload and diff:
hba reload && hba --json shot --diff baseline.png diff.png
```

### Locked-down agent on a signed-in profile

```sh
export HBA_ALLOWED_DOMAINS="github.com,*.github.com"
export HBA_DENY_COMMANDS="cdp,cookies,state"
hba --boundaries open https://github.com/settings/tokens
hba fill 'internal:label="Note"i' --env TOKEN_NOTE
hba close --keep                          # leave the tab open for you, out of the hba group
```

## Requirements

- Linux (endpoint verification reads `/proc`).
- A Chromium 150 or newer browser with loopback remote debugging:
  - **Helium (default, recommended)**: add `--remote-debugging-port=9222` to `~/.config/helium-browser-flags.conf` and restart Helium.
  - **Google Chrome**: set `browser = "chrome"` in `~/.config/hba/config.toml`. Chrome 136+ ignores `--remote-debugging-port` on its default profile, so turn on "Allow remote debugging for this browser instance" at `chrome://inspect/#remote-debugging` (approval mode). Click Allow once when `hba` connects; the daemon holds one pending request without stacking dialogs and stays alive while connected. Chrome displays its "controlled by automated test software" bar while connected (`navigator.webdriver` stays false). With a separate `--user-data-dir`, Chrome still accepts `--remote-debugging-port` on that command line.
  - **Chromium, Brave, Edge, Vivaldi, Opera, or `auto`**: set `browser = "auto"` (prefers a running browser with a live DevTools port, then the first installed binary) or name the browser directly. Custom Chromium forks can set `process` / `HBA_PROCESS`. Defaults for Chromium, Brave, Edge, Vivaldi, and Opera follow standard Linux paths and are untested outside Helium and Chrome.

`hba doctor` diagnoses the active mode and prints the exact fix when anything is missing. See [docs/configuration.md](docs/configuration.md#endpoint) for details.

## Commands

Run `hba --help` or `hba COMMAND --help` for full flags. A `TARGET` is a ref from the latest `snap` (`e5`, or `f1e3` inside an iframe) or any Playwright selector (`'#id'`, `'text=Save'`, `'role=button[name="Save"]'`, `'internal:label="Email"i'`, `'xpath=//a'`).

| Area | Commands |
| --- | --- |
| Navigate | `open`, `back`, `forward`, `reload` |
| Read | `snap` (`-i` interactive, `-c` compact, `-v` viewport, `-d` diff, `-S` subtree), `read`, `find`, `text`, `get`, `is` |
| Act | `click`, `hover`, `focus`, `fill` (`--env VAR`), `type` (`--env VAR`), `press`, `check`, `uncheck`, `select`, `upload`, `drag`, `scroll`, `mouse`, `wait`, `dialog`, `download` |
| Capture | `shot` (`-a` ref labels, `--diff BASELINE`, `--full`, `-e TARGET`), `pdf` |
| Tabs and sessions | `tabs`, `tab new/use/close/release/front`, `window`, `profiles`, `status`, `close` |
| DevTools | `console`, `errors`, `net` (`show`, `body`, `block`, `mock`, `unroute`, `har`), `perf` (`metrics`, `vitals`, `trace`, `profile`, `heap`, `coverage`), `devtools` |
| Environment | `emulate`, `cookies`, `storage`, `state`, `perms`, `clip` |
| Extensions | `ext` (`load`, `reload`, `rm`, `eval`, `logs`, `errors`, `popup`, `open`, `storage`, `sw`), `js --world EXT` |
| Escape hatches | `js`, `cdp`, `run` (batch commands in one call) |
| Browser and daemon | `browser launch/restart/endpoint`, `daemon status/stop`, `doctor` |

Global flags work on every command: `-s/--session`, `-p/--profile`, `-T/--tab`, `--json`, `--timeout`, `--no-settle`, and `--boundaries`. Exit code `1` means the command failed (errors usually name the next command to run); exit code `2` means bad usage.

## Sessions, tabs, and profiles

- **Sessions**: every command belongs to `-s NAME`, `$HBA_SESSION`, or the git root (or working directory) name. Parallel agents should pass distinct `-s` names. `hba close` closes the session's own tabs and releases adopted ones; `hba close --keep` leaves its tabs open for you. A session idle for `idle_minutes` (default 30) ends like `--keep`.
- **Tab groups**: agent tabs (popups included) sit in a per-window `hba` group and leave it automatically when closed, released, or idle. Grouping runs through a small helper extension (`~/.local/share/hba/extension`) loaded into the browser's last-used profile; other profiles can load it once via Load unpacked, or disable grouping with `tab_groups = false`.
- **Profiles**: new tabs choose the first match of `-p`/`$HBA_PROFILE`, the session's current profile, a `[workspaces]` directory rule, `default_profile`, or the browser's last-used profile.

## Configuration

`hba` works with zero config on Helium. Optional settings live in `~/.config/hba/config.toml` or `HBA_*` variables (browser selection, profile aliases, workspace rules, `settle_ms`, `humanize`, `tab_groups`, `allowed_domains`, `blocked_domains`, `deny_commands`, `content_boundaries`). See [docs/configuration.md](docs/configuration.md) and [docs/architecture.md](docs/architecture.md).

## Development

See [CONTRIBUTING.md](CONTRIBUTING.md) for build and test commands. The live integration suite launches a throwaway headless browser with isolated profile, config, runtime, and data directories and never touches your browser; it passes against Helium (158/159) and Chrome (156+). `HBA_TRACE=1` writes per-command timings to `$XDG_RUNTIME_DIR/hba/daemon.log`.

## License

Apache-2.0. `assets/playwright` holds pinned Playwright page-engine files (Apache-2.0, Microsoft); see [NOTICE](NOTICE).
