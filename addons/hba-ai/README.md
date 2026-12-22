# `hba-ai` (optional Gemini add-on for `hba`)

Connects `hba` to your Gemini account (via `gemini-api`) to cut large browser outputs before they hit an agent's context and run fast, zero-output-token page-state gates—while keeping core `hba` zero-dependency and tiny.

## Measured impact (`github.com/saatvik333/hba`)

| Command | Raw `hba` | `hba ai` | Reduction |
|---|---|---|---|
| `snap -i -c` | 71.7 ms · 15,084 chars | ~3.8–6.1 s · 185 chars | **-98.8%** |
| `read` | 6.5 ms · 9,554 chars | ~6.0 s · 870 chars | **-90.9%** |
| `net` | 3.9 ms · 5,372 chars | ~4.6 s · 567 chars | **-89.4%** |
| `gate` (`gemini-decision-2`) | — | **~594–877 ms** · 109 chars | **0 output tokens** |

Use bare `hba` for fast targeted reads/clicks; use `hba ai` for large/noisy pages, logs, or state-gating loops.

## Install

1. Install the add-on (Python 3.11+ stdlib only, zero extra packages):

   ```sh
   mkdir -p ~/.local/share/hba/addons
   ln -sf "$(pwd)/addons/hba-ai/hba-ai" ~/.local/share/hba/addons/hba-ai
   chmod +x addons/hba-ai/hba-ai
   ```

   `hba ai` searches `$HBA_AI_BIN`, next to the `hba` binary, `~/.local/share/hba/addons/hba-ai`, then `$PATH`.

2. Connect your Gemini account:

   ```sh
   # Install gemini-api CLI if needed:
   curl -fsSL https://raw.githubusercontent.com/google-gemini/gemini-api-cli/main/scripts/install.sh | bash

   hba ai auth login
   hba ai auth status
   ```

## Commands

```sh
hba ai auth [login|status|logout]
hba ai net [query] [--failed] [--filter TEXT] [--keep-static]
hba ai snap [goal]
hba ai read [question]
hba ai compress [instruction]
hba ai gate [KEY=QUESTION ...] [--shot] [--diff BASELINE] [--expect 'KEY>=0.7']
```

Global `hba` flags (`-s`, `-p`, `-T`, `--json`, `--timeout`, `--no-settle`, `--boundaries`) forward automatically from `hba -s work ai snap ...`.

## Configuration (`~/.config/hba/ai.toml`)

Defaults strictly to free tier (`gemini-4-helium` + `gemini-decision-2` with automatic fallback on 503/429). `fallback_models = []` disables retries. Paid models are blocked unless you opt in with `--paid` or `tier = "paid"`.

```toml
tier = "free" # or "paid"
model = "gemini-4-helium"
decide_model = "gemini-decision-2"
fallback_models = ["gemini-4-helium", "gemini-3.1-flash-lite", "gemini-3.5-flash-lite", "gemini-4-hydrogen"]
```

Environment overrides: `HBA_AI_BIN`, `HBA_AI_TIER`, `HBA_AI_MODEL`, `HBA_AI_DECIDE_MODEL`.
To disable the add-on completely via policy, add `"ai"` to `deny_commands` in `~/.config/hba/config.toml`.
