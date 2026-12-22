<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/hero-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/hero-light.svg">
  <img alt="hba: your real browser with agent tabs isolated in an hba tab group" src="docs/assets/hero-light.svg" width="100%">
</picture>

<br><br>

[![Release](https://img.shields.io/github/v/release/saatvik333/hba?style=flat-square&color=2563EB)](https://github.com/saatvik333/hba/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/saatvik333/hba/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/saatvik333/hba/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-Apache--2.0-0D9488?style=flat-square)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.89%2B-475569?style=flat-square)](Cargo.toml)
[![Platform](https://img.shields.io/badge/platform-Linux-475569?style=flat-square)](#requirements)

<p><strong>Let coding agents use your real browser: your logins, their own tabs.</strong></p>

<p>
  <a href="#install">Install</a> &nbsp;&middot;&nbsp;
  <a href="#benchmarks">Benchmarks</a> &nbsp;&middot;&nbsp;
  <a href="#workflows">Workflows</a> &nbsp;&middot;&nbsp;
  <a href="#safety-for-real-profiles">Safety</a> &nbsp;&middot;&nbsp;
  <a href="#commands">Commands</a> &nbsp;&middot;&nbsp;
  <a href="#optional-add-on-hba-ai">Add-on</a> &nbsp;&middot;&nbsp;
  <a href="docs/architecture.md">Docs</a>
</p>

</div>

`hba` is a single 5.5 MiB Rust binary that connects straight to the Chromium browser you already have open ([Helium](https://helium.computer/), Chrome, Chromium, Brave, Edge, Vivaldi, or Opera). Your coding agent reuses your existing profiles and signed-in sessions inside its own background tabs, while your tabs stay untouched.

<br>

<table>
  <tr>
    <td width="50%" valign="top">
      <b>Your real browser and logins</b><br>
      No fresh, logged-out Chromium process to spawn or sign into. Works across Helium, Chrome, Chromium, Brave, Edge, Vivaldi, and Opera with zero Node or Python runtime.
    </td>
    <td width="50%" valign="top">
      <b>Strict tab isolation</b><br>
      Each agent session (<code>-s NAME</code>) owns only the tabs it opens inside a per-window <code>hba</code> tab group. Your own tabs return <code>not in session</code> unless you hand one over with <code>tab use</code>.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <b>Opt-in real-profile guardrails</b><br>
      Enforce <code>allowed_domains</code>, <code>blocked_domains</code>, and <code>deny_commands</code> before anything runs. Wrap untrusted page text with <code>--boundaries</code> and resolve secrets in the client via <code>--env VAR</code>.
    </td>
    <td width="50%" valign="top">
      <b>Fast execution, lean context</b><br>
      A warm daemon keeps one DevTools WebSocket open. Reads take 2 to 4 ms, <code>snap -i -c</code> cuts interactive trees by 45%, <code>read</code> cuts full snapshots by 81%, and <code>--no-settle</code> drops <code>fill</code> to 5 ms and <code>click</code> to 49 ms (measured on v0.3.0).
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <b>Human input, zero page globals</b><br>
      Actions dispatch trusted CDP events with curved mouse paths, off-center targets, and human keystroke timing on websites. Playwright's pinned page engine runs in an isolated world with <code>Runtime.enable</code> off by default on websites (auto-enabled on local pages).
    </td>
    <td width="50%" valign="top">
      <b>Full DevTools and extension workbench</b><br>
      Console and error logs, network capture with mocks and HAR export, traces, CPU profiles, heap snapshots, coverage, web vitals, <code>shot --diff</code>, and unpacked extension reload, logs, storage, and popup tabs.
    </td>
  </tr>
</table>

## Benchmarks

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/benchmarks-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/benchmarks-light.svg">
  <img alt="Benchmark charts comparing hba against agent-browser, playwright-cli, playwright-mcp, chrome-devtools-mcp, and browser-use" src="docs/assets/benchmarks-light.svg" width="100%">
</picture>

<sub>Measured on Linux against headless Helium 0.22.4.1 (Chromium 158), 3 runs of 30 rounds per command, with <code>o200k_base</code> token counts. Every tool drove the same browser and fixture pages as an agent does (one CLI call or one MCP tool call per step).</sub>

<details>
<summary><b>Full comparison table, v0.3.0 measurements, and v0.3.2 <code>hba ai</code> impact</b></summary>
<br>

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

In v0.3.0 on the same headless Helium fixture (`shop.html`):
- `--no-settle` brings warm `click` from 157 ms to **49 ms** and `fill` from 112 ms to **5 ms**.
- `snap -i -c` cuts interactive snapshots from 13,856 to **7,650 chars** (-45%).
- `hba read` extracts readable text in **5,137 chars**, down from 27,623 full snapshot chars (-81%).
- [skill/SKILL.md](skill/SKILL.md) shrunk 11.7% in v0.3.0 (7,042 bytes; **7,419 bytes** in v0.3.2 after adding `net clear`, `ext rm`, all 7 Chromium browsers, and `hba ai`).

In v0.3.2 with the optional [`hba ai`](addons/hba-ai/README.md) add-on (`github.com/saatvik333/hba`, free-tier `gemini-4-helium` + `gemini-decision-2`):
- `hba ai snap` cuts `snap -i -c` from 15,084 chars to **185 chars** (**-98.8%**).
- `hba ai read` cuts `read` from 9,554 chars to **870 chars** (**-90.9%**).
- `hba ai net` strips static assets locally and cuts `net` from 5,372 chars to **567 chars** (**-89.4%**).
- `hba ai gate` evaluates 4 yes/no page-state checks in **~594–877 ms** with **0 output tokens**.

</details>

## Install

### Option 1: let your coding agent install it

Paste this into Claude Code, Codex, omp, or any shell-capable agent:

```text
Fetch and follow the instructions at https://raw.githubusercontent.com/saatvik333/hba/main/AGENT-SETUP.md to set up hba for me.
```

It installs `hba`, enables loopback remote debugging for your browser (asking before restarting), links the skill at `~/.agents/skills/hba`, and verifies everything with `hba doctor`. Run it again to update.

### Option 2: prebuilt Linux x86_64 binary

Download `hba-x86_64-linux` (and optional `.sha256`) from the [latest release](https://github.com/saatvik333/hba/releases/latest):

```sh
mkdir -p ~/.local/bin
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

### Fast research and navigation

```sh
hba --no-settle open https://news.ycombinator.com
hba read --max 6000                       # clean article text, no nav or boilerplate
hba --no-settle click 'text=Past' -d      # instant click + snapshot diff
hba close
```

### Visual regression diff in two commands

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
hba close --keep                          # leave the tab open for you, outside the hba group
```

## Safety for real profiles

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/architecture-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/architecture-light.svg">
  <img alt="hba architecture: coding agent to hba CLI and daemon, through /proc loopback verification, into your real browser" src="docs/assets/architecture-light.svg" width="100%">
</picture>

<br>

- **Loopback and IPC verification**: `hba` reads `/proc/net/tcp*`, `/proc/PID/fd`, and `--user-data-dir` (when present) to verify the DevTools port listens on loopback only and belongs to your browser process and UID. The runtime directory (`0700`) and Unix socket (`0600`, `peer_cred()` UID check) stay private to your user, and `HBA_CDP` accepts loopback `ws://` hosts only.
- **Domain rules**: `allowed_domains` and `blocked_domains` filter explicit navigations (`open`, `back`, `forward`, `reload`, `cookies --url`, `perms grant --origin`) and `Document` requests (redirects, clicked links, iframes) via fail-closed CDP `Fetch` before the browser loads them.
- **Command policy**: `deny_commands` blocks risky commands such as `cdp`, `cookies`, `state`, or `ai`, including inside `hba run` batch scripts; invalid config files fail closed for all commands except `doctor`.
- **Prompt boundaries**: `--boundaries` (or `content_boundaries = true`) wraps page-derived and `hba ai`-compressed text in 128-bit CSPRNG random-nonce markers to separate untrusted content from agent instructions.
- **Client-side secrets**: `fill --env VAR` and `type --env VAR` resolve credentials in the short-lived client process so secret values stay out of shell history and logs, and `fill` suppresses echoing modified values for `--env` and `type="password"` inputs.

All policy controls are opt-in so zero-config use stays fast.

## Requirements

- Linux (endpoint verification reads `/proc`).
- Chromium 150 or newer with loopback remote debugging.
- **Helium (default, recommended)**: add `--remote-debugging-port=9222` to `~/.config/helium-browser-flags.conf` and restart Helium.

<details>
<summary><b>Chrome approval mode and other Chromium browsers</b></summary>
<br>

- **Google Chrome**: set `browser = "chrome"` in `~/.config/hba/config.toml`. Chrome 136+ ignores `--remote-debugging-port` on its default profile, so turn on "Allow remote debugging for this browser instance" at `chrome://inspect/#remote-debugging` (approval mode). Click Allow once when `hba` connects; the daemon holds one pending request without stacking dialogs and stays alive while connected. Chrome displays its "controlled by automated test software" bar while connected (`navigator.webdriver` stays false). With a separate `--user-data-dir`, Chrome still accepts `--remote-debugging-port` on that command line.
- **Chromium, Brave, Edge, Vivaldi, Opera, or `auto`**: set `browser = "auto"` (prefers a running browser with a live DevTools port, then the first installed binary) or name the browser directly. Custom Chromium forks can set `process` / `HBA_PROCESS`. Defaults for Chromium, Brave, Edge, Vivaldi, and Opera follow standard Linux paths and are untested outside Helium and Chrome.

`hba doctor` diagnoses the active mode and prints the exact fix when anything is missing. See [docs/configuration.md](docs/configuration.md#endpoint) for details.

</details>

## Commands

Run `hba --help` or `hba COMMAND --help` for full flags. A `TARGET` is a ref from the latest `snap` (`e5`, or `f1e3` inside an iframe) or any Playwright selector (`'#id'`, `'text=Save'`, `'role=button[name="Save"]'`, `'internal:label="Email"i'`, `'xpath=//a'`).

Global flags: `-s/--session`, `-p/--profile`, `-T/--tab`, `--json`, `--timeout`, `--no-settle`, `--boundaries`. Exit code `1` means the command failed (errors usually name the next command to run); exit code `2` means bad usage.

<details>
<summary><b>Full command reference</b></summary>
<br>

| Area | Commands |
| --- | --- |
| Navigate | `open`, `back`, `forward`, `reload` |
| Read | `snap` (`-i` interactive, `-c` compact, `-v` viewport, `-d` diff, `-S` subtree), `read`, `find`, `text`, `get`, `is` |
| Act | `click`, `hover`, `focus`, `fill` (`--env VAR`), `type` (`--env VAR`), `press`, `check`, `uncheck`, `select`, `upload`, `drag`, `scroll`, `mouse`, `wait`, `dialog`, `download` |
| Capture | `shot` (`-a` ref labels, `--diff BASELINE`, `--full`, `-e TARGET`), `pdf` |
| Tabs and sessions | `tabs`, `tab new/use/close/release/front`, `window`, `profiles`, `status`, `close` |
| DevTools | `console`, `errors`, `net` (`show`, `body`, `block`, `mock`, `unroute`, `clear`, `har`), `perf` (`metrics`, `vitals`, `trace`, `profile`, `heap`, `coverage`), `devtools` |
| Environment | `emulate`, `cookies`, `storage`, `state`, `perms`, `clip` |
| Extensions | `ext` (`load`, `reload`, `rm`, `eval`, `logs`, `errors`, `popup`, `open`, `storage`, `sw`), `js --world EXT` |
| Escape hatches | `js`, `cdp`, `run` (batch commands in one call) |
| Browser and daemon | `browser launch/restart/endpoint`, `daemon status/stop`, `doctor` |
| Optional Gemini add-on | `ai auth/snap/read/net/gate/compress` (requires `hba-ai`; see [addons/hba-ai](addons/hba-ai/README.md)) |

</details>

## Optional add-on: `hba ai`

Core `hba` stays zero-dependency and tiny. Install the optional Python 3.11+ stdlib-only [`hba-ai`](addons/hba-ai/README.md) add-on to connect your Gemini account (`hba ai auth login`) for `gemini-4-helium` output compression (89–99% smaller context) and `gemini-decision-2` page-state gates (0 output tokens). Free tier by default; opt in to paid models with `--paid` or `~/.config/hba/ai.toml`.

```sh
mkdir -p ~/.local/share/hba/addons
ln -sf "$PWD/addons/hba-ai/hba-ai" ~/.local/share/hba/addons/hba-ai
hba ai auth login
hba ai snap "find login button"
hba ai net --failed
hba ai gate --expect 'loaded>=0.7' --expect 'has_error<=0.2'
```

See [addons/hba-ai/README.md](addons/hba-ai/README.md) for installation, configuration, and `deny_commands` policy controls.

## Documentation and community

- [Architecture](docs/architecture.md): daemon lifecycle, isolated world, tab grouping, and security model.
- [Configuration](docs/configuration.md): `~/.config/hba/config.toml` and `HBA_*` environment variables.
- [Agent setup](AGENT-SETUP.md): repeatable installation prompt for coding agents.
- [Changelog](CHANGELOG.md): release history from v0.1.0 to v0.3.2.
- [Contributing](CONTRIBUTING.md): build, test, and live-suite instructions.
- [Security policy](SECURITY.md): private vulnerability reporting and security scope.
- [Code of conduct](CODE_OF_CONDUCT.md): community standards.

## License

Apache-2.0. `assets/playwright` holds pinned Playwright page-engine files (Apache-2.0, Microsoft); see [NOTICE](NOTICE).
