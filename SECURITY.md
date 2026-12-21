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

`hba` attaches to a running Chromium browser only after verifying through `/proc/net/tcp*` and `/proc/PID/fd` that the DevTools port listens on loopback only and belongs to your browser process and UID. Optional guardrails in `~/.config/hba/config.toml` and `HBA_*` variables add defense in depth:

- `allowed_domains` and `blocked_domains` filter navigations and `Document` requests.
- `deny_commands` blocks high-risk commands, including inside `hba run` batch scripts.
- `content_boundaries = true` (`--boundaries`) wraps page-derived text with random-nonce markers.
- `fill --env VAR` and `type --env VAR` resolve credentials in the client process instead of argv or daemon logs.
