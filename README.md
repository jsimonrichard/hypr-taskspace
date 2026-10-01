# Hypr Taskspace

Task-centric Hyprland control plane. Each task gets its own **taskspace** with named workspaces (`auth-fix-1`, `auth-fix-2`, …). The **default** (host) taskspace uses plain Hyprland workspaces **`1`–`10`** for everyday work.

Keybinds call `tsk` on your PATH. **Hyprland bindings** shown in this doc match the shipped Omarchy Lua (`omarchy.lua`) that `tsk install omarchy` `dofile`s from `~/.config/hypr/bindings.lua`; non-Omarchy Hyprland can still source `bindings.conf`. Runtime state lives in `~/.local/share/tsk/`. Templates live under `/usr/share/tsk/` (pacman) or `~/.local/share/tsk/` (cargo / from source).

## Prerequisites

- Hyprland (`hyprctl` on PATH)
- Rust toolchain — only if building from source ([rustup](https://rustup.rs/))

Optional:

- `distrobox` + Podman (or Docker) — **experimental** per-task container isolation (`tsk task new … --container`)

## Install

| | Pacman | Cargo / from source |
|---|--------|---------------------|
| CLI | `/usr/bin/tsk` | `~/.cargo/bin/tsk` |
| Share templates + Omarchy plugin | `/usr/share/tsk/` | `~/.local/share/tsk/` via script |
| Runtime data | `~/.local/share/tsk/` | same |
| systemd | packaged unit | `scripts/install-systemd.sh` |

**Arch (pacman):**

```bash
cd packaging/arch && makepkg -si
systemctl --user enable --now tskd.service
```

After the AUR package is published: `yay -S hypr-taskspace` (see [docs/packaging.md](docs/packaging.md)).

Then run `tsk install omarchy` (Lua bindings + bar plugin + overlay + menu launch prefix). Use `tsk install omarchy --tui` to keep the bar widget but open the ratatui TUI from **SUPER+Tab** and the task label. Non-Omarchy Hyprland can source `/usr/share/tsk/hypr/bindings.conf` and optionally merge Waybar snippets under `/usr/share/tsk/waybar/`.

**Cargo / from source:**

```bash
cargo install --path crates/tsk-cli
scripts/install-user-share.sh
scripts/install-systemd.sh
```

Wire Hyprland to `~/.local/share/tsk/` the same way (`tsk install omarchy` on Omarchy).

**Omarchy** (Lua bindings, `tsk.taskspace` bar widget, cloned menu → `tsk launch`):

```bash
tsk install all                      # Omarchy + Chromium, whichever are present
# or individually:
tsk install omarchy                  # overlay control UI (default)
# tsk install omarchy --tui          # ratatui TUI instead
tsk install chromium
tsk doctor
```

Full steps, config examples, and uninstall: **[docs/install.md](docs/install.md)** · packaging paths: **[docs/packaging.md](docs/packaging.md)**

## Daily use

### Task manager

On **Omarchy**, **SUPER+Tab** and the bar task label open the control UI chosen at install time. `tsk install omarchy` (the default) toggles a modal `tsk.taskspace` overlay (exclusive keyboard focus, click-scrim to dismiss). A second press closes it instead of opening another window. Type to filter, arrows to move, **Enter** to switch a task, restore an archived one, or open New Task with the selected repo, **Esc** to dismiss. **Tab** or **←/→** cycle Tasks / Archived / Repos. **Alt+N** creates a task (or opens the desktop folder picker to register a repo), **Alt+S** forks from the selected linked task via `tsk task fork` (optional **Write HANDOFF**, optional **Chat only**), **Alt+E** renames, **Alt+D** archives or unregisters, **Alt+Shift+D** deletes, **Alt+R** restores. `tsk install omarchy --tui` keeps the bar widget and opens the floating ratatui window instead.

The **ratatui** TUI is still there for creating, renaming, and archiving tasks, and as the fallback when the overlay is not installed.

**Open it:**

| Method | Command / binding |
|--------|-------------------|
| Hyprland keybind | **SUPER+Tab** (`tsk task tui-launch` — overlay or TUI from the Omarchy install choice) |
| Omarchy bar | click the task label (same overlay toggle) |
| Waybar (legacy) | click the task label |
| Overlay / TUI window | `omarchy-shell shell toggle tsk.taskspace` or `tsk task tui-launch` |
| Current terminal | `tsk task tui` |

On Omarchy, **SUPER+Tab** and the bar call `tsk task tui-launch`, which opens the overlay after `tsk install omarchy` or the floating TUI after `tsk install omarchy --tui`. Set `TSK_TASK_TUI=terminal` to force the floating `org.tsk.task-tui` window for one shot. `tsk task tui` always runs in the current terminal.

**Panels** — use **Tab** / **Shift+Tab**, or **h** / **l** / arrow keys to move between:

| Panel | Purpose |
|-------|---------|
| **Tasks** | Active tasks grouped by repo, plus **host → default taskspace** at the top |
| **Repos** | Registered git/jj checkouts used when creating tasks |
| **Archived** | Archived tasks (restore or delete) |

The current task is marked with **●**. Select **default taskspace** under **host** and press **Enter** to return to everyday Hyprland workspaces `1`–`10` (same as **SUPER+H** when using the default bindings).

**Tasks panel**

| Key | Action |
|-----|--------|
| ↑ / ↓ or **j** / **k** | Move selection |
| **Enter** | Switch to selected task (or default taskspace) |
| **n** | New task |
| **e** | Rename selected task label |
| **d** | Archive selected task |
| **D** | Delete selected task (with confirmation) |
| **R** | Refresh list |
| **q** / **Esc** | Quit |

**Archived panel** — **r** restore, **e** rename, **D** delete; other keys same as Tasks (except **d** / **n**).

**Repos panel**

| Key | Action |
|-----|--------|
| **n** | Browse directories and register a checkout at the current path (**Ctrl+Enter** / **Ctrl+y** to register) |
| **d** | Remove selected repo from the registry |
| **R** | Refresh |

**New task flow** — **n** on Tasks → pick a registered repo or **No repo (scratch workspace)** → enter a name → optionally toggle **worktree** (linked repos) and **Distrobox isolation** with **Space** → **Tab** between fields → confirm. Container tasks show setup progress in the TUI; on success the TUI switches to the new task and closes.

Creating, switching, and archiving tasks requires `tskd` to be running (`systemctl --user status tskd.service`). The TUI shows a warning banner when the daemon is down.

### CLI

Most task operations are also available from the CLI. Short aliases are listed in `tsk --help` (for example `tsk t s` is `tsk task switch`):

```bash
tsk task new my-feature              # git/jj from cwd (or scratch if none)
tsk task new notes --scratch         # empty workspace under the task home
tsk task new fix --repo-path /path/to/checkout
tsk task new main --no-worktree      # use the main checkout (no worktree)
tsk task new followup --from-current # fork from this checkout's HEAD / jj @
tsk task new hotfix --from main      # explicit git commit-ish or jj revset
tsk task new next --from-workspace t231590d8
tsk task new iso --container         # experimental Distrobox isolation
tsk task new followup --from-current --handoff ./HANDOFF.md
tsk task fork followup               # sibling from current checkout (@ / HEAD)
tsk task fork chatty --no-worktree   # same checkout, new task (chat-only)
tsk task fork next --goal "…" --success "1. …" --open-editor
tsk task handoff                     # print workspace/HANDOFF.md path
tsk task handoff --validate          # fail closed if missing/invalid
tsk task instruct --from ./brief.md  # write/replace HANDOFF.md
tsk checkout add review              # sibling worktree / jj workspace in this task
tsk checkout add review --from main  # optional git commit-ish or jj revset
tsk task list
tsk task list --json                 # includes goal + last_active_at
tsk task switch my-feature
tsk task rename my-feature "Auth Fix v2"
tsk task archive my-feature
tsk task restore my-feature
tsk task terminal                    # shell in the task checkout (Distrobox when --container)
tsk task editor                      # Cursor/VS Code (Distrobox when isolation is on)
tsk task browser                     # browser (Distrobox when isolation is on)
```

Linked checkouts default to `trunk()`/`main` (jj) or the source `HEAD` (git). `--from-current` uses the checkout you are in (the current task workspace, or a git/jj root tsk can detect). If cwd is not a repo but `TSK_TASK_ID` is set, that task's checkout is used. `--from` is a git commit-ish or jj revset (including `workspace@`). `--from-workspace` names a jj workspace or another tsk task of the same repo.

`HANDOFF.md` is the structured task contract at `~/tsk-tasks/<id>/workspace/HANDOFF.md` (sibling to a linked repo folder; inside the workspace for scratch). Required sections: Goal, Scope, Out of scope, Success criteria, Constraints. Principles and Handoff notes are optional. Agents see the path as `TSK_HANDOFF` when the file exists. Freeform notes stay in `.tsk/AGENT_NOTES.md`. The Omarchy overlay **Alt+S** Split can fork with or without writing a HANDOFF.

Install Cursor/Claude skills that teach agents to read that handoff and call tsk:

```bash
tsk install agents          # link share/skills into ~/.cursor and ~/.claude
tsk install agents --force  # refresh stale links
```

Skills live at checkout `share/skills/` (or `/usr/share/tsk/skills` when packaged). Override the share root with `TSK_SHARE_DIR` or `--share-dir`. Skills: **read-handoff**, **use-tsk-cli**.

There is **experimental** support for container isolation with Distrobox: pass `--container` on the CLI or enable **Distrobox isolation** in the new-task form. Terminals, editor, and browser then launch via `distrobox enter`. Image defaults live under `[distrobox]` in `~/.config/tsk/config.toml`.

Task homes live under `~/tsk-tasks/<id>/`. Linked checkouts are at `~/tsk-tasks/<id>/workspace/<repo-name>` (scratch tasks use the `workspace/` directory itself). `tsk checkout add <suffix>` creates another git worktree / jj workspace in the same task (`…/workspace/<repo>-<suffix>`, named `<task-id>-<suffix>`), forking from the current checkout unless `--from` is set. Optional checkout settings live in `.tsk/repo.toml` (hooks, `[browser].default_tabs`, and opt-in `copy_local` for seeding local files such as `.env` into new checkouts — see **[docs/cursor.md](docs/cursor.md)**).

On create/restore, tsk runs `.tsk/on-start.sh` (opens the editor via `tsk task editor` by default). See **[docs/cursor.md](docs/cursor.md)**.

```bash
tsk repo add                         # register cwd
tsk repo list
tsk repo root                        # detected git/jj root for cwd
```

### Keybindings (Hyprland)

These match the defaults in `share/hypr/omarchy.lua` (Omarchy) and `share/hypr/bindings.conf` (legacy Hyprland `.conf`). `tsk install omarchy` `dofile`s the Lua file from `~/.config/hypr/bindings.lua` after unbinding Omarchy workspace and browser keys. Pacman and manual installs use the same templates from `/usr/share/tsk/hypr/` or `~/.local/share/tsk/hypr/`; remap freely. Omarchy **SUPER+Tab** is `tsk task tui-launch` (overlay or TUI from the install choice); other default commands stay `tsk workspace switch 3`, `tsk launch chromium.desktop`, and so on.

| Action | Default binding |
|--------|---------|
| Task manager | **SUPER+Tab** (or bar task label) |
| Workspace 1–9 / 10 in current taskspace | **SUPER+1..9**, **SUPER+0** |
| Move window to workspace 1–10 | **SUPER+Shift+1..9 / 0** |
| Previous / next workspace | **SUPER+[** / **SUPER+]** (also trackpad swipe) |
| Default / host taskspace | **SUPER+H** or TUI → **host → default taskspace** |
| Task-aware terminal | **SUPER+Return** |
| Editor / browser (task) | **SUPER+E** / **SUPER+B** |
| Chromium via `tsk launch` | **SUPER+Shift+B**, **SUPER+Shift+Return** |
| Chromium private | **SUPER+Shift+Alt+B** |

Default and task taskspaces both use **10** slots so keybinds feel the same. Change the count with `workspace_count` under `[default]` in `~/.config/tsk/config.toml`.

**SUPER+Space** Apps on Omarchy go through a cloned `omarchy.menu`. The clone lists desktop entries even when Omarchy leaves `shell.appLibrary` unset on third-party plugins, and its app-launch line calls `tsk launch <id>.desktop` (not Walker). Omarchy menu updates require re-running `tsk install omarchy`, which restarts the shell so the keepLoaded clone loads the new QML.

Chromium in a taskspace (`tsk launch chromium.desktop`, **SUPER+B**, or `tsk task browser`) uses the **host profile** so extensions and logins (password manager, etc.) are shared. Set `isolate_profile = true` under `[browser]` for a blank per-task `--user-data-dir`. Tabs that actually belong to the task (Hyprland window on that task's workspace) are snapshotted automatically; the next Chromium launch with no window reopens that snapshot, including after archive/restore. A new taskspace with no snapshot opens `[browser].default_tabs` from `.tsk/repo.toml` if set, otherwise the repo's browse page (from `url` or the git/jj remote), otherwise a single new tab.

### Useful commands

```bash
tsk doctor
tsk status
tsk taskspace default                # same as SUPER+H (default bindings)
tsk windows                          # list windows + task association
tsk windows restore                  # move windows back to home workspaces
tsk daemon status
```

## Troubleshooting

```bash
tsk doctor
tsk taskspace default
systemctl --user status tskd.service
hyprctl reload                       # after changing Lua or Hypr source lines
```

If the Omarchy bar widget or overlay is stale, run `omarchy-shell shell call tsk.taskspace refresh` (or `tsk doctor`). Waybar CFFI is optional/legacy for non-Omarchy Hyprland.

## More documentation

| Doc | For |
|-----|-----|
| [docs/install.md](docs/install.md) | Production install, Omarchy plugin / Lua / launch intercept |
| [docs/packaging.md](docs/packaging.md) | Arch package layout and AUR notes |
| [docs/dev.md](docs/dev.md) | Developing tsk itself (dev session, e2e) |
| [docs/cursor.md](docs/cursor.md) | Cursor / on-start hooks |
