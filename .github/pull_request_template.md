## Summary

<!-- Describe what this PR changes and link any related issue. -->

## Checklist

- [ ] `cargo fmt --check` passes
- [ ] `cargo clippy --all-targets --locked -- -D warnings` passes
- [ ] `cargo test --locked` passes
- [ ] Live suite (`cargo test --test live -- --ignored`) passes if browser-facing code changed
- [ ] Stealth invariants preserved: no `Runtime.enable` or `Log.enable` on websites, isolated world only, real input
- [ ] Docs and `skill/SKILL.md` updated if CLI behavior or flags changed
- [ ] No real-profile logs, HAR files, cookies, or screenshots included
