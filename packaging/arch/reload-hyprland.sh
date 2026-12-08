#!/bin/bash
# hyprctl reload, tskd restart, and Omarchy plugin refresh after a tsk
# package transaction. Invoked as root from the alpm PostTransaction hook.
#
# Plugin files are copied even when the shell cannot restart. A locked
# session (or any other `omarchy restart shell` failure) fails this hook
# with a warning — the package is already installed, but the running
# overlay is still the previous QML.
#
# Also heals a named-vs-numeric workspace split: legacy `workspace name:N`
# created a second workspace whose name is the digit string "N" (negative
# id) while Lua/0.57 dispatch focuses the real numeric workspace N. Keybinds
# then look empty. See heal_named_numeric_workspaces below.

shopt -s nullglob

if ! command -v hyprctl >/dev/null 2>&1; then
  exit 0
fi
if ! command -v runuser >/dev/null 2>&1; then
  exit 0
fi

plugin_src=/usr/share/tsk/omarchy-plugin
omarchy_path=${OMARCHY_PATH:-/usr/share/omarchy}
hook_failed=0
refreshed_uids=" "

# Hyprland sources /usr/share/tsk/hypr directly. omarchy-shell does not —
# it loads ~/.config/omarchy/plugins/tsk.taskspace, a copy from
# `tsk install omarchy`.
# Hyprland's wl_socket for this instance → WAYLAND_DISPLAY. Empty if unknown.
wayland_display_for() {
  local user=$1 runtime=$2 sig=$3
  runuser -u "$user" -- env \
    XDG_RUNTIME_DIR="$runtime" \
    HYPRLAND_INSTANCE_SIGNATURE="$sig" \
    hyprctl instances -j 2>/dev/null \
    | python3 -c '
import json, sys
sig = sys.argv[1]
try:
    data = json.load(sys.stdin)
except Exception:
    sys.exit(0)
for inst in data:
    if inst.get("instance") == sig and inst.get("wl_socket"):
        print(inst["wl_socket"])
        break
' "$sig"
}

# Move windows off orphaned named workspaces whose names are pure digits
# (id < 0, name "2") onto the numeric workspace of the same slot. Address-
# targeted window.move is unreliable here; focus the orphan then move the
# active window. Best-effort: never fails the hook.
heal_named_numeric_workspaces() {
  local user=$1 runtime=$2 sig=$3

  runuser -u "$user" -- env \
    PATH="/usr/bin:/usr/local/bin" \
    XDG_RUNTIME_DIR="$runtime" \
    HYPRLAND_INSTANCE_SIGNATURE="$sig" \
    HOME="$(getent passwd "$user" | cut -d: -f6)" \
    python3 - <<'PY'
import json
import os
import subprocess
import sys
import time


def hypr(args):
    return subprocess.run(
        ["hyprctl", *args],
        capture_output=True,
        text=True,
        check=False,
    )


def hypr_j(args):
    result = hypr(args)
    if result.returncode != 0 or not result.stdout.strip():
        raise RuntimeError(
            (result.stderr or result.stdout or "hyprctl failed").strip()
        )
    return json.loads(result.stdout)


def uses_lua():
    home = os.environ.get("HOME") or os.path.expanduser("~")
    if os.path.isfile(os.path.join(home, ".config/hypr/hyprland.lua")):
        return True
    info = hypr(["systeminfo"])
    return "configProvider: lua" in (info.stdout or "")


def quote(value):
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


LUA = uses_lua()


def dispatch_lua(expr):
    return hypr(["dispatch", expr])


def dispatch_legacy(*parts):
    return hypr(["dispatch", *parts])


def rename_workspace(ws_id, name):
    if LUA:
        return dispatch_lua(
            f"hl.dsp.workspace.rename({{ workspace = {ws_id}, name = {quote(name)} }})"
        )
    return hypr(["keyword", "workspace", f"{ws_id},name:{name}"])


def focus_workspace(name):
    if LUA:
        return dispatch_lua(f"hl.dsp.focus({{ workspace = {quote(name)} }})")
    # Named identity (including tsk-orphan-N); digit slots use name: under legacy.
    target = name if not name.isdigit() else f"name:{name}"
    return dispatch_legacy("workspace", target)


def move_active_to_numeric(slot):
    if LUA:
        return dispatch_lua(f"hl.dsp.window.move({{ workspace = {slot} }})")
    return dispatch_legacy("movetoworkspace", str(slot))


def list_digit_named_orphans():
    orphans = []
    for workspace in hypr_j(["workspaces", "-j"]):
        ws_id = workspace.get("id")
        name = str(workspace.get("name") or "")
        if (
            isinstance(ws_id, int)
            and ws_id < 0
            and name.isdigit()
            and int(name) >= 0
        ):
            orphans.append((ws_id, name, int(name)))
    return orphans


try:
    previous = hypr_j(["activeworkspace", "-j"])
    previous_name = str(previous.get("name") or "")
except Exception:
    sys.exit(0)

try:
    orphans = list_digit_named_orphans()
except Exception as err:
    print(f"hypr-taskspace: warning: workspace heal skipped ({err}).", file=sys.stderr)
    sys.exit(0)

if not orphans:
    sys.exit(0)

moved = 0
# Rename first so focus("N") cannot resolve to the orphan.
renamed = []
for ws_id, name, slot in orphans:
    temp = f"tsk-orphan-{slot}"
    result = rename_workspace(ws_id, temp)
    if result.returncode != 0:
        print(
            f"hypr-taskspace: warning: could not rename workspace id={ws_id} name={name!r}.",
            file=sys.stderr,
        )
        continue
    renamed.append((temp, slot))

for temp, slot in renamed:
    # Drain every client still on the temporary name.
    for _ in range(64):
        try:
            clients = hypr_j(["clients", "-j"])
        except Exception:
            break
        remaining = [
            client
            for client in clients
            if str((client.get("workspace") or {}).get("name") or "") == temp
        ]
        if not remaining:
            break
        focus_workspace(temp)
        time.sleep(0.05)
        move_active_to_numeric(slot)
        time.sleep(0.05)
        moved += 1

# Restore prior focus when possible. If we were on a digit orphan, land on
# the numeric slot that now holds those windows.
restore = previous_name
if previous_name.isdigit() or previous_name.startswith("tsk-orphan-"):
    digit = (
        previous_name
        if previous_name.isdigit()
        else previous_name.removeprefix("tsk-orphan-")
    )
    if digit.isdigit():
        restore = digit
if restore:
    if LUA:
        dispatch_lua(f"hl.dsp.focus({{ workspace = {quote(restore)} }})")
    elif restore.isdigit():
        dispatch_legacy("workspace", restore)
    else:
        focus_workspace(restore)

print(
    f"hypr-taskspace: healed {len(renamed)} named/numeric workspace split(s), "
    f"moved {moved} window move(s).",
    file=sys.stderr,
)
PY
}

refresh_omarchy_plugin() {
  local user=$1 runtime=$2 sig=$3
  local home dest overlay tsk_cmd src name group out rc wayland_display

  home=$(getent passwd "$user" | cut -d: -f6) || return 0
  [[ -n $home ]] || return 0
  dest="$home/.config/omarchy/plugins/tsk.taskspace"
  [[ -d $dest && -d $plugin_src ]] || return 0

  overlay=0
  [[ -f $dest/Taskspace.qml ]] && overlay=1

  tsk_cmd=/usr/bin/tsk
  if [[ -f $dest/BarWidget.qml ]]; then
    local stamped
    stamped=$(sed -n 's/.*tskCmd: "\([^"]*\)".*/\1/p' "$dest/BarWidget.qml" | head -n1)
    [[ -n $stamped ]] && tsk_cmd=$stamped
  fi

  group=$(id -gn "$user" 2>/dev/null) || group=$user

  for src in "$plugin_src"/*; do
    [[ -f $src ]] || continue
    name=$(basename "$src")
    if [[ $overlay -eq 0 && ( $name == Taskspace.qml || $name == TaskspaceModel.js || $name == manifest.json ) ]]; then
      continue
    fi
    tmp=$(mktemp)
    sed "s|@TSK_CMD@|${tsk_cmd}|g" "$src" >"$tmp" || true
    install -o "$user" -g "$group" -m 644 "$tmp" "$dest/$name" || true
    rm -f "$tmp"
  done

  # restart-cover.qml / quickshell need a Wayland display. The alpm hook's
  # stripped env does not inherit the session's WAYLAND_DISPLAY.
  wayland_display=$(wayland_display_for "$user" "$runtime" "$sig")
  if [[ -z $wayland_display ]]; then
    echo "hypr-taskspace: warning: Omarchy shell was not restarted (no WAYLAND_DISPLAY for instance $sig)." >&2
    echo "Plugin files were updated. After unlock, run: omarchy restart shell" >&2
    return 1
  fi

  out=$(runuser -u "$user" -- env \
    PATH="/usr/bin:/usr/local/bin" \
    XDG_RUNTIME_DIR="$runtime" \
    HYPRLAND_INSTANCE_SIGNATURE="$sig" \
    WAYLAND_DISPLAY="$wayland_display" \
    QT_QPA_PLATFORM=wayland \
    DBUS_SESSION_BUS_ADDRESS="unix:path=$runtime/bus" \
    OMARCHY_PATH="$omarchy_path" \
    omarchy restart shell 2>&1)
  rc=$?
  if [[ $rc -ne 0 ]]; then
    echo "hypr-taskspace: warning: Omarchy shell was not restarted." >&2
    echo "Plugin files were updated. After unlock, run: omarchy restart shell" >&2
    if [[ -n $out ]]; then
      echo "$out" >&2
    fi
    return "$rc"
  fi
}

for socket in /run/user/*/hypr/*/.socket.sock; do
  [[ -S $socket ]] || continue

  inst_dir=$(dirname "$socket")
  sig=$(basename "$inst_dir")
  runtime=$(dirname "$(dirname "$inst_dir")")
  uid=$(basename "$runtime")
  [[ $uid =~ ^[0-9]+$ ]] || continue

  user=$(getent passwd "$uid" | cut -d: -f1) || continue
  [[ -n $user ]] || continue

  runuser -u "$user" -- env \
    XDG_RUNTIME_DIR="$runtime" \
    HYPRLAND_INSTANCE_SIGNATURE="$sig" \
    hyprctl reload >/dev/null 2>&1 || true

  runuser -u "$user" -- env \
    XDG_RUNTIME_DIR="$runtime" \
    DBUS_SESSION_BUS_ADDRESS="unix:path=$runtime/bus" \
    systemctl --user try-restart tskd.service >/dev/null 2>&1 || true

  # After tskd restarts onto Lua/0.57 dispatch, collapse any leftover
  # name:N orphans onto numeric N so SUPER+N shows the old windows.
  heal_named_numeric_workspaces "$user" "$runtime" "$sig" || true

  if [[ $refreshed_uids == *" $uid "* ]]; then
    continue
  fi
  refreshed_uids+="$uid "
  if ! refresh_omarchy_plugin "$user" "$runtime" "$sig"; then
    hook_failed=1
  fi
done

exit "$hook_failed"
