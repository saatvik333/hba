# Security policy

## Supported versions

| Version | Supported |
| --- | --- |
| 0.3.x | Yes |
| < 0.3.0 | No (please upgrade) |

## Reporting a vulnerability

Please report security issues privately through GitHub Security Advisories:

https://github.com/saatvik333/hba/security/advisories/new

Include:

- A description of the issue and its impact.
- Your `hba --version`, browser name and version, and Linux distribution.
- Steps to reproduce against a fixture page or local server.

Please do not share cookies, HAR files, auth tokens, or screenshots from a signed-in real profile. We aim to acknowledge new reports within 72 hours and coordinate a fix before public disclosure.

## Security model

`hba` attaches to a running Chromium browser only after verifying through `/proc/net/tcp*`, `/proc/PID/fd`, and `--user-data-dir` (when present) that the DevTools port listens on loopback only and belongs to your browser process and UID. When `HBA_CDP` is set, only loopback `ws://` hosts are accepted, and process ownership is not verified (`hba doctor` marks it unverified). Optional guardrails in `~/.config/hba/config.toml` and `HBA_*` variables add defense in depth:

- `allowed_domains` and `blocked_domains` filter explicit navigations (`open`, `back`, `forward`, `reload`, `cookies --url`, `perms grant --origin`) and `Document` requests (redirects, clicked links, iframes) via CDP `Fetch`, failing closed when interception cannot be installed; subresources and popups are not filtered by `Document` rules.
- `deny_commands` blocks listed top-level commands (including `ai` and lines inside `hba run` batch scripts). Broken config files fail closed for all commands except `hba doctor`.
- `content_boundaries = true` (`--boundaries`) wraps page-derived and `hba ai`-compressed output with 128-bit CSPRNG boundary markers.
- `fill --env VAR` and `type --env VAR` resolve credentials in the client process instead of argv or daemon logs, and `fill` suppresses echoing modified values for `--env` and `type="password"` inputs.
