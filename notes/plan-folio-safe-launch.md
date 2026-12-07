# Plan: Folio-safe `tsk launch` (and honest failure UX)

## Goal

Make `tsk launch folio.desktop` (Omarchy menu / Walker) open Folio the same way a direct `uwsm-app -- folio` does, and ensure launch failures remain user-visible via the existing notification path — without silent retries that hide the real failure mode.

## Principles

1. **Generalize; do not special-case Folio.** Prefer the parsed desktop `Exec` argv under `uwsm-app` whenever we already have it. That path keeps a real app process under `watch-launch`; `gtk-launch` exits 0 immediately after spawning Folio, so the watcher treats success and Folio never sticks. Detect file explorers via desktop `Categories=FileManager` (not by app name).
2. **Upstream before workaround.** Omarchy’s menu uses `gtk-launch` for ID resolution. tsk already parses the `.desktop` file into `argv` for that reason (uwsm rejects some Exec lines). Prefer that authoritative argv; only fall back to `gtk-launch <id>.desktop` when argv is empty.
3. **Context folder for file managers only.** When launching a FileManager and the caller did not already pass a path/URI, append the current tsk context folder (`WalkerLaunchContext.cwd` — task `repo_path`, else `$HOME`). Other app kinds keep process cwd/env only; do not invent path args for them.
4. **No silent fallbacks.** Do **not** “retry with uwsm-app” after a false-success `gtk-launch` exit. That would paper over the bug. Keep `notify-send` on non-zero early exit (already implemented). Fixing the launch command makes that path honest again for Folio-like apps.
5. **One concern.** Launch argv selection + FileManager path injection + test updates only. No menu-plugin reinstall, no packaging bump unless needed to verify locally.

## Evidence (already reproduced)

| Command under `tsk walker watch-launch` | Folio window? |
|-----------------------------------------|---------------|
| `folio` | Yes |
| `uwsm-app -- folio` | Yes |
| `uwsm-app -- gtk-launch folio.desktop` (current `tsk launch`) | No |

`walker_watch_launch` only notifies when the watched process exits **non-zero**. `gtk-launch` exits **0**, so there is no notification today.

## Work

1. **Change `uwsm_passthrough_command`** in `crates/tsk-core/src/walker.rs` so that non-empty `target.argv` wins over `gtk_launch`. Keep `gtk-launch <id>.desktop` only when argv is empty (desktop id with no usable Exec).
2. **FileManager context path:** if `Categories` includes `FileManager` and `args_after_program` is empty, append `ctx.cwd` to argv before spawn (so Folio opens the task checkout, not Home).
3. **Update unit tests** for argv-over-gtk-launch, empty-argv gtk-launch fallback, and FileManager path injection helpers.
4. **Verify locally** (dev binary): `cargo test -p tsk-core walker::` and manual `tsk launch folio.desktop` shows Folio on the task folder; broken launches still notify.

## Out of scope

- Re-cloning / rewriting `jsimonrichard.menu` (already calls `tsk launch`; fixing tsk is enough).
- Changing Omarchy stock `AppLibrary.launch`.
- Silent retry / dual-launch fallback chains.
- Pacman package publish (local build/install only if you ask).

## Success criteria

1. `tsk launch folio.desktop` leaves a Folio window (`class: folio`) within ~2s, opened on the current task/context folder when no path was passed.
2. `cargo test -p tsk-core` passes for walker unit tests.
3. A launch that actually fails early (non-zero) still shows a `notify-send` “Failed to launch …” notification.
4. No Folio-named branch in the launch code; FileManager detection uses desktop categories.
