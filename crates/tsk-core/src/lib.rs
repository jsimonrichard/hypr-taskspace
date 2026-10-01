//! Shared TSK library — models, config, registry, Hyprland, and Waybar export.

pub mod agents;
pub mod apps;
pub mod binary;
pub mod boot_id;
pub mod browser;
pub mod browser_session;
pub mod config;
pub mod context_sync;
pub mod daemon;
pub mod dev_session;
pub mod distrobox;
pub mod error;
pub mod handoff;
pub mod host;
pub mod hypr_log;
pub mod hyprland;
pub mod hyprland_events;
pub mod install;
pub mod models;
pub mod registry;
pub mod repos;
pub mod service;
pub mod share;
pub mod state_notify;
pub mod task_cleanup;
pub mod task_env;
pub mod task_ids;
pub mod task_on_start;
pub mod task_paths;
pub mod task_repo;
pub mod taskspace_switch_guard;
pub mod taskspaces;
pub mod terminal;
pub mod trace;
pub mod vcs;
pub mod version;
pub mod walker;
pub mod waybar;
pub mod window_registry;
pub mod workspace_nav;
pub mod workspace_slots;
pub mod workspaces;
pub mod xdg;

#[cfg(test)]
pub(crate) mod test_env;

pub use agents::{agent_skills_dir, agents_share_dir, install_agents, AgentsInstallOpts};
pub use apps::launch_task_editor;
pub use binary::{
    command_v_login, maybe_reexec_dev_session, path_tsk_binary, path_tsk_is_usable,
    peel_tsk_wrapper, remove_packaged_path_shadows, resolve_named_command, resolve_tsk_binary,
    resolve_tsk_command, resolve_tsk_spawn_binary, waybar_module_path,
};
pub use browser::{
    default_browser_profile_dir, delegate_to_system_xdg_open, initial_launch_urls, is_http_url,
    launch_task_browser, open_urls, resolve_system_xdg_open, NEW_TAB_URL,
};
pub use browser_session::{
    capture_and_save, live_windows_path, read_live_windows, read_task_session, restore_saved,
    session_path,
};
pub use config::{
    ensure_config, load_config, load_config_at, load_dev_config, load_prod_config,
    runtime_config_path, TskConfig,
};
pub use context_sync::sync_from_workspace_name;
pub use daemon::{
    daemon_pid_path, daemon_request, daemon_socket_path, ensure_daemon, is_daemon_running,
    ping_daemon, ping_daemon_at, running_daemon_processes, stop_daemon, DaemonClient,
    DaemonProcess, DaemonServer,
};
pub use dev_session::{
    dev_session_active, dev_session_binary, dev_session_marker_path, reconcile_stale_dev_session,
    start_dev_session, stop_dev_session,
};
pub use distrobox::create_container_with_progress;
pub use error::{Result, TskError};
pub use handoff::{
    handoff_from_goal_success, handoff_path, handoff_template, sample_handoff_markdown,
    task_handoff_goal, Handoff, HandoffMeta, OPTIONAL_HEADINGS, REQUIRED_HEADINGS,
};
pub use hypr_log::{clear_log as clear_hypr_log, hypr_log_path, tail_raw as tail_hypr_log};
pub use hyprland_events::{
    diagnose_socket2, is_full_refresh_event, is_monitor_focus_event, is_monitor_topology_event,
    is_workspace_focus_event, parse_focusedmon_v2, parse_monitor_topology_name, parse_workspace_v2,
    socket2_path, HyprlandEventListener,
};
pub use install::{
    chromium_present, detected_integrations, dev_config_path, dev_share_dir, format_doctor_report,
    install_all, install_bins, install_chromium, install_chromium_status, install_hypr,
    install_hypr_status, install_metadata_dir, install_omarchy_plugin, install_omarchy_prod,
    install_systemd, install_systemd_status, install_walker, install_walker_status, install_waybar,
    install_waybar_status, is_dev_config, is_systemd_unit_installed, omarchy_desktop_present,
    profile_for_config, quattro_hypr_present, render_service_unit, run_doctor_checks,
    run_native_host, systemctl_is_active, systemctl_is_enabled, systemd_restart, systemd_start,
    systemd_stop, uninstall_hypr, uninstall_omarchy_plugin, uninstall_systemd, uninstall_walker,
    uninstall_waybar, ControlUi, DoctorCheck, InstallAllOptions, InstallBinsOptions,
    InstallChromiumOptions, InstallHyprOptions, InstallPluginOptions, InstallProfile,
    InstallSystemdOptions, InstallWalkerOptions, InstallWaybarOptions, OmarchyInstallOptions,
};
pub use models::{ContextMode, SessionState, Task, TaskStatus};
pub use registry::Registry;
pub use repos::{
    collect_task_repo_paths, copy_local_files, ensure_repo_removable, find_repo, find_repo_by_path,
    is_scratch_task, is_task_scratch_repo, load_repo_config, load_repos, normalize_repo_path,
    paths_match, register_repo, repo_bookmarks_path, repo_config_path, repo_display_path,
    repo_id_from_path, save_repo_config, seed_copy_local, task_belongs_to_repo,
    task_source_repo_path, tasks_for_repo, unregister_repo, RegisteredRepo, RepoBrowserConfig,
    RepoConfig, SCRATCH_TASK_LIST_LABEL,
};
pub use service::{menu_repo_name, MenuTask, TaskService};
pub use share::{
    default_prod_share_dir, effective_share_dir, is_system_share, packaged_systemd_unit_installed,
    packaged_systemd_unit_path, system_share_available, system_share_dir, uses_packaged_share,
    uses_system_share, SYSTEM_SHARE_DIR,
};
pub use state_notify::{
    publish as publish_state_change, publish_with_workspace, read_state_rev,
    state_events_socket_path, StateChangeKind, StateEventListener,
};
pub use task_cleanup::task_data_dir;
pub use task_env::{apply_task_process_env, ensure_task_bin_dir, task_bin_dir, task_path};
pub use task_ids::{
    lookup_task, short_task_id, unique_id_prefix, workspace_tooltip_label, TaskLookup,
};
pub use task_paths::{
    agent_notes_path, ensure_agent_notes, is_managed_task_checkout, is_scratch_workspace_path,
    linked_checkout_path, scratch_checkout_path, sibling_checkout_path, sibling_workspace_name,
    task_agent_dir, task_id_from_managed_path, task_workspace_dir, validate_checkout_suffix,
    workspace_name_for_owned_checkout, AGENT_NOTES_FILE_NAME, LEGACY_AGENT_NOTES_FILE_NAME,
    SCRATCH_DIR_NAME,
};
pub use task_repo::{
    add_sibling_checkout, provision_task_checkout, ForkFrom, ResolvedTaskRepo, TaskRepoOptions,
    TaskRepoSetup, TaskRepoSource,
};
pub use taskspaces::visible_default_workspace_count;
pub use terminal::{launch_host_terminal, launch_task_terminal, launch_task_tui};
pub use trace::{
    analyze_recent_latency, clear_log, enable_for_process, enabled as trace_enabled,
    event as trace_event, format_report, tail_raw, trace_path,
};
pub use vcs::{
    current_branch, detect_vcs_root, is_jj_stale_error, read_origin_remote_url,
    reconnect_jj_workspace, remote_to_browse_url, repo_label, vcs_kind_at, VcsKind,
};
pub use version::{
    build_version_info, format_version_long, format_version_short, version_info, VersionInfo,
};
pub use walker::{
    launch_exec, walker_exec, walker_launch_prefix, walker_terminal, walker_terminal_cmd,
    walker_watch_launch,
};
pub use waybar::{
    build_all_modules, build_all_modules_for_active_name, build_bar_status, build_waybar_data_with,
    fetch_occupied_indices, fetch_occupied_names, workspace_label, workspace_module_key,
    WaybarData, WaybarModuleJson, WaybarModulesCache, ACTIVE_WORKSPACE_ICON, WAYBAR_MODULE_COUNT,
    WAYBAR_SIGNAL,
};
pub use window_registry::{restore_windows, sync_window_registry, RestoreMove, RestoreReport};
pub use workspace_nav::{
    clear_navigation_memory, clear_runtime_slot_cache, focus_last_workspace, set_taskspace,
    workspace_go, workspace_goto_name, workspace_next, workspace_prev,
};
pub use workspaces::{
    allowed_workspace_names, bar_active_workspace_name, bar_occupied_names, bar_workspace_names,
    is_global_workspace_name, primary_task_workspace, workspace_display_label,
};
pub use xdg::normalize_desktop_env;
