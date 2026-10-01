//! Taskspace-scoped Hyprland workspace navigation.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::hypr_log;
use crate::hyprland::{self, Monitor};
use crate::models::{ContextMode, SessionState};
use crate::workspaces::{
    allowed_workspace_names, default_taskspace_workspace_name, default_taskspace_workspace_names,
    is_global_workspace_slot,
};

static MONITOR_HOTPLUG_AT: Mutex<Option<Instant>> = Mutex::new(None);
const MONITOR_HOTPLUG_TTL: Duration = Duration::from_secs(2);

/// Monitor that should receive a new task's primary workspace during on_start.
///
/// Respects monitors currently showing (or last assigned to) global workspaces.
pub fn preferred_on_start_monitor(
    state: &SessionState,
    task_id: &str,
    override_monitor: Option<&str>,
) -> Option<String> {
    let monitors = if hyprland::available() {
        sort_monitors_by_layout(list_monitors_with_retry())
    } else {
        Vec::new()
    };
    preferred_on_start_monitor_from_layout(state, task_id, override_monitor, &monitors)
}

fn preferred_on_start_monitor_from_layout(
    state: &SessionState,
    task_id: &str,
    override_monitor: Option<&str>,
    monitors: &[Monitor],
) -> Option<String> {
    if let Some(name) = override_monitor.map(str::trim).filter(|n| !n.is_empty()) {
        return Some(name.to_string());
    }

    if monitors.is_empty() {
        return hyprland::focused_monitor_name();
    }

    let reserved = global_workspace_monitors(state, monitors);
    if let Some(monitor) = monitors
        .iter()
        .find(|m| !reserved.contains(&m.name))
        .map(|m| m.name.clone())
    {
        return Some(monitor);
    }

    let dest_key = format!("task:{task_id}");
    let primary_slot = crate::workspaces::primary_task_workspace_slot(
        state.default_workspace_count,
        &state.global_workspace_slots,
    ) as i32;
    let max_slots = state.default_workspace_count as usize;
    for (index, monitor) in monitors.iter().enumerate() {
        let slot = resolve_monitor_slot(state, &dest_key, &monitor.name, index, max_slots);
        if slot == primary_slot {
            return Some(monitor.name.clone());
        }
    }

    hyprland::focused_monitor_name()
}

fn global_workspace_monitors(state: &SessionState, monitors: &[Monitor]) -> HashSet<String> {
    let mut reserved = HashSet::new();
    for slot in &state.global_workspace_slots {
        let global_name = default_taskspace_workspace_name(*slot);
        if let Some(monitor) = monitors.iter().find(|m| m.workspace_name == global_name) {
            reserved.insert(monitor.name.clone());
        }
        if let Some(map) = state.last_monitor_workspace.get("default") {
            for (monitor, saved_slot) in map {
                if *saved_slot == *slot as i32 {
                    reserved.insert(monitor.clone());
                }
            }
        }
    }
    reserved
}

pub fn workspace_name_for_relative(state: &SessionState, relative: i32) -> Option<String> {
    relative_to_name(state, relative)
}

pub fn remember_workspace(state: &mut SessionState, relative: i32) {
    record_workspace_memory(state, &state.taskspace_key(), relative);
    refresh_monitor_slots(state);
}

/// Record last (and last non-global) slot for a taskspace key.
pub(crate) fn record_workspace_memory(state: &mut SessionState, key: &str, relative: i32) {
    state.last_workspace.insert(key.to_string(), relative);
    if !is_global_workspace_slot(relative as u32, &state.global_workspace_slots) {
        state
            .last_non_global_workspace
            .insert(key.to_string(), relative);
    }
}

/// Update taskspace + slot memory after navigating to a resolved workspace name.
pub fn sync_workspace_slot(state: &mut SessionState, relative: i32) -> Option<String> {
    let name = workspace_name_for_relative(state, relative)?;
    crate::context_sync::sync_from_workspace_name(state, &name);
    Some(name)
}

/// Clear remembered workspace / per-monitor layout (for install or manual reset).
pub fn clear_navigation_memory(state: &mut SessionState) {
    state.last_monitor_workspace.clear();
    state.last_workspace.clear();
    state.last_non_global_workspace.clear();
    state
        .last_workspace
        .insert(ContextMode::Default.as_str().into(), 1);
}

/// Remove cached slot-* files under `$XDG_RUNTIME_DIR/tsk/`.
pub fn clear_runtime_slot_cache() {
    if let Ok(dir) = crate::xdg::tsk_runtime_dir() {
        for slot in 1..=10 {
            let _ = std::fs::remove_file(dir.join(format!("slot-{slot}")));
        }
    }
}

pub fn workspace_next_relative(state: &SessionState) -> Option<i32> {
    workspace_next_relative_from(state, active_relative(state), true)
}

pub fn workspace_prev_relative(state: &SessionState) -> Option<i32> {
    workspace_prev_relative_from(state, active_relative(state), true)
}

/// Next workspace slot without wrapping from the last slot back to 1.
pub fn workspace_next_relative_bounded(state: &SessionState) -> Option<i32> {
    workspace_next_relative_from(state, active_relative(state), false)
}

/// Previous workspace slot without wrapping from the first slot back to the last.
pub fn workspace_prev_relative_bounded(state: &SessionState) -> Option<i32> {
    workspace_prev_relative_from(state, active_relative(state), false)
}

fn workspace_next_relative_from(
    state: &SessionState,
    current: Option<i32>,
    wrap: bool,
) -> Option<i32> {
    let names = allowed_workspace_names(state);
    if names.is_empty() {
        return None;
    }
    let last = names.len() as i32;
    match current {
        Some(c) if wrap => Some((c % last) + 1),
        Some(c) if c < last => Some(c + 1),
        Some(_) => None,
        None => Some(1),
    }
}

fn workspace_prev_relative_from(
    state: &SessionState,
    current: Option<i32>,
    wrap: bool,
) -> Option<i32> {
    let names = allowed_workspace_names(state);
    if names.is_empty() {
        return None;
    }
    let last = names.len() as i32;
    match current {
        Some(c) if c > 1 => Some(c - 1),
        Some(_) if wrap => Some(last),
        Some(_) => None,
        None if wrap => Some(last),
        None => None,
    }
}

pub fn workspace_go(state: &mut SessionState, relative: i32) -> Option<String> {
    let name = workspace_name_for_relative(state, relative)?;
    hypr_log::scoped(format!("workspace_go slot {relative} → {name}"), || {
        hyprland::switch_workspace_for_navigation(&name);
        crate::context_sync::sync_from_workspace_name(state, &name);
    });
    Some(name)
}

pub fn workspace_next(state: &mut SessionState) -> Option<String> {
    let relative = workspace_next_relative(state)?;
    workspace_go(state, relative)
}

pub fn workspace_prev(state: &mut SessionState) -> Option<String> {
    let relative = workspace_prev_relative(state)?;
    workspace_go(state, relative)
}

pub fn workspace_goto_name(state: &mut SessionState, name: &str) -> Option<String> {
    let allowed = allowed_workspace_names(state);
    if !allowed.iter().any(|n| n == name) {
        return None;
    }
    hypr_log::scoped(format!("workspace_goto_name {name}"), || {
        hyprland::switch_workspace_for_navigation(name);
        crate::context_sync::sync_from_workspace_name(state, name);
    });
    Some(name.to_string())
}

pub fn move_window_to_relative(state: &SessionState, relative: i32) -> Option<String> {
    let name = workspace_name_for_relative(state, relative)?;
    hypr_log::scoped(
        format!("move_window_to_relative slot {relative} → {name}"),
        || {
            hyprland::move_active_window_to_workspace(&name);
        },
    );
    Some(name)
}

pub fn focus_last_workspace(state: &mut SessionState) -> Option<String> {
    let relative = remembered_focus_slot(state);
    let result = focus_relative_in_taskspace(state, relative);
    if result.is_some() {
        remember_workspace(state, relative);
    }
    result
}

/// Focus for an intentional taskspace switch, optionally skipping a same-global land.
pub fn focus_last_workspace_after_switch(
    state: &mut SessionState,
    from_global_slot: Option<i32>,
) -> Option<String> {
    let relative = remembered_focus_slot_after_switch(state, from_global_slot);
    let result = focus_relative_in_taskspace(state, relative);
    if result.is_some() {
        remember_workspace(state, relative);
    }
    result
}

/// Slot to focus when entering / restoring a taskspace.
///
/// Global slots (e.g. `"1"`) are ordinary last-active locations for every
/// taskspace, including default. They are shared Hyprland workspaces, not a
/// separate context.
fn remembered_focus_slot(state: &SessionState) -> i32 {
    let key = state.taskspace_key();
    state.last_workspace.get(&key).copied().unwrap_or(1)
}

/// Slot to focus after an intentional taskspace switch.
///
/// When leaving a global workspace and the destination's remembered last slot
/// is that same global, prefer the destination's last non-global slot.
fn remembered_focus_slot_after_switch(state: &SessionState, from_global_slot: Option<i32>) -> i32 {
    let key = state.taskspace_key();
    let dest = state.last_workspace.get(&key).copied().unwrap_or(1);
    let Some(src) = from_global_slot else {
        return dest;
    };
    if dest != src {
        return dest;
    }
    if !is_global_workspace_slot(dest as u32, &state.global_workspace_slots) {
        return dest;
    }
    state
        .last_non_global_workspace
        .get(&key)
        .copied()
        .unwrap_or(dest)
}

/// Refresh per-monitor slot memory from the current Hyprland layout.
pub fn refresh_monitor_slots(state: &mut SessionState) {
    if !hyprland::available() {
        return;
    }
    let key = state.taskspace_key();
    let allowed = allowed_workspace_names(state);
    if allowed.is_empty() {
        return;
    }
    if let Ok(monitors) = hyprland::list_monitors() {
        if !monitors.is_empty() {
            prune_disconnected_monitors(state, &live_monitor_names(&monitors));
        }
        capture_monitor_slots(state, &key, &allowed, &monitors);
    }
}

/// Reconcile remembered layout after a monitor is added or removed.
///
/// Drops disconnected monitor names, records the live layout, and assigns a
/// current-taskspace workspace to any new monitor that Hyprland parked on a
/// foreign/unmanaged workspace (so hotplug does not look like a taskspace switch).
pub fn reconcile_monitor_topology(state: &mut SessionState) {
    if !hyprland::available() {
        return;
    }
    record_monitor_hotplug();
    let monitors = sort_monitors_by_layout(list_monitors_with_retry());
    hypr_log::scoped(
        format!("reconcile_monitor_topology n={}", monitors.len()),
        || reconcile_monitor_topology_from_layout(state, &monitors, true),
    );
}

/// Whether a workspace focus that would change taskspace is a hotplug side-effect.
pub fn should_treat_as_monitor_hotplug(state: &SessionState, workspace_name: &str) -> bool {
    if monitor_hotplug_is_recent() {
        return true;
    }
    let Ok(monitors) = hyprland::list_monitors() else {
        return false;
    };
    should_treat_as_monitor_hotplug_from_layout(state, workspace_name, &monitors, false)
}

fn record_monitor_hotplug() {
    if let Ok(mut guard) = MONITOR_HOTPLUG_AT.lock() {
        *guard = Some(Instant::now());
    }
}

fn monitor_hotplug_is_recent() -> bool {
    let Ok(guard) = MONITOR_HOTPLUG_AT.lock() else {
        return false;
    };
    guard
        .as_ref()
        .is_some_and(|at| at.elapsed() <= MONITOR_HOTPLUG_TTL)
}

fn live_monitor_names(monitors: &[Monitor]) -> HashSet<String> {
    monitors.iter().map(|m| m.name.clone()).collect()
}

fn prune_disconnected_monitors(state: &mut SessionState, live: &HashSet<String>) {
    if live.is_empty() {
        return;
    }
    for map in state.last_monitor_workspace.values_mut() {
        map.retain(|name, _| live.contains(name));
    }
    state
        .last_monitor_workspace
        .retain(|_, map| !map.is_empty());
}

fn reconcile_monitor_topology_from_layout(
    state: &mut SessionState,
    monitors: &[Monitor],
    apply_hypr: bool,
) {
    if !monitors.is_empty() {
        prune_disconnected_monitors(state, &live_monitor_names(monitors));
    }

    let allowed = allowed_workspace_names(state);
    if allowed.is_empty() {
        return;
    }

    let key = state.taskspace_key();
    let focused_monitor = monitors.iter().find(|m| m.focused).map(|m| m.name.clone());
    let previously_known: HashSet<String> = state
        .last_monitor_workspace
        .get(&key)
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default();

    let max_slots = allowed.len();
    for (index, monitor) in monitors.iter().enumerate() {
        if !monitor_needs_hotplug_adopt(state, &previously_known, monitor, &allowed) {
            continue;
        }
        let slot = first_unused_adopt_slot(state, &key, index, max_slots);
        let Some(target) = workspace_name_at_relative(&allowed, slot) else {
            continue;
        };
        hypr_log::note(format!(
            "adopt new monitor {} → slot {slot} ({target})",
            monitor.name
        ));
        if apply_hypr {
            hyprland::switch_workspace_on_monitor(&monitor.name, &target);
        }
        state
            .last_monitor_workspace
            .entry(key.clone())
            .or_default()
            .insert(monitor.name.clone(), slot);
    }

    if apply_hypr {
        if let Some(name) = focused_monitor.as_deref() {
            if monitors.iter().any(|m| m.name == name) {
                hyprland::focus_monitor(name);
            }
        }
        persist_monitor_layout_from_hyprland(state, &allowed, focused_monitor.as_deref());
    }
}

fn should_treat_as_monitor_hotplug_from_layout(
    state: &SessionState,
    workspace_name: &str,
    monitors: &[Monitor],
    hotplug_recent: bool,
) -> bool {
    if hotplug_recent {
        return true;
    }
    let key = state.taskspace_key();
    let Some(saved) = state.last_monitor_workspace.get(&key) else {
        return false;
    };
    if saved.is_empty() {
        return false;
    }
    let Some(holder) = monitors.iter().find(|m| m.workspace_name == workspace_name) else {
        return false;
    };
    if saved.contains_key(&holder.name) {
        return false;
    }
    let allowed = allowed_workspace_names(state);
    monitors.iter().any(|monitor| {
        saved.contains_key(&monitor.name)
            && relative_slot_in_allowed(&monitor.workspace_name, &allowed).is_some()
    })
}

/// When switching taskspaces, map each monitor's slot onto the new taskspace.
pub fn sync_monitors_to_taskspace(
    old_allowed: &[String],
    state: &mut SessionState,
    from_global_slot: Option<i32>,
) -> Option<String> {
    hypr_log::scoped(
        format!("sync_monitors_to_taskspace → {}", state.taskspace_key()),
        || sync_monitors_to_taskspace_inner(old_allowed, state, from_global_slot),
    )
}

fn sync_monitors_to_taskspace_inner(
    old_allowed: &[String],
    state: &mut SessionState,
    from_global_slot: Option<i32>,
) -> Option<String> {
    let new_allowed = allowed_workspace_names(state);
    if new_allowed.is_empty() {
        return None;
    }

    if !hyprland::available() {
        let relative = remembered_focus_slot_after_switch(state, from_global_slot);
        return focus_relative_in_taskspace(state, relative);
    }

    let monitors = sort_monitors_by_layout(list_monitors_with_retry());
    if monitors.len() <= 1 {
        let relative = remembered_focus_slot_after_switch(state, from_global_slot);
        return focus_relative_in_taskspace(state, relative);
    }

    let dest_key = state.taskspace_key();
    let focused_monitor = monitors.iter().find(|m| m.focused).map(|m| m.name.clone());
    let max_slots = new_allowed.len();

    let mut targets: Vec<(String, i32, String)> = Vec::new();
    for (index, monitor) in monitors.iter().enumerate() {
        let relative = resolve_monitor_slot(state, &dest_key, &monitor.name, index, max_slots);
        let target = workspace_name_at_relative(&new_allowed, relative)?;
        targets.push((monitor.name.clone(), relative, target));
    }

    let plan = targets
        .iter()
        .map(|(monitor, slot, ws)| format!("{monitor}:slot{slot}={ws}"))
        .collect::<Vec<_>>()
        .join(", ");
    hypr_log::note(format!("restore plan: {plan}"));

    hypr_log::scoped("restore_monitor_targets", || {
        restore_monitor_targets(&targets, &monitors, &new_allowed, old_allowed);
    });
    hypr_log::scoped("verify_monitor_targets", || {
        verify_monitor_targets(&targets, &new_allowed, old_allowed);
    });
    persist_monitor_layout_from_hyprland(state, &new_allowed, focused_monitor.as_deref());

    if let Some(name) = focused_monitor.as_deref() {
        hypr_log::scoped(format!("refocus monitor {name}"), || {
            hyprland::focus_monitor(name);
        });
    }

    let focus_slot = remembered_focus_slot_after_switch(state, from_global_slot);
    focused_monitor
        .as_deref()
        .and_then(|name| {
            targets
                .iter()
                .find(|(monitor, _, _)| monitor == name)
                .map(|(_, _, ws)| ws.clone())
        })
        .or_else(|| workspace_name_at_relative(&new_allowed, focus_slot))
}

/// React to an external Hyprland workspace focus that crosses taskspaces.
///
/// Captures the leaving layout, updates context from `workspace_name`, restores
/// per-monitor slots in the new taskspace, and refreshes slot memory.
pub fn sync_taskspace_from_external(
    state: &mut SessionState,
    workspace_name: &str,
    old_allowed: &[String],
    old_key: &str,
) -> Result<(), String> {
    hypr_log::scoped(
        format!("sync_taskspace_from_external {old_key} via {workspace_name}"),
        || sync_taskspace_from_external_inner(state, workspace_name, old_allowed, old_key),
    )
}

fn sync_taskspace_from_external_inner(
    state: &mut SessionState,
    workspace_name: &str,
    old_allowed: &[String],
    old_key: &str,
) -> Result<(), String> {
    if hyprland::available() {
        hypr_log::scoped(
            format!("capture layout for leaving taskspace {old_key}"),
            || {
                if let Ok(monitors) = hyprland::list_monitors() {
                    capture_monitor_layout(state, old_key, old_allowed, &monitors);
                }
            },
        );
        hyprland::close_tsk_tui_windows();
    }

    apply_context_from_workspace_name(state, workspace_name)?;

    // External focus already landed on a managed workspace — do not call
    // `ensure_workspaces` here. Creating named workspaces via switch+restore
    // re-emits `workspacev2` and can feedback with this same sync path.
    crate::context_sync::sync_from_workspace_name(state, workspace_name);

    if sync_monitors_to_taskspace(old_allowed, state, None).is_none() {
        hypr_log::scoped("fallback focus_last_workspace", || {
            focus_last_workspace(state);
        });
    }
    Ok(())
}

fn apply_context_from_workspace_name(state: &mut SessionState, name: &str) -> Result<(), String> {
    use crate::workspaces::{
        is_default_taskspace_workspace_name, is_global_workspace_name, task_for_workspace_name,
    };

    if is_default_taskspace_workspace_name(name, state.default_workspace_count) {
        let visiting_global_from_task = state.context_mode == ContextMode::Task
            && state.current_task_id.is_some()
            && is_global_workspace_name(name, state);
        if !visiting_global_from_task {
            state.context_mode = ContextMode::Default;
            state.current_task_id = None;
        }
        return Ok(());
    }

    if let Some(task_id) = task_for_workspace_name(state, name).map(|task| task.id.clone()) {
        state.context_mode = ContextMode::Task;
        state.current_task_id = Some(task_id);
        crate::context_sync::touch_active_task(state);
        return Ok(());
    }

    Err(format!("Unknown workspace: {name}"))
}

pub fn set_taskspace(
    state: &mut SessionState,
    mode: ContextMode,
    task_id: Option<&str>,
) -> Result<(), String> {
    let old_allowed = allowed_workspace_names(state);
    let old_key = state.taskspace_key();
    let dest_label = match mode {
        ContextMode::Task => task_id
            .map(|id| format!("task:{id}"))
            .unwrap_or_else(|| "task:?".into()),
        ContextMode::Default => "default".into(),
    };

    hypr_log::scoped(format!("set_taskspace {old_key} → {dest_label}"), || {
        set_taskspace_inner(state, mode, task_id, &old_allowed, &old_key)
    })
}

fn set_taskspace_inner(
    state: &mut SessionState,
    mode: ContextMode,
    task_id: Option<&str>,
    old_allowed: &[String],
    old_key: &str,
) -> Result<(), String> {
    let source_slot = state.last_workspace.get(old_key).copied().or_else(|| {
        // Fall back to active relative when memory is empty.
        active_relative(state)
    });
    let from_global_slot = source_slot
        .filter(|slot| is_global_workspace_slot(*slot as u32, &state.global_workspace_slots));

    if hyprland::available() {
        hypr_log::scoped(
            format!("capture layout for leaving taskspace {old_key}"),
            || {
                if let Ok(monitors) = hyprland::list_monitors() {
                    capture_monitor_layout(state, old_key, old_allowed, &monitors);
                }
            },
        );
        hyprland::close_tsk_tui_windows();
    }

    let dest_task_id = match mode {
        ContextMode::Task => {
            let Some(task_id) = task_id else {
                return Err("task_id required for task taskspace".into());
            };
            if !state.tasks.contains_key(task_id) {
                return Err(format!("Unknown task: {task_id}"));
            }
            state.context_mode = ContextMode::Task;
            state.current_task_id = Some(task_id.to_string());
            Some(task_id.to_string())
        }
        ContextMode::Default => {
            state.context_mode = ContextMode::Default;
            state.current_task_id = None;
            None
        }
    };

    // Hot-path keybinds read slot cache without the daemon lock. Publish the new
    // mapping before Hyprland restore so SUPER+N targets the destination taskspace.
    crate::workspace_slots::write_slot_cache(state);
    adopt_active_slot_for_taskspace_switch(state);
    crate::taskspace_switch_guard::record(&state.taskspace_key(), old_allowed);

    if hyprland::available() {
        match dest_task_id.as_deref() {
            Some(task_id) => setup_task_workspaces_for_state(task_id, state),
            None => setup_default_taskspace_workspaces(state.default_workspace_count),
        }
    }

    if sync_monitors_to_taskspace(old_allowed, state, from_global_slot).is_none() {
        hypr_log::scoped("fallback focus_last_workspace", || {
            focus_last_workspace_after_switch(state, from_global_slot);
        });
    }
    Ok(())
}

pub fn setup_task_workspaces_for_state(task_id: &str, state: &SessionState) {
    use crate::workspaces::task_owned_workspace_names;
    let names = task_owned_workspace_names(
        task_id,
        state.default_workspace_count,
        &state.global_workspace_slots,
    );
    if names.is_empty() {
        return;
    }
    hypr_log::scoped(format!("setup_task_workspaces {task_id}"), || {
        hyprland::ensure_workspaces(&names);
    });
}

pub fn setup_default_taskspace_workspaces(count: u32) {
    hypr_log::scoped(
        format!("setup_default_taskspace_workspaces count={count}"),
        || {
            hyprland::ensure_workspaces(&default_taskspace_workspace_names(count));
        },
    );
}

fn capture_monitor_layout(
    state: &mut SessionState,
    taskspace_key: &str,
    allowed: &[String],
    monitors: &[Monitor],
) {
    capture_monitor_slots(state, taskspace_key, allowed, monitors);
    if let Some(focused) = monitors.iter().find(|m| m.focused) {
        if let Some(slot) = relative_slot_in_allowed(&focused.workspace_name, allowed) {
            record_workspace_memory(state, taskspace_key, slot);
        }
    }
}

fn capture_monitor_slots(
    state: &mut SessionState,
    taskspace_key: &str,
    allowed: &[String],
    monitors: &[Monitor],
) {
    let entry = state
        .last_monitor_workspace
        .entry(taskspace_key.to_string())
        .or_default();
    if !monitors.is_empty() {
        let live: HashSet<&str> = monitors.iter().map(|m| m.name.as_str()).collect();
        entry.retain(|name, _| live.contains(name.as_str()));
    }
    for monitor in monitors {
        if let Some(slot) = relative_slot_in_allowed(&monitor.workspace_name, allowed) {
            entry.insert(monitor.name.clone(), slot);
        }
    }
}

fn sort_monitors_by_layout(mut monitors: Vec<Monitor>) -> Vec<Monitor> {
    monitors.sort_by(|a, b| (a.y, a.x, &a.name).cmp(&(b.y, b.x, &b.name)));
    monitors
}

fn persist_monitor_layout_from_hyprland(
    state: &mut SessionState,
    allowed: &[String],
    focused_monitor: Option<&str>,
) {
    let key = state.taskspace_key();
    if let Ok(monitors) = hyprland::list_monitors() {
        capture_monitor_slots(state, &key, allowed, &monitors);
    }
    if let Some(focused) = focused_monitor {
        if let Some(slot) = state
            .last_monitor_workspace
            .get(&key)
            .and_then(|map| map.get(focused))
            .copied()
        {
            record_workspace_memory(state, &key, slot);
        }
    }
}

fn verify_monitor_targets(
    targets: &[(String, i32, String)],
    new_allowed: &[String],
    old_allowed: &[String],
) {
    for (monitor, slot, target_ws) in targets {
        for attempt in 0..2 {
            let current = hyprland::list_monitors().ok().unwrap_or_default();
            let current_name = current
                .iter()
                .find(|m| m.name == *monitor)
                .map(|m| m.workspace_name.as_str());
            if !monitor_needs_move(current_name, target_ws, new_allowed, old_allowed) {
                break;
            }
            hypr_log::scoped(
                format!(
                    "verify attempt {}: {monitor} slot{slot} still not on {target_ws} (currently {:?})",
                    attempt + 1,
                    current_name
                ),
                || hyprland::switch_workspace_on_monitor(monitor, target_ws),
            );
        }
    }
}

fn list_monitors_with_retry() -> Vec<Monitor> {
    hypr_log::scoped("list_monitors_with_retry", || {
        for attempt in 0..3 {
            if let Ok(monitors) = hyprland::list_monitors() {
                if !monitors.is_empty() {
                    return monitors;
                }
            }
            if attempt < 2 {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        hyprland::list_monitors().unwrap_or_default()
    })
}

/// Assign each monitor its target workspace, preferring swaps over focus pulls.
fn restore_monitor_targets(
    targets: &[(String, i32, String)],
    layout_order: &[Monitor],
    new_allowed: &[String],
    old_allowed: &[String],
) {
    let layout_index: HashMap<&str, usize> = layout_order
        .iter()
        .enumerate()
        .map(|(i, m)| (m.name.as_str(), i))
        .collect();

    let max_passes = targets.len() + 2;
    for _ in 0..max_passes {
        let monitors = hyprland::list_monitors().ok().unwrap_or_default();
        let current: HashMap<String, String> = monitors
            .iter()
            .map(|m| (m.name.clone(), m.workspace_name.clone()))
            .collect();

        if targets.iter().all(|(monitor, _, target)| {
            !monitor_needs_move(
                current.get(monitor).map(String::as_str),
                target,
                new_allowed,
                old_allowed,
            )
        }) {
            break;
        }

        let mut pending: Vec<&(String, i32, String)> = targets
            .iter()
            .filter(|(monitor, _, target)| {
                monitor_needs_move(
                    current.get(monitor).map(String::as_str),
                    target,
                    new_allowed,
                    old_allowed,
                )
            })
            .collect();
        // Restore outer monitors before the primary so focus pulls do not skew layout.
        pending.sort_by_key(|(monitor, _, _)| {
            std::cmp::Reverse(layout_index.get(monitor.as_str()).copied().unwrap_or(0))
        });

        let Some((monitor, _, target_ws)) = pending.first() else {
            break;
        };

        if let Some(holder) = monitors
            .iter()
            .find(|m| m.name != **monitor && m.workspace_name == *target_ws)
        {
            hypr_log::scoped(
                format!(
                    "restore: swap {monitor} with {} (holder of {target_ws})",
                    holder.name
                ),
                || hyprland::swap_active_workspaces(monitor, &holder.name),
            );
        } else {
            hypr_log::scoped(format!("restore: move {monitor} → {target_ws}"), || {
                hyprland::switch_workspace_on_monitor(monitor, target_ws)
            });
        }
    }
}

fn monitor_at_target(current: Option<&str>, target: &str, new_allowed: &[String]) -> bool {
    let Some(current) = current else {
        return false;
    };
    current == target && new_allowed.iter().any(|name| name == target)
}

fn monitor_needs_move(
    current: Option<&str>,
    target: &str,
    new_allowed: &[String],
    old_allowed: &[String],
) -> bool {
    let Some(current) = current else {
        return true;
    };
    if monitor_at_target(Some(current), target, new_allowed) {
        return false;
    }
    if old_allowed.iter().any(|name| name == current) {
        return true;
    }
    !monitor_at_target(Some(current), target, new_allowed)
}

fn monitor_needs_hotplug_adopt(
    state: &SessionState,
    previously_known: &HashSet<String>,
    monitor: &Monitor,
    allowed: &[String],
) -> bool {
    if previously_known.contains(&monitor.name) {
        return false;
    }
    match relative_slot_in_allowed(&monitor.workspace_name, allowed) {
        Some(slot) => is_global_workspace_slot(slot as u32, &state.global_workspace_slots),
        None => true,
    }
}

/// First free slot for a newly plugged monitor in the current taskspace.
///
/// Skips global slots (`"1"`, …) — those are shared numeric workspaces, not
/// `{task}-1`. Prefers physical-order enumeration, then the next unused
/// non-global slot.
fn first_unused_adopt_slot(
    state: &SessionState,
    dest_key: &str,
    monitor_index: usize,
    max_slots: usize,
) -> i32 {
    let used: HashSet<i32> = state
        .last_monitor_workspace
        .get(dest_key)
        .map(|map| map.values().copied().collect())
        .unwrap_or_default();
    let preferred = (monitor_index + 1).min(max_slots.max(1)) as i32;
    let usable = |slot: i32| {
        slot >= 1
            && (slot as usize) <= max_slots.max(1)
            && !used.contains(&slot)
            && !is_global_workspace_slot(slot as u32, &state.global_workspace_slots)
    };
    if usable(preferred) {
        return preferred;
    }
    for slot in (preferred as usize + 1)..=max_slots {
        if usable(slot as i32) {
            return slot as i32;
        }
    }
    for slot in 1..preferred {
        if usable(slot) {
            return slot;
        }
    }
    resolve_monitor_slot(state, dest_key, "", monitor_index, max_slots)
}

/// Resolve the relative workspace slot for a monitor entering a taskspace.
///
/// Uses the saved per-monitor layout when available; otherwise assigns slots by
/// physical monitor order (primary → slot 1, secondary → slot 2, …).
fn resolve_monitor_slot(
    state: &SessionState,
    dest_key: &str,
    monitor_name: &str,
    monitor_index: usize,
    max_slots: usize,
) -> i32 {
    if let Some(slot) = state
        .last_monitor_workspace
        .get(dest_key)
        .and_then(|map| map.get(monitor_name))
        .copied()
    {
        return slot;
    }

    let used: HashSet<i32> = state
        .last_monitor_workspace
        .get(dest_key)
        .map(|map| map.values().copied().collect())
        .unwrap_or_default();
    let preferred = (monitor_index + 1).min(max_slots.max(1)) as i32;
    if !used.contains(&preferred) {
        return preferred;
    }
    for slot in (preferred as usize + 1)..=max_slots {
        let slot = slot as i32;
        if !used.contains(&slot) {
            return slot;
        }
    }
    for slot in 1..preferred {
        if !used.contains(&slot) {
            return slot;
        }
    }
    preferred
}

fn relative_to_name(state: &SessionState, relative: i32) -> Option<String> {
    let names = allowed_workspace_names(state);
    workspace_name_at_relative(&names, relative)
}

fn workspace_name_at_relative(names: &[String], relative: i32) -> Option<String> {
    let idx = (relative - 1).max(0) as usize;
    names.get(idx).cloned().or_else(|| names.first().cloned())
}

fn focus_relative_in_taskspace(state: &SessionState, relative: i32) -> Option<String> {
    let name = relative_to_name(state, relative)?;
    hypr_log::scoped(
        format!("focus_relative_in_taskspace slot {relative} → {name}"),
        || {
            hyprland::switch_workspace_for_navigation(&name);
        },
    );
    Some(name)
}

fn relative_slot_in_allowed(workspace_name: &str, allowed: &[String]) -> Option<i32> {
    allowed
        .iter()
        .position(|n| n == workspace_name)
        .map(|i| (i + 1) as i32)
}

/// Honor a concurrent workspace keybind during a taskspace switch.
///
/// Only adopt when Hyprland is already on a destination-taskspace workspace
/// (fresh slot cache / SUPER+N after `write_slot_cache`). Copying the leaving
/// taskspace's slot produced a-3 → b-3 instead of restoring b's last-active.
fn adopt_active_slot_for_taskspace_switch(state: &mut SessionState) {
    if !hyprland::available() {
        return;
    }
    let Ok(Some(active)) = hyprland::get_active_workspace() else {
        return;
    };
    if active.name.is_empty() {
        return;
    }

    let key = state.taskspace_key();
    let new_allowed = allowed_workspace_names(state);
    let Some(slot) = slot_to_adopt_for_taskspace_switch(
        &active.name,
        &new_allowed,
        &state.global_workspace_slots,
    ) else {
        return;
    };

    hypr_log::note(format!(
        "adopt slot {slot} during taskspace switch (active={})",
        active.name
    ));
    record_workspace_memory(state, &key, slot);
    refresh_monitor_slots(state);
}

/// Slot to remember for the destination taskspace, if the active workspace
/// already belongs there.
///
/// Shared global workspaces (`"1"`, …) appear in every taskspace's allowed
/// list, so being on one is not evidence the destination was already focused.
fn slot_to_adopt_for_taskspace_switch(
    active_name: &str,
    new_allowed: &[String],
    global_slots: &[u32],
) -> Option<i32> {
    let slot = relative_slot_in_allowed(active_name, new_allowed)?;
    if is_global_workspace_slot(slot as u32, global_slots) {
        return None;
    }
    Some(slot)
}

fn active_relative(state: &SessionState) -> Option<i32> {
    let active = hyprland::get_active_workspace().ok().flatten()?;
    if active.name.is_empty() {
        return None;
    }
    allowed_workspace_names(state)
        .iter()
        .position(|n| n == &active.name)
        .map(|i| (i + 1) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::SessionState;
    use std::collections::HashMap;

    #[test]
    fn workspace_next_relative_bounded_stops_at_last_slot() {
        let state = SessionState {
            default_workspace_count: 3,
            ..Default::default()
        };
        assert_eq!(workspace_next_relative_from(&state, Some(2), true), Some(3));
        assert_eq!(workspace_next_relative_from(&state, Some(3), true), Some(1));
        assert_eq!(workspace_next_relative_from(&state, Some(3), false), None);
    }

    #[test]
    fn workspace_prev_relative_bounded_stops_at_first_slot() {
        let state = SessionState {
            default_workspace_count: 3,
            ..Default::default()
        };
        assert_eq!(workspace_prev_relative_from(&state, Some(2), true), Some(1));
        assert_eq!(workspace_prev_relative_from(&state, Some(1), true), Some(3));
        assert_eq!(workspace_prev_relative_from(&state, Some(1), false), None);
    }

    #[test]
    fn preferred_on_start_monitor_skips_global_workspace_monitor() {
        let state = SessionState {
            default_workspace_count: 10,
            global_workspace_slots: vec![1],
            last_monitor_workspace: HashMap::from([(
                "default".into(),
                HashMap::from([("eDP-1".into(), 1), ("DP-2".into(), 2)]),
            )]),
            ..Default::default()
        };
        let monitors = vec![
            Monitor {
                name: "eDP-1".into(),
                workspace_name: "1".into(),
                focused: true,
                x: 0,
                y: 0,
            },
            Monitor {
                name: "DP-2".into(),
                workspace_name: "2".into(),
                focused: false,
                x: 1920,
                y: 0,
            },
        ];
        assert_eq!(
            global_workspace_monitors(&state, &monitors),
            HashSet::from(["eDP-1".into()])
        );
        assert_eq!(
            preferred_on_start_monitor_from_layout(&state, "tnew", None, &monitors),
            Some("DP-2".into())
        );
    }

    #[test]
    fn preferred_on_start_monitor_honors_override() {
        let state = SessionState::default();
        assert_eq!(
            preferred_on_start_monitor_from_layout(&state, "tnew", Some("HDMI-A-1"), &[]),
            Some("HDMI-A-1".into())
        );
    }

    #[test]
    fn workspace_go_syncs_default_taskspace_for_global_slot() {
        use crate::models::{ContextMode, Task, TaskStatus};

        let mut state = SessionState {
            context_mode: ContextMode::Task,
            current_task_id: Some("auth-fix".into()),
            default_workspace_count: 10,
            global_workspace_slots: vec![1],
            ..Default::default()
        };
        state.tasks.insert(
            "auth-fix".into(),
            Task {
                id: "auth-fix".into(),
                name: "Auth Fix".into(),
                status: TaskStatus::Active,
                repo_url: None,
                repo_path: "/tmp".into(),
                source_repo_path: None,
                branch: None,
                container_name: "tsk-auth-fix".into(),
                container_isolation: false,
                workspace_count: 10,
                browser_profile: None,
                created_at: chrono::Utc::now(),
                last_active_at: chrono::Utc::now(),
                listed_at: chrono::Utc::now(),
                agent_notes_path: None,
                ports: vec![],
            },
        );
        let name = workspace_name_for_relative(&state, 1);
        assert_eq!(name.as_deref(), Some("1"));
        crate::context_sync::sync_from_workspace_name(&mut state, "1");
        assert_eq!(state.context_mode, ContextMode::Task);
        assert_eq!(state.current_task_id.as_deref(), Some("auth-fix"));
    }

    #[test]
    fn move_window_to_relative_uses_global_workspace_name() {
        use crate::models::{ContextMode, Task, TaskStatus};

        let mut state = SessionState {
            context_mode: ContextMode::Task,
            current_task_id: Some("auth-fix".into()),
            default_workspace_count: 10,
            global_workspace_slots: vec![1],
            ..Default::default()
        };
        state.tasks.insert(
            "auth-fix".into(),
            Task {
                id: "auth-fix".into(),
                name: "Auth Fix".into(),
                status: TaskStatus::Active,
                repo_url: None,
                repo_path: "/tmp".into(),
                source_repo_path: None,
                branch: None,
                container_name: "tsk-auth-fix".into(),
                container_isolation: false,
                workspace_count: 10,
                browser_profile: None,
                created_at: chrono::Utc::now(),
                last_active_at: chrono::Utc::now(),
                listed_at: chrono::Utc::now(),
                agent_notes_path: None,
                ports: vec![],
            },
        );
        assert_eq!(workspace_name_for_relative(&state, 1).as_deref(), Some("1"));
        assert_eq!(
            workspace_name_for_relative(&state, 2).as_deref(),
            Some("auth-fix-2")
        );
    }

    #[test]
    fn set_taskspace_default_clears_task() {
        let mut state = SessionState {
            context_mode: ContextMode::Task,
            current_task_id: Some("test-task".into()),
            default_workspace_count: 10,
            ..Default::default()
        };
        set_taskspace(&mut state, ContextMode::Default, None).unwrap();
        assert_eq!(state.context_mode, ContextMode::Default);
        assert!(state.current_task_id.is_none());
    }

    #[test]
    fn apply_context_from_workspace_touches_last_active_at() {
        use crate::models::{ContextMode, Task, TaskStatus};

        let older_at = chrono::Utc::now() - chrono::Duration::seconds(60);
        let mut state = SessionState {
            context_mode: ContextMode::Task,
            current_task_id: Some("billing".into()),
            default_workspace_count: 10,
            ..Default::default()
        };
        state.tasks.insert(
            "auth-fix".into(),
            Task {
                id: "auth-fix".into(),
                name: "Auth Fix".into(),
                status: TaskStatus::Active,
                repo_url: None,
                repo_path: "/tmp".into(),
                source_repo_path: None,
                branch: None,
                container_name: "tsk-auth-fix".into(),
                container_isolation: false,
                workspace_count: 10,
                browser_profile: None,
                created_at: older_at,
                last_active_at: older_at,
                listed_at: older_at,
                agent_notes_path: None,
                ports: vec![],
            },
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        apply_context_from_workspace_name(&mut state, "auth-fix-2").unwrap();
        assert_eq!(state.current_task_id.as_deref(), Some("auth-fix"));
        let auth = state.tasks.get("auth-fix").unwrap();
        assert!(auth.last_active_at > older_at);
        assert_eq!(auth.listed_at, older_at);
    }

    #[test]
    fn remembered_focus_slot_keeps_global_in_default_taskspace() {
        let state = SessionState {
            context_mode: ContextMode::Default,
            default_workspace_count: 10,
            global_workspace_slots: vec![1],
            last_workspace: HashMap::from([("default".into(), 1)]),
            ..Default::default()
        };
        assert_eq!(remembered_focus_slot(&state), 1);
    }

    #[test]
    fn remembered_focus_slot_keeps_non_global_in_default() {
        let state = SessionState {
            context_mode: ContextMode::Default,
            default_workspace_count: 10,
            global_workspace_slots: vec![1],
            last_workspace: HashMap::from([("default".into(), 3)]),
            ..Default::default()
        };
        assert_eq!(remembered_focus_slot(&state), 3);
    }

    #[test]
    fn remembered_focus_slot_keeps_global_while_in_task() {
        let state = SessionState {
            context_mode: ContextMode::Task,
            current_task_id: Some("auth-fix".into()),
            default_workspace_count: 10,
            global_workspace_slots: vec![1],
            last_workspace: HashMap::from([("task:auth-fix".into(), 1)]),
            ..Default::default()
        };
        assert_eq!(remembered_focus_slot(&state), 1);
    }

    #[test]
    fn switch_from_same_global_prefers_dest_non_global() {
        let state = SessionState {
            context_mode: ContextMode::Task,
            current_task_id: Some("task-b".into()),
            default_workspace_count: 10,
            global_workspace_slots: vec![1],
            last_workspace: HashMap::from([("task:task-b".into(), 1)]),
            last_non_global_workspace: HashMap::from([("task:task-b".into(), 2)]),
            ..Default::default()
        };
        assert_eq!(remembered_focus_slot_after_switch(&state, Some(1)), 2);
        assert_eq!(remembered_focus_slot_after_switch(&state, None), 1);
        assert_eq!(remembered_focus_slot_after_switch(&state, Some(3)), 1);
    }

    #[test]
    fn switch_from_same_global_keeps_global_without_non_global_memory() {
        let state = SessionState {
            context_mode: ContextMode::Task,
            current_task_id: Some("task-b".into()),
            default_workspace_count: 10,
            global_workspace_slots: vec![1],
            last_workspace: HashMap::from([("task:task-b".into(), 1)]),
            ..Default::default()
        };
        assert_eq!(remembered_focus_slot_after_switch(&state, Some(1)), 1);
    }

    #[test]
    fn clear_navigation_memory_resets_layout_fields() {
        let mut state = SessionState {
            last_monitor_workspace: HashMap::from([(
                "task:auth-fix".into(),
                HashMap::from([("DP-2".into(), 4)]),
            )]),
            last_workspace: HashMap::from([("task:auth-fix".into(), 4)]),
            ..Default::default()
        };
        clear_navigation_memory(&mut state);
        assert!(state.last_monitor_workspace.is_empty());
        assert_eq!(state.last_workspace.get("default"), Some(&1));
    }

    #[test]
    fn relative_slot_in_allowed_matches_exact_name() {
        let allowed = vec!["auth-fix-1".into(), "auth-fix-2".into()];
        assert_eq!(relative_slot_in_allowed("auth-fix-2", &allowed), Some(2));
        assert_eq!(
            relative_slot_in_allowed("7", &["1".into(), "7".into()]),
            Some(2)
        );
        assert_eq!(relative_slot_in_allowed("7", &allowed), None);
        assert_eq!(relative_slot_in_allowed("3", &allowed), None);
    }

    #[test]
    fn resolve_monitor_slot_uses_saved_layout() {
        let state = SessionState {
            last_monitor_workspace: HashMap::from([(
                "task:auth-fix".into(),
                HashMap::from([("eDP-1".into(), 3), ("DP-2".into(), 5)]),
            )]),
            ..Default::default()
        };
        let slot = resolve_monitor_slot(&state, "task:auth-fix", "eDP-1", 0, 10);
        assert_eq!(slot, 3);
    }

    #[test]
    fn resolve_monitor_slot_enumerates_by_monitor_index() {
        let state = SessionState::default();
        assert_eq!(resolve_monitor_slot(&state, "task:new", "eDP-1", 0, 10), 1);
        assert_eq!(resolve_monitor_slot(&state, "task:new", "DP-2", 1, 10), 2);
        assert_eq!(
            resolve_monitor_slot(&state, "task:new", "HDMI-A-1", 2, 2),
            2
        );
    }

    #[test]
    fn resolve_monitor_slot_saved_beats_enumeration() {
        let state = SessionState {
            last_monitor_workspace: HashMap::from([(
                "task:auth-fix".into(),
                HashMap::from([("DP-2".into(), 4)]),
            )]),
            ..Default::default()
        };
        let slot = resolve_monitor_slot(&state, "task:auth-fix", "DP-2", 1, 10);
        assert_eq!(slot, 4);
    }

    #[test]
    fn sort_monitors_by_layout_orders_top_left_first() {
        let monitors = sort_monitors_by_layout(vec![
            Monitor {
                name: "DP-2".into(),
                workspace_name: "1".into(),
                focused: false,
                x: 1920,
                y: 0,
            },
            Monitor {
                name: "eDP-1".into(),
                workspace_name: "2".into(),
                focused: true,
                x: 0,
                y: 0,
            },
        ]);
        assert_eq!(monitors[0].name, "eDP-1");
        assert_eq!(monitors[1].name, "DP-2");
    }

    #[test]
    fn monitor_at_target_requires_membership_in_new_allowed() {
        let allowed = vec!["1".into(), "2".into()];
        assert!(monitor_at_target(Some("2"), "2", &allowed));
        assert!(!monitor_at_target(Some("auth-fix-2"), "2", &allowed));
        assert!(!monitor_at_target(Some("2"), "1", &allowed));
    }

    #[test]
    fn monitor_needs_move_when_still_on_old_taskspace() {
        let new_allowed = vec!["1".into(), "2".into()];
        let old_allowed = vec!["auth-fix-1".into(), "auth-fix-2".into()];
        assert!(monitor_needs_move(
            Some("auth-fix-2"),
            "2",
            &new_allowed,
            &old_allowed,
        ));
        assert!(!monitor_needs_move(
            Some("2"),
            "2",
            &new_allowed,
            &old_allowed
        ));
    }

    #[test]
    fn monitor_needs_move_skips_when_already_on_shared_global_target() {
        let new_allowed = vec!["1".into(), "auth-fix-2".into()];
        let old_allowed = vec!["1".into(), "auth-fix-2".into()];
        assert!(!monitor_needs_move(
            Some("1"),
            "1",
            &new_allowed,
            &old_allowed,
        ));
    }

    #[test]
    fn adopt_ignores_leaving_taskspace_slot() {
        let dest = vec!["beta-1".into(), "beta-2".into(), "beta-3".into()];
        assert_eq!(
            slot_to_adopt_for_taskspace_switch("alpha-3", &dest, &[]),
            None
        );
        assert_eq!(slot_to_adopt_for_taskspace_switch("3", &dest, &[1]), None);
    }

    #[test]
    fn adopt_keeps_destination_slot_already_focused() {
        let dest = vec!["beta-1".into(), "beta-2".into(), "beta-3".into()];
        assert_eq!(
            slot_to_adopt_for_taskspace_switch("beta-3", &dest, &[]),
            Some(3)
        );
        let default_dest = vec!["1".into(), "2".into(), "3".into()];
        assert_eq!(
            slot_to_adopt_for_taskspace_switch("3", &default_dest, &[1]),
            Some(3)
        );
    }

    #[test]
    fn adopt_ignores_shared_global_workspace() {
        let task_dest = vec!["1".into(), "beta-2".into(), "beta-3".into()];
        let default_dest = vec!["1".into(), "2".into(), "3".into()];
        assert_eq!(
            slot_to_adopt_for_taskspace_switch("1", &task_dest, &[1]),
            None
        );
        assert_eq!(
            slot_to_adopt_for_taskspace_switch("1", &default_dest, &[1]),
            None
        );
    }

    fn monitor(name: &str, workspace: &str, focused: bool, x: i32) -> Monitor {
        Monitor {
            name: name.into(),
            workspace_name: workspace.into(),
            focused,
            x,
            y: 0,
        }
    }

    fn task_session(task_id: &str) -> SessionState {
        use crate::models::{Task, TaskStatus};

        let mut state = SessionState {
            context_mode: ContextMode::Task,
            current_task_id: Some(task_id.into()),
            default_workspace_count: 10,
            global_workspace_slots: vec![1],
            last_monitor_workspace: HashMap::from([(
                format!("task:{task_id}"),
                HashMap::from([("eDP-1".into(), 2)]),
            )]),
            last_workspace: HashMap::from([(format!("task:{task_id}"), 2)]),
            ..Default::default()
        };
        state.tasks.insert(
            task_id.into(),
            Task {
                id: task_id.into(),
                name: task_id.into(),
                status: TaskStatus::Active,
                repo_url: None,
                repo_path: "/tmp".into(),
                source_repo_path: None,
                branch: None,
                container_name: format!("tsk-{task_id}"),
                container_isolation: false,
                workspace_count: 10,
                browser_profile: None,
                created_at: chrono::Utc::now(),
                last_active_at: chrono::Utc::now(),
                listed_at: chrono::Utc::now(),
                agent_notes_path: None,
                ports: vec![],
            },
        );
        state
    }

    #[test]
    fn resolve_monitor_slot_skips_already_used_slots() {
        let state = SessionState {
            last_monitor_workspace: HashMap::from([(
                "task:auth-fix".into(),
                HashMap::from([("eDP-1".into(), 2)]),
            )]),
            ..Default::default()
        };
        assert_eq!(
            resolve_monitor_slot(&state, "task:auth-fix", "DP-2", 1, 10),
            3
        );
    }

    #[test]
    fn capture_monitor_slots_prunes_disconnected_monitors() {
        let mut state = SessionState {
            last_monitor_workspace: HashMap::from([(
                "default".into(),
                HashMap::from([("eDP-1".into(), 1), ("DP-2".into(), 3)]),
            )]),
            ..Default::default()
        };
        let allowed = vec!["1".into(), "2".into(), "3".into()];
        capture_monitor_slots(
            &mut state,
            "default",
            &allowed,
            &[monitor("eDP-1", "1", true, 0)],
        );
        assert_eq!(
            state.last_monitor_workspace.get("default"),
            Some(&HashMap::from([("eDP-1".into(), 1)]))
        );
    }

    #[test]
    fn prune_disconnected_monitors_clears_all_taskspaces() {
        let mut state = SessionState {
            last_monitor_workspace: HashMap::from([
                (
                    "default".into(),
                    HashMap::from([("eDP-1".into(), 1), ("DP-2".into(), 2)]),
                ),
                ("task:auth-fix".into(), HashMap::from([("DP-2".into(), 4)])),
            ]),
            ..Default::default()
        };
        prune_disconnected_monitors(&mut state, &HashSet::from(["eDP-1".into()]));
        assert_eq!(
            state.last_monitor_workspace.get("default"),
            Some(&HashMap::from([("eDP-1".into(), 1)]))
        );
        assert!(!state.last_monitor_workspace.contains_key("task:auth-fix"));
    }

    #[test]
    fn first_unused_adopt_slot_skips_global_workspace() {
        let state = task_session("auth-fix");
        // Preferred slot for a new leftmost monitor is 1, but that is global.
        assert_eq!(first_unused_adopt_slot(&state, "task:auth-fix", 0, 10), 3);
        assert_eq!(first_unused_adopt_slot(&state, "task:auth-fix", 1, 10), 3);
        let names = allowed_workspace_names(&state);
        assert_eq!(
            workspace_name_at_relative(&names, 3).as_deref(),
            Some("auth-fix-3")
        );
        assert_ne!(
            workspace_name_at_relative(&names, 1).as_deref(),
            Some("auth-fix-1")
        );
    }

    #[test]
    fn reconcile_adopts_new_monitor_onto_unused_task_slot() {
        let mut state = task_session("auth-fix");
        let monitors = vec![
            monitor("DP-2", "3", false, -1920),
            monitor("eDP-1", "auth-fix-2", true, 0),
        ];
        reconcile_monitor_topology_from_layout(&mut state, &monitors, false);
        assert_eq!(
            state
                .last_monitor_workspace
                .get("task:auth-fix")
                .and_then(|map| map.get("DP-2"))
                .copied(),
            Some(3)
        );
        assert_eq!(
            state
                .last_monitor_workspace
                .get("task:auth-fix")
                .and_then(|map| map.get("eDP-1"))
                .copied(),
            Some(2)
        );
        assert_eq!(state.context_mode, ContextMode::Task);
        assert_eq!(state.current_task_id.as_deref(), Some("auth-fix"));
    }

    #[test]
    fn reconcile_adopts_new_monitor_parked_on_global_workspace() {
        let mut state = task_session("auth-fix");
        let monitors = vec![
            monitor("eDP-1", "auth-fix-2", true, 0),
            monitor("DP-4", "1", false, 1410),
        ];
        reconcile_monitor_topology_from_layout(&mut state, &monitors, false);
        assert_eq!(
            state
                .last_monitor_workspace
                .get("task:auth-fix")
                .and_then(|map| map.get("DP-4"))
                .copied(),
            Some(3)
        );
        let names = allowed_workspace_names(&state);
        assert_eq!(
            workspace_name_at_relative(&names, 3).as_deref(),
            Some("auth-fix-3")
        );
    }

    #[test]
    fn reconcile_leaves_known_monitor_on_global_workspace() {
        let mut state = task_session("auth-fix");
        state
            .last_monitor_workspace
            .get_mut("task:auth-fix")
            .unwrap()
            .insert("DP-4".into(), 3);
        let monitors = vec![
            monitor("eDP-1", "auth-fix-2", true, 0),
            monitor("DP-4", "1", false, 1410),
        ];
        reconcile_monitor_topology_from_layout(&mut state, &monitors, false);
        assert_eq!(
            state
                .last_monitor_workspace
                .get("task:auth-fix")
                .and_then(|map| map.get("DP-4"))
                .copied(),
            Some(3)
        );
    }

    #[test]
    fn hotplug_guard_treats_foreign_workspace_as_layout_change() {
        let state = task_session("auth-fix");
        let monitors = vec![
            monitor("eDP-1", "auth-fix-2", true, 0),
            monitor("DP-2", "3", false, 1920),
        ];
        assert!(should_treat_as_monitor_hotplug_from_layout(
            &state, "3", &monitors, true
        ));
        assert!(should_treat_as_monitor_hotplug_from_layout(
            &state, "3", &monitors, false
        ));
    }

    #[test]
    fn known_monitor_foreign_workspace_is_user_taskspace_switch() {
        let mut state = task_session("auth-fix");
        state
            .last_monitor_workspace
            .get_mut("task:auth-fix")
            .unwrap()
            .insert("DP-2".into(), 3);
        let monitors = vec![
            monitor("eDP-1", "auth-fix-2", true, 0),
            monitor("DP-2", "3", false, 1920),
        ];
        assert!(!should_treat_as_monitor_hotplug_from_layout(
            &state, "3", &monitors, false
        ));
    }
}
