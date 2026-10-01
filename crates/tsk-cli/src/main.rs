use clap::{Parser, Subcommand};

use tsk_core::{
    agent_skills_dir, agents_share_dir, allowed_workspace_names, analyze_recent_latency,
    build_all_modules, capture_and_save, clear_hypr_log, clear_log, daemon_socket_path,
    detect_vcs_root, diagnose_socket2, effective_share_dir, enable_for_process,
    ensure_repo_removable, find_repo, find_repo_by_path, format_doctor_report, format_report,
    format_version_long, hypr_log_path, hyprland, install_agents, install_all, install_bins,
    install_chromium, install_chromium_status, install_hypr, install_hypr_status,
    install_omarchy_plugin, install_omarchy_prod, install_systemd_status, install_walker,
    install_walker_status, install_waybar, install_waybar_status, is_daemon_running, is_dev_config,
    is_http_url, is_scratch_task, is_systemd_unit_installed, launch_exec, launch_task_tui,
    live_windows_path, load_config, load_dev_config, load_repos, maybe_reexec_dev_session,
    normalize_desktop_env, ping_daemon, profile_for_config, quattro_hypr_present,
    read_live_windows, read_task_session, reconcile_stale_dev_session, register_repo, repo_label,
    restore_saved, run_doctor_checks, run_native_host, session_path, stop_daemon,
    systemctl_is_active, systemd_restart, systemd_start, systemd_stop, tail_hypr_log, tail_raw,
    trace_path, uninstall_hypr, uninstall_waybar, unregister_repo, version_info, walker_exec,
    walker_terminal, walker_watch_launch, workspace_module_key, AgentsInstallOpts, ControlUi,
    DaemonClient, DaemonServer, ForkFrom, InstallAllOptions, InstallBinsOptions,
    InstallChromiumOptions, InstallHyprOptions, InstallPluginOptions, InstallProfile,
    InstallWalkerOptions, InstallWaybarOptions, OmarchyInstallOptions, Registry, Result,
    TaskRepoSource, TaskService, TaskStatus, TskError,
};

#[derive(Parser)]
#[command(name = "tsk", about = "Hypr Taskspace", disable_version_flag = true)]
struct Cli {
    /// Print version, binary path, and active config profile (dev or prod).
    #[arg(short = 'V', long, global = true)]
    version: bool,

    #[command(subcommand)]
    command: Option<Commands>,
}

/// Visible 1- or 2-letter aliases: a unique first letter is the alias; when
/// several commands share a letter, the one used most often gets the single
/// letter and the others get two.
#[derive(Subcommand)]
enum Commands {
    #[command(visible_alias = "s")]
    Status,
    #[command(visible_alias = "do")]
    Doctor {
        /// Print passing checks as well as failures.
        #[arg(short, long)]
        verbose: bool,
    },
    /// List or restore window placement
    #[command(visible_alias = "wi")]
    Windows {
        #[arg(long, help = "Filter list by task id (with `list` or bare `windows`)")]
        task: Option<String>,
        #[command(subcommand)]
        command: Option<WindowsCommands>,
    },
    /// Desktop, launcher, and browser integrations
    #[command(visible_alias = "i")]
    Install {
        #[command(subcommand)]
        command: ProdInstallCommands,
    },
    /// Development / e2e integration (separate install tree under ~/.local/share/tsk-dev)
    #[command(visible_alias = "de")]
    Dev {
        #[command(subcommand)]
        command: DevCommands,
    },
    /// Show integration status for the active config profile
    #[command(visible_alias = "in")]
    Integration {
        #[command(subcommand)]
        command: IntegrationCommands,
    },
    #[command(subcommand, visible_alias = "ts")]
    Taskspace(TaskspaceCommands),
    #[command(subcommand, visible_alias = "w")]
    Workspace(WorkspaceCommands),
    #[command(visible_alias = "t")]
    Task {
        #[command(subcommand)]
        command: TaskCommands,
    },
    #[command(visible_alias = "r")]
    Repo {
        #[command(subcommand)]
        command: RepoCommands,
    },
    /// Git worktree / jj workspace under the current task home
    #[command(visible_alias = "c")]
    Checkout {
        #[command(subcommand)]
        command: CheckoutCommands,
    },
    #[command(visible_alias = "wb")]
    Waybar {
        #[command(subcommand)]
        command: WaybarCommands,
    },
    /// Bar snapshot for omarchy-shell (and other consumers)
    #[command(visible_alias = "b")]
    Bar {
        #[command(subcommand)]
        command: BarCommands,
    },
    /// Launch an app in the current taskspace (Omarchy menu / keybind prefix)
    #[command(visible_alias = "l")]
    Launch {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    #[command(visible_alias = "db")]
    Debug {
        #[command(subcommand)]
        command: DebugCommands,
    },
    #[command(subcommand, visible_alias = "d")]
    Daemon(DaemonCommands),
    /// Walker / Elephant launch integration (used as Elephant launch_prefix)
    #[command(visible_alias = "wk")]
    Walker {
        #[command(subcommand)]
        command: WalkerCommands,
    },
    /// Clear session navigation memory (workspace layout per monitor)
    #[command(visible_alias = "re")]
    Reset {
        #[command(subcommand)]
        command: ResetCommands,
    },
    /// Open http(s) links in the current taskspace browser (xdg-open wrapper entry point)
    #[command(visible_alias = "o")]
    Open {
        #[arg(value_name = "URL", required = true)]
        urls: Vec<String>,
        #[arg(
            long,
            help = "Open in the system default handler instead of the task browser"
        )]
        host: bool,
        #[arg(long, help = "Target a specific task by name or id")]
        task: Option<String>,
    },
    /// Chromium helper (session snapshot / restore / native host)
    #[command(visible_alias = "ch")]
    Chromium {
        #[command(subcommand)]
        command: ChromiumCommands,
    },
    /// Chromium native-messaging host (stdio). Invoked by older tsk-chromium-host wrappers.
    #[command(name = "chromium-host", hide = true)]
    ChromiumHost,
}

#[derive(Subcommand)]
enum ChromiumCommands {
    /// Show live extension snapshot and saved task session
    #[command(visible_alias = "s")]
    Status,
    /// Write the current task's Chromium tabs to `.tsk/browser-session.json`
    #[command(visible_alias = "sn")]
    Snapshot,
    /// Reopen saved Chromium windows now (normally happens on first launch)
    #[command(visible_alias = "r")]
    Restore {
        #[arg(value_name = "NAME_OR_ID")]
        name_or_id: Option<String>,
    },
    /// Native-messaging host (stdio)
    #[command(hide = true)]
    Host,
}

#[derive(Subcommand)]
enum ResetCommands {
    /// Clear last-workspace and per-monitor layout memory in state.db
    #[command(visible_alias = "l")]
    Layout,
}

#[derive(Subcommand)]
enum WindowsCommands {
    /// List open windows and their task association
    #[command(visible_alias = "l")]
    List {
        #[arg(long)]
        task: Option<String>,
    },
    /// Move all windows back to their home workspaces
    #[command(visible_alias = "r")]
    Restore {
        #[arg(long, help = "Show planned moves without changing Hyprland")]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum ProdInstallCommands {
    /// Install every detected integration (Omarchy, Chromium, Walker)
    #[command(visible_alias = "a")]
    All {
        #[arg(long)]
        dry_run: bool,
        #[arg(long, help = "Minimal output")]
        quiet: bool,
        #[arg(long)]
        workspace: Option<std::path::PathBuf>,
        #[arg(
            long,
            help = "On Omarchy, use the ratatui TUI instead of the shell overlay"
        )]
        tui: bool,
    },
    /// Omarchy Hyprland, bar plugin, and task manager UI
    #[command(visible_alias = "o")]
    Omarchy {
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        workspace: Option<std::path::PathBuf>,
        #[arg(
            long,
            help = "Use the ratatui TUI instead of the Omarchy shell overlay"
        )]
        tui: bool,
    },
    /// Walker / Elephant launch_prefix integration (prod)
    #[command(visible_alias = "w")]
    Walker {
        #[arg(long)]
        dry_run: bool,
        #[arg(long, help = "Minimal output")]
        quiet: bool,
    },
    /// Chromium helper extension + native messaging host
    #[command(visible_alias = "c")]
    Chromium {
        #[arg(long)]
        dry_run: bool,
        #[arg(long, help = "Minimal output")]
        quiet: bool,
    },
    /// Link agent skills (read-handoff, use-tsk-cli) into Cursor and Claude
    #[command(visible_alias = "ag")]
    Agents {
        /// Also link skills into this repo's `.agents/skills`
        #[arg(long, value_name = "DIR")]
        repo_path: Option<std::path::PathBuf>,
        /// Replace existing skill links
        #[arg(long)]
        force: bool,
        /// Override share root (skills at SHARE/skills; default: checkout, /usr/share/tsk, or TSK_SHARE_DIR)
        #[arg(long, value_name = "DIR")]
        share_dir: Option<std::path::PathBuf>,
    },
}

#[derive(Subcommand)]
enum WalkerCommands {
    /// Launch an application with taskspace env (Elephant `launch_prefix` target)
    #[command(visible_alias = "e")]
    Exec {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Open task terminal or run a command in one (Elephant `terminal_cmd` target)
    #[command(visible_alias = "t")]
    Terminal {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Internal: run a launch and notify on early failure (used by `walker exec`)
    #[command(hide = true)]
    WatchLaunch {
        #[arg(long)]
        label: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

#[derive(Subcommand)]
enum DevCommands {
    #[command(visible_alias = "i")]
    Install {
        #[command(subcommand)]
        command: Option<DevInstallCommands>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        workspace: Option<std::path::PathBuf>,
    },
    #[command(visible_alias = "u")]
    Uninstall {
        #[command(subcommand)]
        command: DevUninstallCommands,
    },
    #[command(visible_alias = "s")]
    Status,
}

#[derive(Subcommand)]
enum DevInstallCommands {
    /// Install share templates + Waybar module only (no Hypr/Waybar config edits)
    #[command(visible_alias = "s")]
    Share {
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        workspace: Option<std::path::PathBuf>,
        /// Install to prod paths (~/.local/share/tsk); used by scripts/install-user-share.sh
        #[arg(long, hide = true)]
        prod: bool,
    },
    /// Install binaries + Hyprland + Waybar integration (no systemd)
    #[command(visible_alias = "a")]
    All {
        #[arg(long)]
        dry_run: bool,
        #[arg(long, help = "Minimal output (for scripts/dev.sh)")]
        quiet: bool,
        #[arg(long)]
        workspace: Option<std::path::PathBuf>,
    },
    #[command(visible_alias = "h")]
    Hypr {
        #[arg(long)]
        dry_run: bool,
        #[arg(long, help = "Minimal output (for scripts/dev.sh)")]
        quiet: bool,
        #[arg(long)]
        workspace: Option<std::path::PathBuf>,
    },
    #[command(visible_alias = "w")]
    Waybar {
        #[arg(long)]
        dry_run: bool,
        #[arg(long, help = "Minimal output (for scripts/dev.sh)")]
        quiet: bool,
        #[arg(long)]
        workspace: Option<std::path::PathBuf>,
    },
}

#[derive(Subcommand)]
enum DevUninstallCommands {
    #[command(visible_alias = "a")]
    All,
    #[command(visible_alias = "h")]
    Hypr {
        #[arg(long)]
        keep_files: bool,
    },
    #[command(visible_alias = "w")]
    Waybar,
}

#[derive(Subcommand)]
enum IntegrationCommands {
    #[command(visible_alias = "s")]
    Status,
}

#[derive(Subcommand)]
enum TaskspaceCommands {
    #[command(visible_alias = "d")]
    Default,
    #[command(visible_alias = "c")]
    Current,
}

#[derive(Subcommand)]
enum WorkspaceCommands {
    #[command(visible_alias = "g")]
    Go {
        #[arg(value_parser = clap::value_parser!(i32).range(1..=10))]
        index: i32,
    },
    /// Persist the active slot after a direct hyprctl switch (used by `workspace switch`).
    #[command(visible_alias = "r")]
    Remember {
        #[arg(value_parser = clap::value_parser!(i32).range(1..=10))]
        index: i32,
    },
    /// Hyprland switch then async state sync (keybind hot path).
    #[command(visible_alias = "s")]
    Switch {
        #[arg(value_parser = clap::value_parser!(i32).range(1..=10))]
        index: i32,
    },
    /// Adaptive Hyprland switch only (keybind hot path; use with `remember`).
    #[command(visible_alias = "d")]
    Dispatch {
        #[arg(value_parser = clap::value_parser!(i32).range(1..=10))]
        index: i32,
    },
    /// Move the active window to a taskspace-scoped workspace (keybind hot path).
    #[command(visible_alias = "m")]
    MoveDispatch {
        #[arg(value_parser = clap::value_parser!(i32).range(1..=10))]
        index: i32,
    },
    #[command(visible_alias = "n")]
    Next {
        /// Stop at the last workspace instead of wrapping to the first.
        #[arg(long)]
        no_wrap: bool,
    },
    #[command(visible_alias = "p")]
    Prev {
        /// Stop at the first workspace instead of wrapping to the last.
        #[arg(long)]
        no_wrap: bool,
    },
    #[command(visible_alias = "gt")]
    Goto { name: String },
}

#[derive(Subcommand)]
enum TaskCommands {
    #[command(visible_alias = "n")]
    New {
        name: String,
        #[arg(long, help = "Do not switch into the new task after creating it")]
        no_switch: bool,
        #[arg(long, help = "Use an empty scratch workspace under the task home")]
        scratch: bool,
        #[arg(
            long,
            help = "Use a specific checkout path instead of detecting git/jj from cwd"
        )]
        repo_path: Option<std::path::PathBuf>,
        #[arg(
            long,
            help = "Use the main repo checkout directly instead of creating a git worktree / jj workspace"
        )]
        no_worktree: bool,
        #[arg(
            long,
            help = "Create a Distrobox container and launch terminals/editors/browsers via distrobox enter"
        )]
        container: bool,
        /// Git commit-ish or jj revset to use as the new checkout's parent.
        #[arg(long, value_name = "REV", conflicts_with_all = ["from_current", "from_workspace"])]
        from: Option<String>,
        /// Fork from the current checkout's HEAD / working-copy change.
        #[arg(long, conflicts_with_all = ["from", "from_workspace"])]
        from_current: bool,
        /// Fork from this jj workspace or tsk task checkout (same repo).
        #[arg(long, value_name = "NAME", conflicts_with_all = ["from", "from_current"])]
        from_workspace: Option<String>,
        /// Write a HANDOFF.md from this file (`-` = stdin) after create.
        #[arg(long, value_name = "FILE")]
        handoff: Option<String>,
    },
    /// Fork a sibling task from the current (or named) checkout.
    #[command(visible_alias = "f")]
    Fork {
        name: String,
        #[arg(long, help = "Do not switch into the new task after creating it")]
        no_switch: bool,
        #[arg(
            long,
            help = "Same checkout, no new worktree / jj workspace (chat-only split)"
        )]
        no_worktree: bool,
        #[arg(
            long,
            help = "Source checkout path (default: current task source or cwd repo)"
        )]
        repo_path: Option<std::path::PathBuf>,
        /// Git commit-ish or jj revset to use as the new checkout's parent.
        #[arg(long, value_name = "REV", conflicts_with_all = ["from_current", "from_workspace"])]
        from: Option<String>,
        /// Fork from the current checkout's HEAD / working-copy change (default for linked forks).
        #[arg(long, conflicts_with_all = ["from", "from_workspace"])]
        from_current: bool,
        /// Fork from this jj workspace or tsk task checkout (same repo).
        #[arg(long, value_name = "NAME", conflicts_with_all = ["from", "from_current"])]
        from_workspace: Option<String>,
        /// Write a HANDOFF.md from this file (`-` = stdin) after create.
        #[arg(long, value_name = "FILE", conflicts_with_all = ["goal", "success"])]
        handoff: Option<String>,
        /// Goal paragraph for a new HANDOFF (requires --success).
        #[arg(long, conflicts_with = "handoff")]
        goal: Option<String>,
        /// Success criteria body for a new HANDOFF (requires --goal).
        #[arg(long, conflicts_with = "handoff")]
        success: Option<String>,
        /// Open the editor on the new task after create.
        #[arg(long)]
        open_editor: bool,
    },
    #[command(visible_alias = "l")]
    List {
        #[arg(long)]
        json: bool,
        #[arg(long, help = "Include archived tasks")]
        archived: bool,
    },
    #[command(visible_alias = "s")]
    Switch { name_or_id: String },
    #[command(visible_alias = "c")]
    Current,
    #[command(visible_alias = "a")]
    Archive { name_or_id: String },
    #[command(visible_alias = "r")]
    Restore { name_or_id: String },
    #[command(visible_alias = "rn")]
    Rename {
        name_or_id: String,
        new_name: String,
    },
    #[command(visible_alias = "d")]
    Delete { name_or_id: String },
    /// Print the HANDOFF path (and whether it exists), or validate it.
    #[command(visible_alias = "h")]
    Handoff {
        #[arg(value_name = "NAME_OR_ID")]
        name_or_id: Option<String>,
        #[arg(long, help = "Validate an existing HANDOFF.md")]
        validate: bool,
    },
    /// Write or replace workspace/HANDOFF.md for a task.
    #[command(visible_alias = "i")]
    Instruct {
        #[arg(value_name = "NAME_OR_ID")]
        name_or_id: Option<String>,
        /// Markdown file to write (`-` or omitted = stdin).
        #[arg(long, value_name = "FILE")]
        from: Option<String>,
    },
    /// Open the task manager TUI in a terminal window (alias for tui-launch)
    #[command(visible_alias = "m")]
    Menu,
    /// Interactive task manager (ratatui)
    #[command(visible_alias = "t")]
    Tui,
    /// Open the task manager TUI in a terminal window (used by SUPER+Tab)
    #[command(name = "tui-launch", visible_alias = "tl")]
    TuiLaunch,
    /// Open a terminal in the current context (task checkout or ~)
    #[command(visible_alias = "te")]
    Terminal {
        #[arg(value_name = "NAME_OR_ID")]
        name_or_id: Option<String>,
        #[arg(long, help = "Open a plain host terminal (not scoped to a task)")]
        host: bool,
    },
    /// Open Cursor/VS Code for the current (or named) task
    #[command(visible_alias = "e")]
    Editor {
        #[arg(value_name = "NAME_OR_ID")]
        name_or_id: Option<String>,
    },
    /// Open or focus the Chromium browser for the current taskspace
    #[command(visible_alias = "b")]
    Browser {
        #[arg(value_name = "NAME_OR_ID")]
        name_or_id: Option<String>,
        #[arg(long, help = "Open the system default browser instead")]
        host: bool,
        /// Optional URL to open after focusing the task browser
        #[arg(value_name = "URL")]
        url: Option<String>,
    },
}

#[derive(Subcommand)]
enum CheckoutCommands {
    /// Create a sibling git worktree / jj workspace in this task
    #[command(visible_alias = "a")]
    Add {
        /// Suffix appended to the task id and repo folder (e.g. `review`)
        suffix: String,
        /// Git commit-ish or jj revset (default: current checkout HEAD / @)
        #[arg(long, value_name = "REV")]
        from: Option<String>,
    },
    /// Run `jj workspace update-stale` on a checkout (consentful recovery).
    #[command(visible_alias = "u")]
    UpdateStale {
        /// Checkout path (default: cwd or --task checkout)
        #[arg(value_name = "PATH")]
        path: Option<std::path::PathBuf>,
        /// Resolve the checkout from this task id/name
        #[arg(long, value_name = "NAME_OR_ID")]
        task: Option<String>,
    },
}

#[derive(Subcommand)]
enum RepoCommands {
    /// Register a checkout (writes `.tsk/repo.toml` inside the repo)
    #[command(visible_alias = "a")]
    Add {
        #[arg(value_name = "DIR")]
        dir: Option<std::path::PathBuf>,
    },
    /// List registered repos
    #[command(visible_alias = "l")]
    List {
        #[arg(long)]
        json: bool,
    },
    /// Remove a repo from tsk bookmarks (does not modify the checkout)
    #[command(visible_alias = "rm")]
    Remove { id_or_path: String },
    /// Show the git/jj repo root for a directory (default: cwd)
    #[command(visible_alias = "r")]
    Root {
        #[arg(value_name = "DIR")]
        dir: Option<std::path::PathBuf>,
    },
}

#[derive(Subcommand)]
enum WaybarCommands {
    #[command(visible_alias = "s")]
    Status,
    #[command(visible_alias = "m")]
    Module {
        #[arg(value_parser = ["task", "workspace"])]
        name: String,
        #[arg(default_value_t = 1)]
        index: usize,
    },
}

#[derive(Subcommand)]
enum BarCommands {
    /// Print taskspace / workspace snapshot as JSON
    #[command(visible_alias = "s")]
    Status {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum DebugCommands {
    /// Trace log utilities (`TSK_TRACE=1`; `tsk debug trace workspace N` uses the keybind path)
    #[command(visible_alias = "t")]
    Trace {
        #[command(subcommand)]
        command: DebugTraceCommands,
    },
    /// Diagnose Hyprland socket2 event socket (Waybar live updates)
    #[command(name = "hyprland-socket", visible_alias = "hs")]
    HyprlandSocket,
    /// Hyprctl command log (enabled by default; set TSK_HYPR_LOG=0 to disable)
    #[command(visible_alias = "h")]
    Hypr {
        #[command(subcommand)]
        command: DebugHyprCommands,
    },
}

#[derive(Subcommand)]
enum DebugHyprCommands {
    #[command(subcommand, name = "log", visible_alias = "l")]
    Log(DebugHyprLogCommands),
}

#[derive(Subcommand)]
enum DebugHyprLogCommands {
    /// Print the last N hyprctl log lines (default 80)
    #[command(visible_alias = "s")]
    Show {
        #[arg(long, default_value_t = 80)]
        last: usize,
    },
    #[command(visible_alias = "c")]
    Clear,
    #[command(visible_alias = "p")]
    Path,
}

#[derive(Subcommand)]
enum DaemonCommands {
    /// Start the daemon in the background
    #[command(visible_alias = "st")]
    Start,
    /// Run the daemon in the foreground (used by start)
    #[command(visible_alias = "ru")]
    Run,
    /// Stop the running daemon
    #[command(visible_alias = "so")]
    Stop,
    /// Stop then start the daemon
    #[command(visible_alias = "r")]
    Restart,
    /// Check whether the daemon is reachable
    #[command(visible_alias = "s")]
    Status,
}

#[derive(Subcommand)]
enum DebugTraceCommands {
    /// Print the last N trace lines (default 40)
    #[command(visible_alias = "s")]
    Show {
        #[arg(long, default_value_t = 40)]
        last: usize,
    },
    /// Analyze the most recent workspace switch
    #[command(visible_alias = "a")]
    Analyze,
    #[command(visible_alias = "c")]
    Clear,
    #[command(visible_alias = "p")]
    Path,
    /// Run `workspace switch` with tracing and print a latency timeline
    #[command(visible_alias = "w")]
    Workspace {
        #[arg(value_parser = clap::value_parser!(i32).range(1..=10))]
        index: i32,
        #[arg(long, help = "Clear the trace log before switching")]
        clear: bool,
        #[arg(long, default_value_t = 400)]
        wait_ms: u64,
    },
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    normalize_desktop_env();
    reconcile_stale_dev_session()?;
    maybe_reexec_dev_session()?;
    let cli = Cli::parse();
    if cli.version {
        return cmd_version();
    }
    let Some(command) = cli.command else {
        return Err(TskError::Other(
            "subcommand required — try `tsk --help`".into(),
        ));
    };
    match command {
        Commands::Status => cmd_status(),
        Commands::Doctor { verbose } => cmd_doctor(verbose),
        Commands::Windows { task, command } => match command {
            None => cmd_windows_list(task.as_deref()),
            Some(WindowsCommands::List { task: list_task }) => {
                cmd_windows_list(list_task.as_deref().or(task.as_deref()))
            }
            Some(WindowsCommands::Restore { dry_run }) => cmd_windows_restore(dry_run),
        },
        Commands::Install { command } => match command {
            ProdInstallCommands::All {
                dry_run,
                quiet,
                workspace,
                tui,
            } => cmd_install_all(dry_run, quiet, workspace, tui),
            ProdInstallCommands::Omarchy {
                dry_run,
                workspace,
                tui,
            } => cmd_install_omarchy(dry_run, workspace, tui),
            ProdInstallCommands::Walker { dry_run, quiet } => cmd_install_walker(dry_run, quiet),
            ProdInstallCommands::Chromium { dry_run, quiet } => {
                cmd_install_chromium(dry_run, quiet)
            }
            ProdInstallCommands::Agents {
                repo_path,
                force,
                share_dir,
            } => cmd_install_agents(repo_path, force, share_dir),
        },
        Commands::Dev { command } => match command {
            DevCommands::Install {
                command,
                dry_run,
                workspace,
            } => match command {
                Some(DevInstallCommands::Share {
                    dry_run: share_dry,
                    workspace: share_ws,
                    prod,
                }) => cmd_install_share(
                    share_dry || dry_run,
                    share_ws.or(workspace),
                    if prod {
                        InstallProfile::Prod
                    } else {
                        InstallProfile::Dev
                    },
                ),
                Some(DevInstallCommands::All {
                    dry_run,
                    quiet,
                    workspace,
                }) => cmd_dev_install_all(dry_run, quiet, workspace),
                Some(DevInstallCommands::Hypr {
                    dry_run,
                    quiet,
                    workspace,
                }) => cmd_dev_install_hypr(dry_run, quiet, workspace),
                Some(DevInstallCommands::Waybar {
                    dry_run,
                    quiet,
                    workspace,
                }) => cmd_dev_install_waybar(dry_run, quiet, workspace),
                None => Err(TskError::Other(
                    "dev install requires a subcommand (share, all, hypr, waybar)".into(),
                )),
            },
            DevCommands::Uninstall { command } => match command {
                DevUninstallCommands::All => cmd_dev_uninstall_all(),
                DevUninstallCommands::Hypr { keep_files } => cmd_dev_uninstall_hypr(keep_files),
                DevUninstallCommands::Waybar => cmd_dev_uninstall_waybar(),
            },
            DevCommands::Status => cmd_integration_status(load_dev_config()?),
        },
        Commands::Integration { command } => match command {
            IntegrationCommands::Status => cmd_integration_status(load_config()?),
        },
        Commands::Taskspace(command) => match command {
            TaskspaceCommands::Default => cmd_taskspace_default(),
            TaskspaceCommands::Current => cmd_taskspace_current(),
        },
        Commands::Workspace(command) => match command {
            WorkspaceCommands::Go { index } => cmd_workspace_go(index),
            WorkspaceCommands::Remember { index } => cmd_workspace_remember(index),
            WorkspaceCommands::Switch { index } => cmd_workspace_switch(index),
            WorkspaceCommands::Dispatch { index } => cmd_workspace_dispatch(index),
            WorkspaceCommands::MoveDispatch { index } => cmd_workspace_move_dispatch(index),
            WorkspaceCommands::Next { no_wrap } => cmd_workspace_next(no_wrap),
            WorkspaceCommands::Prev { no_wrap } => cmd_workspace_prev(no_wrap),
            WorkspaceCommands::Goto { name } => cmd_workspace_goto(&name),
        },
        Commands::Task { command } => match command {
            TaskCommands::New {
                name,
                no_switch,
                scratch,
                repo_path,
                no_worktree,
                container,
                from,
                from_current,
                from_workspace,
                handoff,
            } => cmd_task_new(
                &name,
                !no_switch,
                scratch,
                repo_path.as_deref(),
                no_worktree,
                container,
                from.as_deref(),
                from_current,
                from_workspace.as_deref(),
                handoff.as_deref(),
            ),
            TaskCommands::Fork {
                name,
                no_switch,
                no_worktree,
                repo_path,
                from,
                from_current,
                from_workspace,
                handoff,
                goal,
                success,
                open_editor,
            } => cmd_task_fork(
                &name,
                !no_switch,
                no_worktree,
                repo_path.as_deref(),
                from.as_deref(),
                from_current,
                from_workspace.as_deref(),
                handoff.as_deref(),
                goal.as_deref(),
                success.as_deref(),
                open_editor,
            ),
            TaskCommands::List { json, archived } => cmd_task_list(json, archived),
            TaskCommands::Switch { name_or_id } => cmd_task_switch(&name_or_id),
            TaskCommands::Current => cmd_task_current(),
            TaskCommands::Archive { name_or_id } => cmd_task_archive(&name_or_id),
            TaskCommands::Restore { name_or_id } => cmd_task_restore(&name_or_id),
            TaskCommands::Rename {
                name_or_id,
                new_name,
            } => cmd_task_rename(&name_or_id, &new_name),
            TaskCommands::Delete { name_or_id } => cmd_task_delete(&name_or_id),
            TaskCommands::Handoff {
                name_or_id,
                validate,
            } => cmd_task_handoff(name_or_id.as_deref(), validate),
            TaskCommands::Instruct { name_or_id, from } => {
                cmd_task_instruct(name_or_id.as_deref(), from.as_deref())
            }
            TaskCommands::Menu | TaskCommands::TuiLaunch => cmd_task_tui_launch(),
            TaskCommands::Tui => cmd_task_tui(),
            TaskCommands::Terminal { name_or_id, host } => {
                cmd_task_terminal(name_or_id.as_deref(), host)
            }
            TaskCommands::Editor { name_or_id } => cmd_task_editor(name_or_id.as_deref()),
            TaskCommands::Browser {
                name_or_id,
                host,
                url,
            } => cmd_task_browser(name_or_id.as_deref(), host, url.as_deref()),
        },
        Commands::Checkout { command } => match command {
            CheckoutCommands::Add { suffix, from } => cmd_checkout_add(&suffix, from.as_deref()),
            CheckoutCommands::UpdateStale { path, task } => {
                cmd_checkout_update_stale(path.as_deref(), task.as_deref())
            }
        },
        Commands::Repo { command } => match command {
            RepoCommands::Add { dir } => cmd_repo_add(dir.as_deref()),
            RepoCommands::List { json } => cmd_repo_list(json),
            RepoCommands::Remove { id_or_path } => cmd_repo_remove(&id_or_path),
            RepoCommands::Root { dir } => cmd_repo_root(dir.as_deref()),
        },
        Commands::Waybar { command } => match command {
            WaybarCommands::Status => cmd_waybar_install_status(),
            WaybarCommands::Module { name, index } => cmd_waybar_module(&name, index),
        },
        Commands::Bar { command } => match command {
            BarCommands::Status { json: _ } => cmd_bar_status(),
        },
        Commands::Launch { args } => {
            let argv: Vec<&str> = args.iter().map(String::as_str).collect();
            launch_exec(&argv)
        }
        Commands::Debug { command } => match command {
            DebugCommands::Trace { command } => match command {
                DebugTraceCommands::Show { last } => cmd_debug_trace_show(last),
                DebugTraceCommands::Analyze => cmd_debug_trace_analyze(),
                DebugTraceCommands::Clear => cmd_debug_trace_clear(),
                DebugTraceCommands::Path => cmd_debug_trace_path(),
                DebugTraceCommands::Workspace {
                    index,
                    clear,
                    wait_ms,
                } => cmd_debug_trace_workspace(index, clear, wait_ms),
            },
            DebugCommands::HyprlandSocket => cmd_debug_hyprland_socket(),
            DebugCommands::Hypr { command } => match command {
                DebugHyprCommands::Log(log_cmd) => match log_cmd {
                    DebugHyprLogCommands::Show { last } => cmd_debug_hypr_log_show(last),
                    DebugHyprLogCommands::Clear => cmd_debug_hypr_log_clear(),
                    DebugHyprLogCommands::Path => cmd_debug_hypr_log_path(),
                },
            },
        },
        Commands::Daemon(command) => match command {
            DaemonCommands::Start => cmd_daemon_start(),
            DaemonCommands::Run => cmd_daemon_run(),
            DaemonCommands::Stop => cmd_daemon_stop(),
            DaemonCommands::Restart => cmd_daemon_restart(),
            DaemonCommands::Status => cmd_daemon_status(),
        },
        Commands::Walker { command } => match command {
            WalkerCommands::Exec { args } => {
                let argv: Vec<&str> = args.iter().map(String::as_str).collect();
                walker_exec(&argv)
            }
            WalkerCommands::Terminal { args } => {
                let argv: Vec<&str> = args.iter().map(String::as_str).collect();
                walker_terminal(&argv)
            }
            WalkerCommands::WatchLaunch { label, args } => {
                let argv: Vec<&str> = args.iter().map(String::as_str).collect();
                walker_watch_launch(&label, &argv)
            }
        },
        Commands::Reset { command } => match command {
            ResetCommands::Layout => cmd_reset_layout(),
        },
        Commands::Open { urls, host, task } => cmd_open(&urls, host, task.as_deref()),
        Commands::Chromium { command } => match command {
            ChromiumCommands::Status => cmd_chromium_status(),
            ChromiumCommands::Snapshot => cmd_chromium_snapshot(),
            ChromiumCommands::Restore { name_or_id } => cmd_chromium_restore(name_or_id.as_deref()),
            ChromiumCommands::Host => run_native_host(),
        },
        Commands::ChromiumHost => run_native_host(),
    }
}

fn cmd_install_agents(
    repo_path: Option<std::path::PathBuf>,
    force: bool,
    share_dir: Option<std::path::PathBuf>,
) -> Result<()> {
    let opts = AgentsInstallOpts {
        global: true,
        repo_path,
        force,
        skills_dir: None,
        share_dir: share_dir.clone(),
    };
    let log = install_agents(&opts)?;
    for line in log {
        println!("{line}");
    }
    let share_root = share_dir.unwrap_or_else(|| {
        agent_skills_dir()
            .parent()
            .map(std::path::PathBuf::from)
            .unwrap_or_else(agents_share_dir)
    });
    println!("share root: {}", share_root.display());
    Ok(())
}

fn client() -> Result<DaemonClient> {
    DaemonClient::with_defaults()
}

fn cmd_version() -> Result<()> {
    let info = version_info(env!("CARGO_PKG_VERSION"))?;
    println!("{}", format_version_long(&info));
    Ok(())
}

fn cmd_status() -> Result<()> {
    let svc = client()?;
    let state = svc.load_state()?;
    let allowed = allowed_workspace_names(&state);
    let taskspace_label = state.taskspace_label();

    if !allowed.is_empty() {
        println!("Taskspace: {taskspace_label}");
        println!("Workspaces: {}", allowed.join(", "));
    } else {
        println!("Taskspace: {taskspace_label}");
    }

    if let Some(id) = &state.current_task_id {
        if let Some(task) = state.tasks.get(id) {
            println!("Task: {} ({id})", task.name);
            println!("Repo: {}", task.repo_path.display());
        }
    } else {
        println!("Task: (none — default taskspace)");
    }

    if let Some(ws) = hyprland::get_active_workspace().ok().flatten() {
        if !ws.name.is_empty() {
            println!("Active workspace: {}", ws.name);
        }
    }

    if let Ok(clients) = hyprland::get_clients() {
        if !clients.is_empty() {
            println!("Windows:");
            for w in clients {
                let task_id = state
                    .windows
                    .get(&w.address)
                    .and_then(|r| r.task_id.as_deref())
                    .unwrap_or("default");
                let ws_name = if w.workspace_name.is_empty() {
                    w.workspace.to_string()
                } else {
                    w.workspace_name.clone()
                };
                println!("  [{task_id}] {} → {ws_name}", w.title);
            }
        }
    }

    let others: Vec<_> = state
        .tasks
        .values()
        .filter(|t| t.status != TaskStatus::Archived)
        .filter(|t| state.current_task_id.as_deref() != Some(t.id.as_str()))
        .collect();
    if !others.is_empty() {
        println!("Other tasks:");
        for t in others {
            println!(
                "  {} ({}, {}-1..{}-{})",
                t.id,
                t.status.as_str(),
                t.id,
                t.id,
                t.workspace_count
            );
        }
    }

    Ok(())
}

fn cmd_doctor(verbose: bool) -> Result<()> {
    let cfg = load_config()?;
    let checks = run_doctor_checks(&cfg)?;
    println!("{}", format_doctor_report(&checks, verbose));
    if checks.iter().any(|c| !c.passed) {
        std::process::exit(1);
    }
    Ok(())
}

fn cmd_windows_list(task_filter: Option<&str>) -> Result<()> {
    let state = client()?.load_state()?;
    for w in hyprland::get_clients()? {
        let task_id = state
            .windows
            .get(&w.address)
            .and_then(|r| r.task_id.as_deref())
            .unwrap_or("default");
        if task_filter.is_some_and(|t| t != task_id) {
            continue;
        }
        let ws_name = if w.workspace_name.is_empty() {
            w.workspace.to_string()
        } else {
            w.workspace_name.clone()
        };
        let home = state
            .windows
            .get(&w.address)
            .map(|r| r.home_workspace_name.as_str())
            .filter(|h| !h.is_empty())
            .unwrap_or("-");
        println!(
            "{} [{task_id}] {} ws={ws_name} home={home}",
            w.address, w.title,
        );
    }
    Ok(())
}

fn cmd_windows_restore(dry_run: bool) -> Result<()> {
    let report = TaskService::with_defaults()?.restore_windows(dry_run)?;
    if report.moves.is_empty() {
        println!(
            "No misplaced windows ({} synced, {} already home).",
            report.synced, report.already_home
        );
        return Ok(());
    }
    if dry_run {
        println!("Would restore {} window(s):", report.moves.len());
    } else {
        println!("Restored {} window(s):", report.restored);
    }
    for mv in &report.moves {
        println!("  {} \"{}\"  {} → {}", mv.address, mv.title, mv.from, mv.to);
    }
    Ok(())
}

fn bundled_waybar_cdylib() -> Option<std::path::PathBuf> {
    option_env!("TSK_WAYBAR_CDYLIB_SOURCE").map(std::path::PathBuf::from)
}

fn cmd_install_share(
    dry_run: bool,
    workspace: Option<std::path::PathBuf>,
    profile: InstallProfile,
) -> Result<()> {
    cmd_install_bins(dry_run, workspace, profile)
}

fn cmd_install_bins(
    dry_run: bool,
    workspace: Option<std::path::PathBuf>,
    profile: InstallProfile,
) -> Result<()> {
    let cfg = match profile {
        InstallProfile::Prod => load_config()?,
        InstallProfile::Dev => load_dev_config()?,
    };
    let actions = install_bins(
        &cfg,
        &InstallBinsOptions {
            dry_run,
            workspace_root: workspace,
            profile: Some(profile),
            omarchy_integration: false,
            skip_waybar: false,
            skip_reload: false,
            quiet: false,
            bundled_waybar_source: bundled_waybar_cdylib(),
        },
    )?;
    if dry_run {
        for line in actions {
            println!("{line}");
        }
    } else {
        for line in actions {
            println!("{line}");
        }
    }
    Ok(())
}

fn cmd_install_all(
    dry_run: bool,
    quiet: bool,
    workspace: Option<std::path::PathBuf>,
    tui: bool,
) -> Result<()> {
    let cfg = load_config()?;
    let actions = install_all(
        &cfg,
        &InstallAllOptions {
            dry_run,
            quiet,
            workspace_root: workspace,
            control_ui: if tui {
                ControlUi::Tui
            } else {
                ControlUi::Shell
            },
        },
    )?;
    for line in &actions {
        println!("{line}");
    }
    if dry_run {
        return Ok(());
    }
    if !quiet {
        println!();
        println!("Detected integrations installed. Run `tsk doctor` to verify.");
        println!("Restart Chromium if the helper extension was installed.");
    }
    Ok(())
}

fn cmd_install_omarchy(
    dry_run: bool,
    workspace: Option<std::path::PathBuf>,
    tui: bool,
) -> Result<()> {
    let cfg = load_config()?;
    let control_ui = if tui {
        ControlUi::Tui
    } else {
        ControlUi::Shell
    };
    let actions = install_omarchy_prod(
        &cfg,
        &OmarchyInstallOptions {
            dry_run,
            workspace_root: workspace,
            control_ui,
        },
    )?;
    if dry_run {
        for line in actions {
            println!("{line}");
        }
        return Ok(());
    }
    if !actions.is_empty() {
        println!("Applied: {}.", actions.join(", "));
    }
    println!();
    println!(
        "Omarchy prod integration installed to {}.",
        effective_share_dir(&cfg).display()
    );
    println!("  Hyprland: Lua dofile + Omarchy unbinds");
    match control_ui {
        ControlUi::Tui => {
            println!("  Control UI: ratatui TUI (SUPER+Tab / bar → tsk task tui-launch)")
        }
        ControlUi::Shell => {
            println!("  Control UI: Omarchy shell overlay (tsk.taskspace)")
        }
    }
    println!("  systemd: tskd.service enabled when packaged");
    Ok(())
}

fn cmd_install_walker(dry_run: bool, quiet: bool) -> Result<()> {
    let cfg = load_config()?;
    let actions = install_walker(
        &cfg,
        &InstallWalkerOptions {
            dry_run,
            quiet,
            skip_if_missing: false,
        },
    )?;
    if dry_run || !quiet {
        for line in actions {
            println!("{line}");
        }
    }
    if !dry_run && !quiet {
        println!(
            "Walker integration installed — restart Walker if apps still launch without task env."
        );
    }
    Ok(())
}

fn cmd_install_chromium(dry_run: bool, quiet: bool) -> Result<()> {
    let cfg = load_config()?;
    let actions = install_chromium(
        &cfg,
        &InstallChromiumOptions {
            dry_run,
            quiet,
            skip_if_missing: false,
            assume_present: false,
            user_data_dir: None,
        },
    )?;
    if dry_run || !quiet {
        for line in actions {
            println!("{line}");
        }
    }
    Ok(())
}

fn cmd_dev_install_all(
    dry_run: bool,
    quiet: bool,
    workspace: Option<std::path::PathBuf>,
) -> Result<()> {
    let quattro = quattro_hypr_present();
    cmd_dev_install_hypr_inner(dry_run, quiet, workspace.clone(), true)?;
    if quattro {
        cmd_dev_install_plugin_inner(dry_run, quiet)?;
    } else {
        cmd_dev_install_waybar_inner(dry_run, quiet, workspace.clone(), true)?;
        cmd_dev_install_walker_inner(dry_run, quiet)?;
    }
    if dry_run {
        return Ok(());
    }
    let actions = tsk_core::install::reload::apply_after_install(true, !quattro)?;
    if quiet {
        if !actions.is_empty() {
            println!("  {}", actions.join(", "));
        }
    } else {
        println!("Installed dev integration.");
        if !actions.is_empty() {
            println!("Applied: {}.", actions.join(", "));
        }
    }
    Ok(())
}

fn cmd_dev_install_plugin_inner(dry_run: bool, quiet: bool) -> Result<()> {
    let cfg = load_dev_config()?;
    let actions = install_omarchy_plugin(
        &cfg,
        InstallProfile::Dev,
        &InstallPluginOptions {
            dry_run,
            quiet,
            ..Default::default()
        },
    )?;
    if dry_run {
        for line in actions {
            println!("{line}");
        }
        return Ok(());
    }
    if quiet {
        println!("  Omarchy plugin + menu launch prefix installed");
        return Ok(());
    }
    for line in actions {
        println!("{line}");
    }
    Ok(())
}

fn cmd_dev_install_walker_inner(dry_run: bool, quiet: bool) -> Result<()> {
    let cfg = load_dev_config()?;
    let actions = install_walker(
        &cfg,
        &InstallWalkerOptions {
            dry_run,
            quiet,
            skip_if_missing: true,
        },
    )?;
    if dry_run {
        for line in actions {
            println!("{line}");
        }
        return Ok(());
    }
    if quiet {
        for line in actions {
            if line.starts_with("Walker: skipped") {
                continue;
            }
            println!("  {line}");
        }
        return Ok(());
    }
    for line in actions {
        println!("{line}");
    }
    Ok(())
}

fn cmd_dev_install_hypr(
    dry_run: bool,
    quiet: bool,
    workspace: Option<std::path::PathBuf>,
) -> Result<()> {
    cmd_dev_install_hypr_inner(dry_run, quiet, workspace, false)
}

fn cmd_dev_install_hypr_inner(
    dry_run: bool,
    quiet: bool,
    workspace: Option<std::path::PathBuf>,
    skip_reload: bool,
) -> Result<()> {
    let cfg = load_dev_config()?;
    let options = InstallHyprOptions {
        dry_run,
        workspace_root: workspace,
        profile: Some(InstallProfile::Dev),
        omarchy_integration: true,
        skip_bins_install: false,
        skip_reload,
        quiet,
    };
    let actions = install_hypr(&cfg, &options)?;
    if dry_run {
        for line in actions {
            println!("{line}");
        }
        return Ok(());
    }
    TaskService::with_config(cfg.clone())?.reset_navigation_layout()?;
    if quiet {
        println!("  Hyprland integration installed");
        return Ok(());
    }
    println!("Installed dev Hyprland integration.");
    if !actions.is_empty() {
        println!("Applied: {}.", actions.join(", "));
    }
    println!(
        "CLI: use `tsk` on PATH ({})",
        tsk_core::path_tsk_is_usable(&cfg).1,
    );
    println!("Start the dev daemon manually: scripts/dev.sh daemon");
    println!("Reset workspace layout memory (per-monitor mappings cleared).");
    Ok(())
}

fn cmd_dev_install_waybar(
    dry_run: bool,
    quiet: bool,
    workspace: Option<std::path::PathBuf>,
) -> Result<()> {
    cmd_dev_install_waybar_inner(dry_run, quiet, workspace, false)
}

fn cmd_dev_install_waybar_inner(
    dry_run: bool,
    quiet: bool,
    workspace: Option<std::path::PathBuf>,
    skip_reload: bool,
) -> Result<()> {
    let cfg = load_dev_config()?;
    let options = InstallWaybarOptions {
        dry_run,
        workspace_root: workspace,
        skip_module_build: false,
        skip_reload,
        quiet,
    };
    let actions = install_waybar(&cfg, &options)?;
    if dry_run {
        for line in actions {
            println!("{line}");
        }
        return Ok(());
    }
    if quiet {
        println!("  Waybar integration installed");
        return Ok(());
    }
    println!("Installed dev Waybar integration.");
    if !actions.is_empty() {
        println!("Applied: {}.", actions.join(", "));
    }
    Ok(())
}

fn cmd_dev_uninstall_all() -> Result<()> {
    cmd_dev_uninstall_waybar()?;
    cmd_dev_uninstall_hypr(false)?;
    match tsk_core::remove_packaged_path_shadows() {
        Ok(actions) => {
            for line in actions {
                println!("{line}");
            }
        }
        Err(err) => eprintln!("warning: {err}"),
    }
    Ok(())
}

fn cmd_dev_uninstall_hypr(keep_files: bool) -> Result<()> {
    let cfg = load_dev_config()?;
    let actions = uninstall_hypr(&cfg, keep_files)?;
    println!("Uninstalled dev Hyprland integration.");
    if !actions.is_empty() {
        println!("Applied: {}.", actions.join(", "));
    }
    Ok(())
}

fn cmd_dev_uninstall_waybar() -> Result<()> {
    let cfg = load_dev_config()?;
    let actions = uninstall_waybar(&cfg)?;
    println!("Uninstalled dev Waybar integration.");
    if !actions.is_empty() {
        println!("Applied: {}.", actions.join(", "));
    }
    Ok(())
}

fn cmd_reset_layout() -> Result<()> {
    TaskService::with_defaults()?.reset_navigation_layout()?;
    println!("Cleared last-workspace and per-monitor layout memory.");
    Ok(())
}

fn cmd_integration_status(cfg: tsk_core::TskConfig) -> Result<()> {
    let profile = profile_for_config(&cfg);
    let session_active = tsk_core::dev_session_active();
    println!(
        "Profile: {profile:?} ({})",
        cfg.install_hypr_share_dir.display()
    );
    if session_active {
        println!("Session: active (dev enter running)");
        if let Some(bin) = tsk_core::dev_session_binary() {
            println!("  binary: {}", bin.display());
        }
    } else {
        println!("Session: inactive");
    }
    let h = install_hypr_status(&cfg)?;
    let w = install_waybar_status(&cfg)?;
    if h.get("installed")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        println!("Hyprland integration: installed");
        if let Some(p) = h.get("config_path").and_then(|v| v.as_str()) {
            println!("  config: {p}");
        }
    } else {
        println!("Hyprland integration: not installed");
    }
    if w.get("installed")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        println!("Waybar integration: installed");
    } else {
        println!("Waybar integration: not installed");
    }
    let walker = install_walker_status(&cfg)?;
    if walker
        .get("installed")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        println!("Walker integration: installed");
        if let Some(p) = walker.get("config_path").and_then(|v| v.as_str()) {
            println!("  elephant: {p}");
        }
        let prefix_ok = walker
            .get("launch_prefix_set")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let terminal_ok = walker
            .get("terminal_cmd_set")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        println!(
            "  launch_prefix: {}",
            if prefix_ok { "ok" } else { "missing" }
        );
        println!(
            "  terminal_cmd: {}",
            if terminal_ok { "ok" } else { "missing" }
        );
    } else {
        println!("Walker integration: not installed");
    }
    let chromium = install_chromium_status(&cfg)?;
    if chromium
        .get("installed")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        println!("Chromium integration: installed");
        if let Some(id) = chromium.get("extension_id").and_then(|v| v.as_str()) {
            println!("  extension id: {id}");
        }
        if let Some(p) = chromium.get("external_json").and_then(|v| v.as_str()) {
            println!("  external: {p}");
        }
    } else if chromium
        .get("detected")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        println!(
            "Chromium integration: not installed (Chromium detected — `tsk install chromium`)"
        );
    } else {
        println!("Chromium integration: not detected");
    }
    if profile.install_systemd() {
        let s = install_systemd_status(&cfg)?;
        if s.get("installed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            println!("Systemd daemon service: installed");
            if let Some(p) = s.get("unit_path").and_then(|v| v.as_str()) {
                println!("  unit: {p}");
            }
            let enabled = s.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
            let active = s.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
            println!("  enabled: {enabled}, active: {active}");
        } else {
            println!("Systemd daemon service: not installed");
        }
    } else {
        println!("Systemd daemon service: skipped (dev profile — run `scripts/dev.sh daemon`)");
    }
    Ok(())
}

fn echo_taskspace() -> Result<()> {
    println!("Taskspace: {}", client()?.taskspace_label()?);
    Ok(())
}

fn cmd_taskspace_default() -> Result<()> {
    client()?.context_default()?;
    echo_taskspace()
}

fn cmd_taskspace_current() -> Result<()> {
    println!("{}", client()?.taskspace_label()?);
    Ok(())
}

fn cmd_workspace_go(index: i32) -> Result<()> {
    let name = client()?
        .workspace_go(index)?
        .ok_or_else(|| TskError::Other("Workspace not available in current taskspace".into()))?;
    println!("{name}");
    Ok(())
}

fn cmd_workspace_remember(index: i32) -> Result<()> {
    client()?.remember_workspace_go(index)?;
    Ok(())
}

fn cmd_workspace_dispatch(index: i32) -> Result<()> {
    TaskService::with_defaults()?.workspace_dispatch(index)?;
    Ok(())
}

fn cmd_workspace_switch(index: i32) -> Result<()> {
    let svc = TaskService::with_defaults()?;
    svc.workspace_dispatch(index)?;
    std::thread::spawn(move || {
        let _ = TaskService::with_defaults().and_then(|s| s.remember_workspace_go(index));
    });
    Ok(())
}

fn cmd_workspace_move_dispatch(index: i32) -> Result<()> {
    TaskService::with_defaults()?.workspace_move_dispatch(index)?;
    Ok(())
}

fn cmd_workspace_next(no_wrap: bool) -> Result<()> {
    if let Some(name) = client()?.workspace_next(!no_wrap)? {
        println!("{name}");
    }
    Ok(())
}

fn cmd_workspace_prev(no_wrap: bool) -> Result<()> {
    if let Some(name) = client()?.workspace_prev(!no_wrap)? {
        println!("{name}");
    }
    Ok(())
}

fn cmd_workspace_goto(name: &str) -> Result<()> {
    let result = client()?
        .workspace_goto(name)?
        .ok_or_else(|| TskError::Other("Workspace not reachable".into()))?;
    println!("{result}");
    Ok(())
}

fn cmd_checkout_add(suffix: &str, from: Option<&str>) -> Result<()> {
    let cwd = std::env::current_dir().ok();
    let env_task_id = std::env::var("TSK_TASK_ID").ok();
    let dest = TaskService::with_defaults()?.add_sibling_checkout(
        suffix,
        from,
        cwd.as_deref(),
        env_task_id.as_deref(),
    )?;
    println!("{}", dest.display());
    Ok(())
}

fn cmd_checkout_update_stale(path: Option<&std::path::Path>, task: Option<&str>) -> Result<()> {
    let checkout = if let Some(path) = path {
        path.to_path_buf()
    } else if let Some(name) = task {
        let t = client()?.resolve_task(name)?;
        t.repo_path
    } else {
        let cwd = std::env::current_dir().map_err(|source| TskError::Other(source.to_string()))?;
        detect_vcs_root(Some(&cwd)).ok_or_else(|| TskError::NotARepo { path: cwd })?
    };
    tsk_core::reconnect_jj_workspace(&checkout)?;
    println!("Updated stale workspace: {}", checkout.display());
    Ok(())
}

fn cmd_task_new(
    name: &str,
    switch: bool,
    scratch: bool,
    repo_path: Option<&std::path::Path>,
    no_worktree: bool,
    container: bool,
    from: Option<&str>,
    from_current: bool,
    from_workspace: Option<&str>,
    handoff: Option<&str>,
) -> Result<()> {
    if scratch && repo_path.is_some() {
        return Err(TskError::Other(
            "Use either --scratch or --repo-path, not both".into(),
        ));
    }
    let fork_from = parse_task_fork_from(from, from_current, from_workspace)?;
    if scratch && !fork_from.is_default() {
        return Err(TskError::ForkRequiresLinkedCheckout);
    }
    if no_worktree && !fork_from.is_default() {
        return Err(TskError::ForkRequiresLinkedCheckout);
    }
    let handoff_markdown = match handoff {
        Some(path) => Some(read_handoff_input(Some(path))?),
        None => None,
    };
    let repo = match (scratch, repo_path) {
        (true, None) => TaskRepoSource::Scratch,
        (false, Some(path)) => TaskRepoSource::Path(path.to_path_buf()),
        (false, None) => TaskRepoSource::Auto,
        (true, Some(_)) => unreachable!(),
    };
    let repo_options = tsk_core::TaskRepoOptions {
        create_worktree: !no_worktree,
        container_isolation: container,
        defer_container_create: container,
        fork_from,
    };
    // Defer switch when creating a container so Distrobox progress stays visible
    // (switch closes the task TUI / changes focus mid-create).
    let task = client()?.create_task(
        name,
        switch && !container,
        repo,
        repo_options,
        handoff_markdown.as_deref(),
    )?;
    println!(
        "Created task {} → workspaces {}-1..{}-{}",
        task.id, task.id, task.id, task.workspace_count
    );
    println!(
        "Repo: {} ({})",
        repo_label(&task.repo_path),
        task.repo_path.display()
    );
    if handoff_markdown.is_some() {
        let cfg = load_config()?;
        let path = tsk_core::handoff_path(&tsk_core::task_data_dir(&cfg, &task.id));
        println!("Handoff: {}", path.display());
    }
    if container {
        let cfg = load_config()?;
        let task_home = tsk_core::task_data_dir(&cfg, &task.id);
        println!("Container: {} (Distrobox isolation)", task.container_name);
        tsk_core::create_container_with_progress(
            &task.container_name,
            &task_home,
            &cfg.distrobox_image,
            |line| println!("{line}"),
        )?;
        if switch {
            client()?.switch_task(&task.id)?;
        }
        if let Err(err) = client()?.run_on_create_hook(&task.id) {
            eprintln!("tsk: on_create hook: {err}");
        }
    }
    if let Some(home) = task.repo_path.parent() {
        if home.file_name().is_some_and(|n| n == task.id.as_str()) {
            println!("Task home: {}", home.display());
        }
    }
    Ok(())
}

fn cmd_task_fork(
    name: &str,
    switch: bool,
    no_worktree: bool,
    repo_path: Option<&std::path::Path>,
    from: Option<&str>,
    from_current: bool,
    from_workspace: Option<&str>,
    handoff: Option<&str>,
    goal: Option<&str>,
    success: Option<&str>,
    open_editor: bool,
) -> Result<()> {
    let explicit_fork = from.is_some() || from_current || from_workspace.is_some();
    if no_worktree && explicit_fork {
        return Err(TskError::Other(
            "chat-only --no-worktree cannot be combined with --from / --from-current / --from-workspace"
                .into(),
        ));
    }
    if goal.is_some() != success.is_some() {
        return Err(TskError::Other(
            "Use both --goal and --success together (or pass --handoff)".into(),
        ));
    }

    let handoff_markdown = if let Some(path) = handoff {
        Some(read_handoff_input(Some(path))?)
    } else if let (Some(g), Some(s)) = (goal, success) {
        Some(tsk_core::handoff_from_goal_success(g, s)?)
    } else {
        None
    };

    let resolved_repo = resolve_fork_repo_path(repo_path, from_workspace)?;
    let fork_from = if no_worktree {
        ForkFrom::Default
    } else if explicit_fork {
        parse_task_fork_from(from, from_current, from_workspace)?
    } else {
        // Linked fork defaults to the live checkout (@ / HEAD).
        ForkFrom::Current {
            fallback_task_id: std::env::var("TSK_TASK_ID")
                .ok()
                .map(|id| id.trim().to_string())
                .filter(|id| !id.is_empty()),
        }
    };

    let repo = TaskRepoSource::Path(resolved_repo);
    let repo_options = tsk_core::TaskRepoOptions {
        create_worktree: !no_worktree,
        container_isolation: false,
        defer_container_create: false,
        fork_from,
    };
    let task = client()?.create_task(
        name,
        switch,
        repo,
        repo_options,
        handoff_markdown.as_deref(),
    )?;
    println!(
        "Forked task {} → workspaces {}-1..{}-{}",
        task.id, task.id, task.id, task.workspace_count
    );
    println!(
        "Repo: {} ({})",
        repo_label(&task.repo_path),
        task.repo_path.display()
    );
    if handoff_markdown.is_some() {
        let cfg = load_config()?;
        let path = tsk_core::handoff_path(&tsk_core::task_data_dir(&cfg, &task.id));
        println!("Handoff: {}", path.display());
    }
    if open_editor {
        client()?.open_editor(Some(&task.id))?;
    }
    Ok(())
}

/// Resolve the source checkout for `tsk task fork`.
fn resolve_fork_repo_path(
    repo_path: Option<&std::path::Path>,
    from_workspace: Option<&str>,
) -> Result<std::path::PathBuf> {
    if let Some(path) = repo_path {
        return Ok(path.to_path_buf());
    }
    let svc = client()?;
    if let Some(name) = from_workspace {
        let task = svc.resolve_task(name)?;
        if let Some(source) = task
            .source_repo_path
            .as_ref()
            .filter(|p| !p.as_os_str().is_empty())
        {
            return Ok(source.clone());
        }
        if !task.repo_path.as_os_str().is_empty() {
            return Ok(task.repo_path);
        }
        return Err(TskError::ScratchHasNoLinkedRepo { id: task.id });
    }
    if let Ok(task) = resolve_current_or_named_task(None) {
        if let Some(source) = task
            .source_repo_path
            .as_ref()
            .filter(|p| !p.as_os_str().is_empty())
        {
            return Ok(source.clone());
        }
        if !is_scratch_task(&task) && !task.repo_path.as_os_str().is_empty() {
            return Ok(task.repo_path);
        }
    }
    let cwd = std::env::current_dir().map_err(|source| TskError::Other(source.to_string()))?;
    let root = detect_vcs_root(Some(&cwd))
        .ok_or_else(|| TskError::NoCheckoutToFork { path: cwd.clone() })?;
    Ok(root)
}

fn read_handoff_input(from: Option<&str>) -> Result<String> {
    match from {
        None | Some("-") => {
            use std::io::Read;
            let mut buf = String::new();
            std::io::stdin()
                .read_to_string(&mut buf)
                .map_err(|source| TskError::Read {
                    path: std::path::PathBuf::from("<stdin>"),
                    source,
                })?;
            Ok(buf)
        }
        Some(path) => {
            let path = std::path::PathBuf::from(path);
            std::fs::read_to_string(&path).map_err(|source| TskError::Read { path, source })
        }
    }
}

fn cmd_task_handoff(name_or_id: Option<&str>, validate: bool) -> Result<()> {
    let task = resolve_current_or_named_task(name_or_id)?;
    let client = client()?;
    if validate {
        client.validate_handoff(&task.id)?;
        let (path, _) = client.handoff_status(&task.id)?;
        println!("valid: {}", path.display());
        return Ok(());
    }
    let (path, exists) = client.handoff_status(&task.id)?;
    if exists {
        println!("{}", path.display());
    } else {
        println!("{} (missing)", path.display());
    }
    Ok(())
}

fn cmd_task_instruct(name_or_id: Option<&str>, from: Option<&str>) -> Result<()> {
    let task = resolve_current_or_named_task(name_or_id)?;
    let markdown = read_handoff_input(from)?;
    let path = client()?.instruct_task(&task.id, &markdown)?;
    println!("Wrote {}", path.display());
    Ok(())
}

fn parse_task_fork_from(
    from: Option<&str>,
    from_current: bool,
    from_workspace: Option<&str>,
) -> Result<ForkFrom> {
    match (from, from_current, from_workspace) {
        (None, false, None) => Ok(ForkFrom::Default),
        (Some(rev), false, None) => {
            let rev = rev.trim();
            if rev.is_empty() {
                return Err(TskError::Other("--from requires a revision".into()));
            }
            Ok(ForkFrom::Revision(rev.to_string()))
        }
        (None, true, None) => Ok(ForkFrom::Current {
            fallback_task_id: std::env::var("TSK_TASK_ID")
                .ok()
                .map(|id| id.trim().to_string())
                .filter(|id| !id.is_empty()),
        }),
        (None, false, Some(name)) => {
            let name = name.trim();
            if name.is_empty() {
                return Err(TskError::Other("--from-workspace requires a name".into()));
            }
            Ok(ForkFrom::Workspace(name.to_string()))
        }
        _ => Err(TskError::Other(
            "Use only one of --from, --from-current, or --from-workspace".into(),
        )),
    }
}

fn cmd_repo_add(dir: Option<&std::path::Path>) -> Result<()> {
    let start = dir
        .map(std::path::Path::to_path_buf)
        .or_else(|| std::env::current_dir().ok())
        .ok_or_else(|| TskError::Other("Could not resolve directory".into()))?;
    let existing = load_repos([])?;
    let repo = register_repo(&start, &existing)?;
    println!("Registered {} → {}", repo.name, repo.path.display());
    println!(
        "Settings: {}",
        tsk_core::repo_config_path(&repo.path).display()
    );
    Ok(())
}

fn cmd_repo_list(json: bool) -> Result<()> {
    let repos = load_repos([])?;
    if json {
        let items: Vec<_> = repos
            .iter()
            .map(|repo| {
                serde_json::json!({
                    "id": repo.id,
                    "name": repo.name,
                    "path": repo.path,
                    "url": repo.url,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string(&items).map_err(|e| TskError::Other(e.to_string()))?
        );
        return Ok(());
    }
    if repos.is_empty() {
        println!("No repos registered — run `tsk repo add` from a checkout");
        return Ok(());
    }
    for repo in repos {
        println!("{:<20}  {}  {}", repo.id, repo.name, repo.path.display());
    }
    Ok(())
}

fn cmd_repo_remove(id_or_path: &str) -> Result<()> {
    let client = client()?;
    let active = client.list_active_tasks()?;
    let archived = client.list_archived_tasks()?;
    let all_tasks: Vec<_> = active.into_iter().chain(archived).collect();

    let repos = load_repos([])?;
    let repo = find_repo(&repos, id_or_path)
        .cloned()
        .or_else(|| {
            let path = std::path::PathBuf::from(id_or_path);
            find_repo_by_path(&repos, &path).cloned()
        })
        .ok_or_else(|| TskError::Other(format!("Unknown repo '{id_or_path}'")))?;
    ensure_repo_removable(&repo, &all_tasks)?;
    unregister_repo(&repo.path)?;
    println!("Removed {}", repo.path.display());
    Ok(())
}

fn cmd_repo_root(dir: Option<&std::path::Path>) -> Result<()> {
    match detect_vcs_root(dir) {
        Some(root) => {
            println!("{}", root.display());
            Ok(())
        }
        None => Err(TskError::Other(format!(
            "No git or jj repo found{}",
            dir.map(|d| format!(" in {}", d.display()))
                .unwrap_or_else(|| " from current directory".into())
        ))),
    }
}

fn cmd_task_archive(name_or_id: &str) -> Result<()> {
    let svc = client()?;
    let task = svc.resolve_task(name_or_id)?;
    let preview = svc.preview_task_teardown(&task.id)?;
    svc.archive_task(&task.id)?;
    println!("Archived {}", task.id);
    if preview.window_count > 0 {
        println!("Closed {} window(s).", preview.window_count);
    }
    if preview.container_exists {
        println!("Stopped container {}.", preview.container_name);
    }
    println!("Task files kept at {}.", preview.data_dir.display());
    Ok(())
}

fn cmd_task_restore(name_or_id: &str) -> Result<()> {
    let svc = client()?;
    let task = svc.resolve_task(name_or_id)?;
    let preview = svc.preview_task_teardown(&task.id)?;
    svc.restore_task(&task.id)?;
    println!("Restored {}", task.id);
    if preview.container_exists {
        println!("Started container {}.", preview.container_name);
    }
    println!("Task files at {}.", preview.data_dir.display());
    Ok(())
}

fn cmd_task_rename(name_or_id: &str, new_name: &str) -> Result<()> {
    let svc = client()?;
    let task = svc.resolve_task(name_or_id)?;
    let renamed = svc.rename_task(&task.id, new_name)?;
    println!("Renamed {} → \"{}\"", renamed.id, renamed.name);
    Ok(())
}

fn cmd_task_delete(name_or_id: &str) -> Result<()> {
    let svc = client()?;
    let task = svc.resolve_task(name_or_id)?;
    let preview = svc.preview_task_teardown(&task.id)?;
    svc.delete_task(&task.id)?;
    println!("Deleted {}", task.id);
    if preview.window_count > 0 {
        println!("Closed {} window(s).", preview.window_count);
    }
    if preview.container_exists {
        println!("Removed container {}.", preview.container_name);
    }
    if preview.data_dir.exists() {
        println!("Removed task data at {}.", preview.data_dir.display());
    }
    Ok(())
}

fn cmd_task_list(json: bool, include_archived: bool) -> Result<()> {
    let svc = client()?;
    let cfg = load_config()?;
    if json {
        let items = svc.tasks_for_menu()?;
        if include_archived {
            let mut archived_tasks = svc.list_archived_tasks()?;
            archived_tasks.sort_by(|a, b| a.cmp_access_order(b));
            let archived: Vec<_> = archived_tasks
                .into_iter()
                .map(|t| {
                    let goal = tsk_core::task_handoff_goal(&tsk_core::task_data_dir(&cfg, &t.id));
                    serde_json::json!({
                        "id": t.id,
                        "name": t.name,
                        "status": t.status.as_str(),
                        "kind": "task",
                        "current": false,
                        "repo_name": tsk_core::menu_repo_name(&t),
                        "last_active_at": t.last_active_at,
                        "repo_path": t.repo_path,
                        "source_repo_path": t.source_repo_path,
                        "goal": goal,
                    })
                })
                .collect();
            println!(
                "{}",
                serde_json::to_string(&serde_json::json!({
                    "active": items,
                    "archived": archived,
                }))
                .map_err(|e| TskError::Other(e.to_string()))?
            );
        } else {
            println!(
                "{}",
                serde_json::to_string(&items).map_err(|e| TskError::Other(e.to_string()))?
            );
        }
        return Ok(());
    }
    let mut tasks = svc.list_active_tasks()?;
    tasks.sort_by(|a, b| a.cmp_access_order(b));
    if tasks.is_empty() && !include_archived {
        println!("No tasks.");
        return Ok(());
    }
    for t in tasks {
        print_task_line(&cfg, &t);
    }
    if include_archived {
        let mut archived = svc.list_archived_tasks()?;
        archived.sort_by(|a, b| a.cmp_access_order(b));
        if !archived.is_empty() {
            println!();
            println!("Archived:");
            for t in archived {
                print_task_line(&cfg, &t);
            }
        }
    }
    Ok(())
}

fn print_task_line(cfg: &tsk_core::TskConfig, t: &tsk_core::Task) {
    let goal = tsk_core::task_handoff_goal(&tsk_core::task_data_dir(cfg, &t.id))
        .unwrap_or_else(|| "—".into());
    let age = t.last_active_age();
    println!(
        "{:<20} {:<8} {:<10} {:<8}  {}  {}",
        truncate_display(&t.name, 20),
        t.status.as_str(),
        age,
        truncate_display(&t.id, 8),
        truncate_display(&goal, 40),
        t.repo_path.display()
    );
}

fn truncate_display(s: &str, max: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max {
            break;
        }
        out.push(ch);
    }
    out
}

fn cmd_task_switch(name_or_id: &str) -> Result<()> {
    let svc = client()?;
    let task = svc.resolve_task(name_or_id)?;
    let switched = svc.switch_task(&task.id)?;
    let state = svc.load_state()?;
    let workspace = tsk_core::primary_task_workspace(
        &switched.id,
        state.default_workspace_count,
        &state.global_workspace_slots,
    );
    println!("Switched to task:{} → {workspace}", switched.id);
    Ok(())
}

fn cmd_task_current() -> Result<()> {
    let state = client()?.load_state()?;
    if let Some(id) = state.current_task_id {
        println!("{id}");
    } else {
        println!("(none)");
    }
    Ok(())
}

fn cmd_task_terminal(name_or_id: Option<&str>, host: bool) -> Result<()> {
    let svc = client()?;
    let task_id = if host {
        None
    } else if let Some(name) = name_or_id {
        Some(svc.direct().resolve_task(name)?.id)
    } else {
        None
    };
    svc.open_terminal(task_id.as_deref(), host)
}

fn cmd_task_editor(name_or_id: Option<&str>) -> Result<()> {
    let svc = client()?;
    let task_id = if let Some(name) = name_or_id {
        Some(svc.direct().resolve_task(name)?.id)
    } else {
        None
    };
    svc.open_editor(task_id.as_deref())
}

fn cmd_task_browser(name_or_id: Option<&str>, host: bool, url: Option<&str>) -> Result<()> {
    let task_id = if host {
        None
    } else if let Some(name) = name_or_id {
        Some(client()?.resolve_task(name)?.id)
    } else {
        None
    };
    if let Some(url) = url {
        let refs = [url];
        return client()?.open_url(&refs, task_id.as_deref(), host);
    }
    client()?.open_browser(task_id.as_deref(), host)
}

fn resolve_current_or_named_task(name_or_id: Option<&str>) -> Result<tsk_core::Task> {
    let svc = client()?;
    if let Some(name) = name_or_id {
        return svc.resolve_task(name);
    }
    let state = svc.load_state()?;
    let id = state
        .current_task_id
        .ok_or_else(|| TskError::Other("No current task (switch to a taskspace first)".into()))?;
    svc.resolve_task(&id)
}

fn cmd_chromium_status() -> Result<()> {
    let cfg = load_config()?;
    let path = live_windows_path(&cfg);
    println!("Live snapshot: {}", path.display());
    match read_live_windows(&cfg)? {
        Some(live) => {
            println!("  updated: {}", live.updated_at);
            println!("  windows: {}", live.windows.len());
            for window in &live.windows {
                let active = window
                    .tabs
                    .iter()
                    .find(|t| t.active)
                    .or_else(|| window.tabs.first());
                let title = active.map(|t| t.title.as_str()).unwrap_or("");
                let mark = if window.focused { "focused" } else { "       " };
                println!(
                    "    #{} {mark}  {} tab(s)  {title}",
                    window.id,
                    window.tabs.len()
                );
                for tab in &window.tabs {
                    let prefix = if tab.active { "*" } else { " " };
                    println!("      {prefix} {}", tab.url);
                }
            }
        }
        None => {
            println!("  (missing — extension has not written a snapshot yet)");
            println!("  Rebuild tsk, run `tsk install chromium`, fully quit Chromium,");
            println!("  reopen it, then change a tab and run this command again.");
        }
    }

    match resolve_current_or_named_task(None) {
        Ok(task) => {
            let saved = session_path(&cfg, &task.id);
            println!();
            println!("Current task: {} ({})", task.name, task.id);
            println!("Saved session: {}", saved.display());
            match read_task_session(&cfg, &task.id)? {
                Some(session) => {
                    println!("  saved: {}", session.saved_at);
                    println!(
                        "  pending: {}",
                        if session.pending {
                            "yes (frozen until the next Chromium launch)"
                        } else {
                            "no (updated live; next launch with no window reopens these tabs)"
                        }
                    );
                    println!("  windows: {}", session.windows.len());
                    for window in &session.windows {
                        println!(
                            "    workspace {}  {}  ({} url(s))",
                            window.workspace,
                            window.title,
                            window.urls.len()
                        );
                        for url in &window.urls {
                            println!("      {url}");
                        }
                    }
                }
                None => println!(
                    "  (none — open a tab in this taskspace and wait a second, or run `tsk chromium snapshot`)"
                ),
            }
        }
        Err(_) => {
            println!();
            println!("Current task: (none)");
        }
    }
    Ok(())
}

fn cmd_chromium_snapshot() -> Result<()> {
    let cfg = load_config()?;
    let task = resolve_current_or_named_task(None)?;
    if read_live_windows(&cfg)?.is_none() {
        return Err(TskError::Other(
            "No live Chromium snapshot yet. Run `tsk chromium status` for setup steps.".into(),
        ));
    }
    let session = capture_and_save(&cfg, &task)?;
    let path = session_path(&cfg, &task.id);
    let tabs: usize = session.windows.iter().map(|w| w.urls.len()).sum();
    println!(
        "Saved {} window(s), {tabs} tab(s) for {} → {}",
        session.windows.len(),
        task.name,
        path.display()
    );
    if session.windows.is_empty() {
        println!(
            "Nothing matched. Confirm a Chromium window is on this task's workspace and `tsk chromium status` shows that tab."
        );
    }
    Ok(())
}

fn cmd_chromium_restore(name_or_id: Option<&str>) -> Result<()> {
    let cfg = load_config()?;
    let task = resolve_current_or_named_task(name_or_id)?;
    let opened = restore_saved(&cfg, &task)?;
    if opened == 0 {
        println!("No saved Chromium session for {} ({})", task.name, task.id);
    } else {
        println!("Reopened {opened} Chromium window(s) for {}", task.name);
    }
    Ok(())
}

fn cmd_open(urls: &[String], host: bool, task: Option<&str>) -> Result<()> {
    let task_id = if host {
        None
    } else if let Some(name) = task {
        Some(client()?.resolve_task(name)?.id)
    } else {
        None
    };

    let http_urls: Vec<&str> = urls
        .iter()
        .map(String::as_str)
        .filter(|url| is_http_url(url))
        .collect();
    if http_urls.is_empty() && !host {
        let refs: Vec<&str> = urls.iter().map(String::as_str).collect();
        return client()?.open_url(&refs, task_id.as_deref(), true);
    }
    client()?.open_url(&http_urls, task_id.as_deref(), host)
}

fn cmd_task_tui() -> Result<()> {
    tsk_tui::run()
}

fn cmd_task_tui_launch() -> Result<()> {
    launch_task_tui()
}

fn cmd_waybar_install_status() -> Result<()> {
    let cfg = load_config()?;
    let status = install_waybar_status(&cfg)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&status).map_err(|e| TskError::Other(e.to_string()))?
    );
    Ok(())
}

fn cmd_waybar_module(name: &str, index: usize) -> Result<()> {
    let registry = Registry::with_defaults()?;
    let state = registry.load_state()?;
    let modules = build_all_modules(&state, true);
    let key = match name {
        "task" => "task".to_string(),
        "workspace" => workspace_module_key(index),
        _ => unreachable!(),
    };
    let module = modules.get(&key).cloned().unwrap_or_default();
    print!(
        "{}",
        serde_json::to_string(&module).map_err(|e| TskError::Other(e.to_string()))?
    );
    Ok(())
}

fn cmd_bar_status() -> Result<()> {
    let registry = Registry::with_defaults()?;
    let state = registry.load_state()?;
    let data = tsk_core::build_bar_status(&state, true);
    println!(
        "{}",
        serde_json::to_string(&data).map_err(|e| TskError::Other(e.to_string()))?
    );
    Ok(())
}

fn cmd_debug_trace_show(last: usize) -> Result<()> {
    print!("{}", tail_raw(last)?);
    Ok(())
}

fn cmd_debug_trace_analyze() -> Result<()> {
    let report = analyze_recent_latency();
    print!("{}", format_report(&report));
    Ok(())
}

fn cmd_debug_trace_clear() -> Result<()> {
    clear_log()?;
    println!("Cleared trace log.");
    Ok(())
}

fn cmd_debug_trace_path() -> Result<()> {
    match trace_path() {
        Some(path) => println!("{}", path.display()),
        None => println!("(no runtime dir — set XDG_RUNTIME_DIR)"),
    }
    Ok(())
}

fn cmd_debug_trace_workspace(index: i32, clear: bool, wait_ms: u64) -> Result<()> {
    if clear {
        clear_log()?;
    }
    eprintln!("Note: this traces `workspace switch` (the keybind path). Omarchy bar clicks use the same command.\n");
    enable_for_process();
    cmd_workspace_switch(index)?;
    std::thread::sleep(std::time::Duration::from_millis(wait_ms));
    print!("{}", format_report(&analyze_recent_latency()));
    Ok(())
}

fn cmd_debug_hyprland_socket() -> Result<()> {
    let d = diagnose_socket2();
    println!("Hyprland socket2 event socket");
    println!("  available: {}", d.available);
    if let Some(sig) = &d.hyprland_instance_signature {
        println!("  HYPRLAND_INSTANCE_SIGNATURE: {sig}");
    } else {
        println!("  HYPRLAND_INSTANCE_SIGNATURE: (not set)");
    }
    if let Some(runtime) = &d.xdg_runtime_dir {
        println!("  XDG_RUNTIME_DIR: {}", runtime.display());
    } else {
        println!("  XDG_RUNTIME_DIR: (not set)");
    }
    if let Some(path) = &d.path {
        println!("  path: {}", path.display());
    }
    println!("  reason: {}", d.reason);
    if !d.candidates.is_empty() {
        println!("  candidates:");
        for (path, status) in &d.candidates {
            println!("    [{}] {}", status, path.display());
        }
    }
    if !d.available {
        std::process::exit(1);
    }
    Ok(())
}

fn cmd_debug_hypr_log_show(last: usize) -> Result<()> {
    let text = tail_hypr_log(last)?;
    if text.is_empty() {
        if let Some(path) = hypr_log_path() {
            println!("No hyprctl log entries yet ({})", path.display());
        } else {
            println!("No hyprctl log path (XDG_RUNTIME_DIR unavailable).");
        }
    } else {
        println!("{text}");
    }
    Ok(())
}

fn cmd_debug_hypr_log_clear() -> Result<()> {
    clear_hypr_log()?;
    println!("Cleared hyprctl log.");
    Ok(())
}

fn cmd_debug_hypr_log_path() -> Result<()> {
    match hypr_log_path() {
        Some(path) => println!("{}", path.display()),
        None => {
            println!("(XDG_RUNTIME_DIR unavailable)");
            std::process::exit(1);
        }
    }
    Ok(())
}

fn daemon_uses_systemd() -> Result<bool> {
    let cfg = load_config()?;
    Ok(!is_dev_config(&cfg) && is_systemd_unit_installed())
}

fn cmd_daemon_start() -> Result<()> {
    if is_daemon_running() {
        println!("Daemon already running.");
        return Ok(());
    }
    if daemon_uses_systemd()? {
        systemd_start()?;
        wait_for_daemon("started")?;
        return Ok(());
    }
    spawn_daemon_and_wait()?;
    println!("Daemon started.");
    Ok(())
}

fn cmd_daemon_restart() -> Result<()> {
    if daemon_uses_systemd()? {
        let was_running = is_daemon_running();
        systemd_restart()?;
        wait_for_daemon(if was_running { "restarted" } else { "started" })?;
        return Ok(());
    }
    let was_running = stop_daemon()?;
    if was_running {
        println!("Daemon stopped.");
    }
    spawn_daemon_and_wait()?;
    if was_running {
        println!("Daemon restarted.");
    } else {
        println!("Daemon started.");
    }
    Ok(())
}

fn wait_for_daemon(action: &str) -> Result<()> {
    for _ in 0..50 {
        if ping_daemon()? {
            println!("Daemon {action}.");
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(TskError::Other(format!(
        "daemon did not become reachable after systemd {action}"
    )))
}

fn spawn_daemon_and_wait() -> Result<()> {
    let exe = std::env::current_exe().map_err(|e| TskError::Other(e.to_string()))?;
    let mut child = std::process::Command::new(exe)
        .args(["daemon", "run"])
        .envs(std::env::vars())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| TskError::Other(format!("failed to spawn daemon: {e}")))?;

    for _ in 0..50 {
        if ping_daemon()? {
            return Ok(());
        }
        if let Ok(Some(status)) = child.try_wait() {
            let stderr = child
                .stderr
                .take()
                .map(|mut pipe| {
                    use std::io::Read;
                    let mut buf = String::new();
                    let _ = pipe.read_to_string(&mut buf);
                    buf.trim().to_string()
                })
                .unwrap_or_default();
            let detail = if stderr.is_empty() {
                format!("exit status {status}")
            } else {
                format!("exit status {status}: {stderr}")
            };
            return Err(TskError::Other(format!(
                "daemon failed to start ({detail})"
            )));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    let _ = child.kill();
    let stderr = child
        .stderr
        .take()
        .map(|mut pipe| {
            use std::io::Read;
            let mut buf = String::new();
            let _ = pipe.read_to_string(&mut buf);
            buf.trim().to_string()
        })
        .unwrap_or_default();
    let mut message = "daemon process started but did not become reachable".to_string();
    if !stderr.is_empty() {
        message.push_str(": ");
        message.push_str(&stderr);
    }
    Err(TskError::Other(message))
}

fn cmd_daemon_run() -> Result<()> {
    if std::env::var_os("TSK_QUIET").is_none() {
        eprintln!("Starting tsk daemon (foreground)...");
    }
    DaemonServer::new()?.run_foreground()
}

fn cmd_daemon_stop() -> Result<()> {
    if daemon_uses_systemd()? {
        systemd_stop()?;
        println!("Daemon stopped.");
        return Ok(());
    }
    if stop_daemon()? {
        println!("Daemon stopped.");
    } else {
        println!("Daemon is not running.");
    }
    Ok(())
}

fn cmd_daemon_status() -> Result<()> {
    if is_systemd_unit_installed() {
        let active = systemctl_is_active().unwrap_or(false);
        let path = daemon_socket_path()?;
        if is_daemon_running() {
            println!("running (systemd, {})", path.display());
        } else if active {
            println!(
                "systemd unit active but daemon not reachable ({})",
                path.display()
            );
        } else {
            println!("stopped (systemd unit inactive; CLI will use direct mode)");
        }
        return Ok(());
    }
    if is_daemon_running() {
        let path = daemon_socket_path()?;
        println!("running ({})", path.display());
    } else {
        println!("stopped (CLI will use direct mode)");
    }
    Ok(())
}

#[cfg(test)]
mod alias_tests {
    use super::*;
    use clap::{Command, CommandFactory};

    fn assert_short_aliases(cmd: &Command) {
        let mut seen_one = std::collections::HashSet::new();
        let mut seen = std::collections::HashSet::new();
        for sub in cmd.get_subcommands() {
            if sub.is_hide_set() || sub.get_name() == "help" {
                continue;
            }
            let aliases: Vec<_> = sub.get_visible_aliases().map(str::to_string).collect();
            assert_eq!(
                aliases.len(),
                1,
                "`{}` under `{}` should have exactly one visible alias, got {aliases:?}",
                sub.get_name(),
                cmd.get_name()
            );
            let alias = &aliases[0];
            assert!(
                (1..=2).contains(&alias.len()),
                "`{}` alias `{alias}` must be 1 or 2 letters",
                sub.get_name()
            );
            assert!(
                alias.chars().all(|c| c.is_ascii_lowercase()),
                "`{}` alias `{alias}` must be lowercase ascii letters",
                sub.get_name()
            );
            assert!(
                seen.insert(alias.clone()),
                "duplicate alias `{alias}` under `{}`",
                cmd.get_name()
            );
            if alias.len() == 1 {
                let ch = alias.chars().next().expect("1-letter alias");
                assert!(
                    seen_one.insert(ch),
                    "two 1-letter aliases for '{ch}' under `{}`",
                    cmd.get_name()
                );
            }
            assert_short_aliases(sub);
        }
    }

    #[test]
    fn every_visible_subcommand_has_a_short_alias() {
        let mut cmd = Cli::command();
        cmd.build();
        assert_short_aliases(&cmd);
    }

    #[test]
    fn daily_aliases_parse() {
        let parsed = Cli::try_parse_from(["tsk", "t", "s", "my-feature"]).unwrap();
        assert!(matches!(
            parsed.command,
            Some(Commands::Task {
                command: TaskCommands::Switch { .. }
            })
        ));
        let parsed = Cli::try_parse_from(["tsk", "w", "s", "3"]).unwrap();
        assert!(matches!(
            parsed.command,
            Some(Commands::Workspace(WorkspaceCommands::Switch { index: 3 }))
        ));
        let parsed = Cli::try_parse_from(["tsk", "d", "s"]).unwrap();
        assert!(matches!(
            parsed.command,
            Some(Commands::Daemon(DaemonCommands::Status))
        ));
        let parsed = Cli::try_parse_from(["tsk", "r", "l"]).unwrap();
        assert!(matches!(
            parsed.command,
            Some(Commands::Repo {
                command: RepoCommands::List { .. }
            })
        ));
    }
}
