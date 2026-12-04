# Contributing to orcux

Small and fast on purpose: two dependencies (`ratatui`, `vt100`), no framework. A change that keeps it so is easy to merge.

## Set up

You need Rust (stable), git and tmux (3.3 or later; the tests skip what needs it if it is missing).

```sh
cargo build --release     # target/release/orcux
cargo test                # on tmux
ORCUX_ENGINE=own cargo test   # on orcux's own engine
cargo clippy --all-targets --locked -- -D warnings
```

CI runs those on Linux and macOS, plus the speed tests. A warning from clippy fails it.

If you touch the loops of `src/tui.rs`, `src/control.rs`, `src/window.rs` or `src/mux/`, also run:

```sh
cargo test --release --test perf -- --ignored --nocapture
```

If the numbers change, update `docs/speed.md`, the README and `site/index.html`.

## Send a change

1. Fork, then branch from `master`. One topic per branch.
2. Commit messages in English, in the imperative (`Add a file finder`). One commit per finished piece.
3. Open the pull request against `master` and say what changed and how you tried it.
4. Wait for CI to be green.

## House rules

- **User-facing text** lives in `src/i18n/` (`en`, `es`). Add a field to `Text` and use `tr().field`: a missing translation does not compile. Never write a literal elsewhere.
- **New command or shortcut**: add it to the `commands` table in every language, so `orcux help` and the `?` dialog show it.
- **Docs**: the README stays ultra short (pitch, install, three keys). Everything else goes in `docs/guide.md`.
- **Dependencies**: do not add one without a very good reason.
- **Simplifications on purpose** are marked with a `ponytail:` comment.
- `CLAUDE.md` has the architecture and the traps already paid for (tmux formats, control mode, locks). Read the part about the file you touch.

## Testing without touching your real tmux

Tests use an isolated HOME and tmux server. If you try things by hand, do the same, and **run `unset TMUX TMUX_PANE ORCUX_MUX` before any `tmux kill-server`**: it would kill your own server otherwise. The recipe is at the end of `CLAUDE.md`.
