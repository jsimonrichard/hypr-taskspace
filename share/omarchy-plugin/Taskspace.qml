import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import qs.Commons
import qs.Ui
import "TaskspaceModel.js" as Model

Item {
  id: root

  property string omarchyPath: Quickshell.env("OMARCHY_PATH")
  property var shell: null
  property var manifest: null

  readonly property string tskCmd: "@TSK_CMD@"
  property bool opened: false
  property string tab: "tasks"
  property string screen: "list"
  property string filterText: ""
  property int selectedIndex: 0
  property bool cursorActive: false
  property var activeTasks: []
  property var archivedTasks: []
  property var repos: []
  property string listError: ""
  property string formError: ""
  property string errorTitle: ""
  property string errorDetail: ""
  property string formName: ""
  property string formFocus: "name"
  property int formRepoIndex: 0
  property bool formWorktree: true
  property bool formContainer: false
  property string splitSourceId: ""
  property string splitRepoPath: ""
  property string splitSourceLabel: ""
  property bool formWriteHandoff: false
  property bool formChatOnly: false
  property string formHandoffGoal: ""
  property string formHandoffSuccess: ""
  property string renameName: ""
  property string pendingTab: ""
  property string pendingError: ""
  property string pendingErrorTitle: ""
  property string pendingErrorDetail: ""
  property string actionKind: ""
  property bool holdCommandError: false
  property string repoError: ""
  property string progressLog: ""
  property string progressTaskId: ""
  property bool progressDone: false
  property bool progressFailed: false
  property string confirmAction: ""
  property string confirmId: ""
  property string confirmLabel: ""
  property var lastActionArgs: []
  property string lastActionKind: ""
  property string pendingStaleTaskId: ""
  property string pendingStalePath: ""
  property bool staleRetryUsed: false
  property bool selectCurrentOnRebuild: false
  property int switchSerial: 0
  property bool switchPending: false
  property bool switchOsdOpen: false
  property bool switchFromAction: false
  property string switchOsdMessage: ""
  property string switchOsdIcon: "󱓝"
  property int switchStartRev: 0

  property color background: Color.menu.background
  property color foreground: Color.menu.text
  property color border: Color.menu.border
  property var borderSpec: Border.surfaceSpec("menu", "border", border, Math.max(1, Style.space(2)))
  property color scrim: Color.menu.scrim
  property color selectedBackground: Color.menu.selectedBackground
  property color selectedText: Color.menu.selectedText
  readonly property int cornerRadius: Style.cornerRadius
  property string fontFamily: Style.font.menuFamily
  property int contentMargin: Style.spacing.panelPadding
  property int headerHeight: Math.max(Style.space(34), Style.font.title + Style.spacing.controlPaddingY * 2)
  property int tabHeight: Math.max(Style.space(28), Style.font.body + Style.spacing.controlPaddingY)
  property int footerHeight: Math.max(Style.space(22), Style.font.caption + Style.spacing.xs)
  property int contentSpacing: Style.spacing.md
  property int cardWidth: Math.min(Style.space(480), panel.width - Style.gapsOut * 2)
  property int cardHeight: Math.min(Style.space(560), panel.height - Style.gapsOut * 2)
  property int rowHeight: Math.max(Style.space(50), Style.font.body + Style.font.caption + Style.spacing.rowPaddingX * 2)

  readonly property var formRepoChoices: {
    const scratch = [{ id: "scratch", name: "No repo (scratch workspace)", path: "", kind: "scratch" }]
    const listed = (root.repos || []).map(function(repo) {
      return { id: repo.id, name: repo.name, path: repo.path, kind: "repo" }
    })
    return scratch.concat(listed)
  }

  readonly property var formRepo: {
    const items = root.formRepoChoices
    if (root.formRepoIndex < 0 || root.formRepoIndex >= items.length) return items[0]
    return items[root.formRepoIndex]
  }

  function open(payloadJson) {
    root.closeSwitchFeedback(root.switchSerial)
    let tab = root.pendingTab
    try {
      const payload = JSON.parse(payloadJson || "{}")
      if (payload && payload.tab) tab = payload.tab
    } catch (e) {
    }
    root.opened = true
    root.tab = tab || "tasks"
    root.pendingTab = ""
    root.screen = "list"
    root.filterText = ""
    root.selectedIndex = 0
    root.cursorActive = true
    root.selectCurrentOnRebuild = root.tab === "tasks"
    if (root.hasPendingError()) root.applyPendingError()
    else if (!root.holdCommandError) root.clearCommandError()
    root.disarmPointer()
    root.reloadAll()
    Qt.callLater(function() { keyCatcher.forceActiveFocus() })
  }

  function close() {
    root.opened = false
  }

  function dismiss() {
    root.opened = false
    if (root.shell && typeof root.shell.hide === "function")
      root.shell.hide((root.manifest && root.manifest.id) || "tsk.taskspace")
  }

  function toggle() {
    if (root.opened) root.dismiss()
    else root.open("{}")
  }

  function readStateRev() {
    try {
      return parseInt(String(stateRevFile.text() || "0").trim(), 10) || 0
    } catch (e) {
      return 0
    }
  }

  function beginSwitchFeedback(message, icon) {
    root.switchSerial++
    root.switchOsdMessage = String(message || "Switching…")
    root.switchOsdIcon = icon || "󱓝"
    root.switchPending = true
    root.switchOsdOpen = false
    root.switchStartRev = root.readStateRev()
    switchDelay.restart()
    switchTimeout.restart()
  }

  function closeSwitchFeedback(serial) {
    if (serial !== root.switchSerial) return
    switchDelay.stop()
    switchTimeout.stop()
    root.switchPending = false
    root.switchOsdOpen = false
  }

  function maybeFinishSwitchFeedback() {
    if (!root.switchPending && !root.switchOsdOpen) return
    // Archive restore commits state before Hyprland restore finishes; wait for
    // the command to exit instead of the first rev bump.
    if (root.switchFromAction) return
    if (root.readStateRev() <= root.switchStartRev) return
    root.closeSwitchFeedback(root.switchSerial)
  }

  function refresh() {
    root.reloadAll()
    return "ok"
  }

  function reloadAll() {
    root.reloadTasks()
    root.reloadRepos()
  }

  function reloadTasks() {
    if (!listProc.running) listProc.running = true
  }

  function reloadRepos() {
    if (!repoProc.running) repoProc.running = true
  }

  function applyList(text, exitCode) {
    if (Number(exitCode) !== 0) {
      root.listError = Model.commandErrorSummary(Model.commandOutput(text, listErr.text))
        || "tskd is not running"
      root.activeTasks = []
      root.archivedTasks = []
      root.rebuildDisplay()
      return
    }
    try {
      const parsed = Model.parseTaskList(text)
      root.activeTasks = parsed.active
      root.archivedTasks = parsed.archived
      root.listError = ""
    } catch (e) {
      root.listError = "could not read tasks"
      root.activeTasks = []
      root.archivedTasks = []
    }
    root.rebuildDisplay()
  }

  function applyRepos(text, exitCode) {
    if (Number(exitCode) !== 0) {
      root.repos = []
      root.repoError = Model.commandErrorSummary(Model.commandOutput(text, repoErr.text))
        || "could not read repos"
      if (root.tab === "repos") root.rebuildDisplay()
      return
    }
    try {
      root.repos = Model.parseRepos(text)
      root.repoError = ""
    } catch (e) {
      root.repos = []
      root.repoError = "could not read repos"
    }
    if (root.tab === "repos" || root.screen === "new") root.rebuildDisplay()
    if (root.screen === "new") root.ensureFormRepoVisible()
  }

  function sourceItems() {
    if (root.tab === "repos") {
      return (root.repos || []).map(function(repo) {
        return { id: repo.id, name: repo.name, path: repo.path, kind: "repo", status: "", repo_name: "", current: false }
      })
    }
    if (root.tab === "archived") {
      return (root.archivedTasks || []).map(function(item) {
        return {
          id: item.id,
          name: item.name,
          kind: "task",
          status: item.status || "archived",
          repo_name: item.repo_name || "",
          last_active_at: item.last_active_at || "",
          repo_path: item.repo_path || "",
          source_repo_path: item.source_repo_path || "",
          current: false
        }
      })
    }
    return root.activeTasks || []
  }

  function filteredItems() {
    const query = String(root.filterText || "").trim().toLowerCase()
    return Model.sortItems(root.sourceItems().filter(function(item) { return Model.matches(item, query) }))
  }

  function rebuildDisplay() {
    const items = root.filteredItems()
    displayModel.clear()
    for (let i = 0; i < items.length; i++) {
      const item = items[i]
      displayModel.append({
        taskId: String(item.id || ""),
        name: String(item.name || ""),
        kind: String(item.kind || "task"),
        status: String(item.status || ""),
        repo_name: String(item.repo_name || ""),
        current: item.current === true,
        path: String(item.path || ""),
        repo_path: String(item.repo_path || ""),
        source_repo_path: String(item.source_repo_path || ""),
        label: Model.rowLabel(item),
        icon: Model.rowIcon(item),
        detail: Model.rowDetail(item)
      })
    }
    if ((root.tab === "tasks" || root.tab === "repos") && !root.listError) {
      const action = root.tab === "repos"
        ? { kind: "new-repo", name: "New Repo" }
        : { kind: "new-task", name: "New Task" }
      displayModel.append({
        taskId: "",
        name: action.name,
        kind: action.kind,
        status: "",
        repo_name: "",
        current: false,
        path: "",
        repo_path: "",
        source_repo_path: "",
        label: Model.rowLabel(action),
        icon: Model.rowIcon(action),
        detail: Model.rowDetail(action)
      })
    }
    if (root.selectCurrentOnRebuild && root.tab === "tasks") {
      root.selectCurrentOnRebuild = false
      root.selectedIndex = root.indexOfCurrent()
    } else if (displayModel.count === 0) {
      root.selectedIndex = 0
    } else if (root.selectedIndex >= displayModel.count) {
      root.selectedIndex = displayModel.count - 1
    } else if (root.selectedIndex < 0) {
      root.selectedIndex = 0
    }
    root.cursorActive = displayModel.count > 0
    Qt.callLater(function() {
      if (displayModel.count > 0 && resultList.visible)
        resultList.positionViewAtIndex(root.selectedIndex, ListView.Contain)
    })
  }

  function indexOfCurrent() {
    for (let i = 0; i < displayModel.count; i++) {
      if (displayModel.get(i).current === true) return i
    }
    return 0
  }

  function selectedRow() {
    if (root.selectedIndex < 0 || root.selectedIndex >= displayModel.count) return null
    return displayModel.get(root.selectedIndex)
  }

  function cycleTab(delta) {
    const tabs = ["tasks", "archived", "repos"]
    const index = Math.max(0, tabs.indexOf(root.tab))
    root.tab = tabs[(index + delta + tabs.length) % tabs.length]
    root.filterText = ""
    root.selectedIndex = 0
    root.selectCurrentOnRebuild = root.tab === "tasks"
    root.rebuildDisplay()
  }

  function showList() {
    root.screen = "list"
    root.clearCommandError()
    root.rebuildDisplay()
    Qt.callLater(function() { keyCatcher.forceActiveFocus() })
  }

  function formRepoIndexForId(repoId) {
    const id = String(repoId || "")
    if (!id) return -1
    const items = root.formRepoChoices
    for (let i = 0; i < items.length; i++) {
      if (items[i].kind === "repo" && String(items[i].id || "") === id) return i
    }
    return -1
  }

  function beginNewTask(repoId) {
    let repoIndex = 0
    if (repoId) {
      repoIndex = root.formRepoIndexForId(repoId)
      if (repoIndex < 0) {
        root.showCommandError("Repo not found", "Repo “" + repoId + "” is not registered")
        return
      }
    }
    root.screen = "new"
    root.formName = ""
    root.formFocus = "repo"
    root.formRepoIndex = repoIndex
    root.formWorktree = true
    root.formContainer = false
    root.clearCommandError()
    root.reloadRepos()
    root.ensureFormRepoVisible()
  }

  function beginCreate() {
    if (root.tab === "repos") {
      root.pickRepoDirectory()
      return
    }
    root.beginNewTask()
  }

  function beginRename() {
    const row = root.selectedRow()
    if (!row || row.kind === "default" || row.kind === "repo" || row.kind === "new-task" || row.kind === "new-repo") return
    root.screen = "rename"
    root.renameName = row.label
    root.clearCommandError()
  }

  function beginSplit() {
    const row = root.selectedRow()
    if (!row || row.kind !== "task" || row.status === "archived") {
      root.showCommandError("Cannot split", "Select an active linked task to split from.")
      return
    }
    const repoPath = Model.splitRepoPath(row)
    if (!Model.canSplit(row) || !repoPath) {
      root.showCommandError(
        "Cannot split",
        "Scratch tasks have no linked repo. Split only works from a git/jj task checkout."
      )
      return
    }
    root.screen = "split"
    root.splitSourceId = String(row.taskId || "")
    root.splitRepoPath = repoPath
    root.splitSourceLabel = String(row.label || row.taskId || "")
    root.formName = ""
    root.formFocus = "name"
    root.formWriteHandoff = false
    root.formChatOnly = false
    root.formHandoffGoal = ""
    root.formHandoffSuccess = ""
    root.clearCommandError()
  }

  function requestArchive() {
    const row = root.selectedRow()
    if (!row || row.kind !== "task" || row.status === "archived") return
    root.openConfirm("archive", row.taskId, row.label, "Archive “" + row.label + "”?")
  }

  function requestRestore() {
    const row = root.selectedRow()
    if (!row || row.status !== "archived") return
    root.openConfirm("restore", row.taskId, row.label, "Restore “" + row.label + "”?")
  }

  function requestDelete() {
    const row = root.selectedRow()
    if (!row || row.kind === "default" || row.kind === "new-task" || row.kind === "new-repo") return
    if (row.kind === "repo") {
      root.openConfirm("remove-repo", row.taskId, row.label, "Unregister “" + row.label + "”? The checkout stays on disk.")
      return
    }
    root.openConfirm("delete", row.taskId, row.label, "Delete “" + row.label + "”? This cannot be undone.")
  }

  function clearCommandError() {
    root.holdCommandError = false
    root.formError = ""
    root.errorTitle = ""
    root.errorDetail = ""
    errorDialog.opened = false
  }

  function hasPendingError() {
    return root.pendingError.length > 0 || root.pendingErrorDetail.length > 0
  }

  function showCommandError(title, detail, summary) {
    const text = String(detail || "").trim()
    const resolved = String(summary || "").trim()
      || Model.commandErrorSummary(text)
      || String(title || "Command failed")
    root.holdCommandError = true
    root.errorTitle = String(title || "Command failed")
    root.errorDetail = text || resolved
    root.formError = resolved
    errorDialog.opened = true
    Qt.callLater(function() {
      errorDialog.opened = true
      keyCatcher.forceActiveFocus()
    })
  }

  function queuePendingError(title, fallback, detail) {
    const text = String(detail || "").trim()
    root.pendingErrorTitle = String(title || "")
    root.pendingError = Model.commandErrorSummary(text) || String(fallback || title || "Command failed")
    root.pendingErrorDetail = text || root.pendingError
  }

  function applyPendingError() {
    const title = root.pendingErrorTitle
    const summary = root.pendingError
    const detail = root.pendingErrorDetail
    root.pendingErrorTitle = ""
    root.pendingError = ""
    root.pendingErrorDetail = ""
    if (!summary && !detail) return
    root.showCommandError(title || summary, detail || summary)
  }

  function actionFailureText() {
    return Model.commandOutput(actionProc.outText, actionProc.errText)
  }

  function openConfirm(action, id, label, message) {
    root.confirmAction = action
    root.confirmId = id
    root.confirmLabel = label
    confirmDialog.message = message
    confirmDialog.confirmText = action === "delete" || action === "remove-repo" ? "Delete" : "Confirm"
    confirmDialog.selectedIndex = 1
    confirmDialog.opened = true
  }

  function runTsk(args, kind) {
    if (actionProc.running) {
      root.showCommandError("Command already running", "Wait for the current command to finish.")
      return false
    }
    root.actionKind = kind || "command"
    if (root.actionKind !== "update-stale") {
      root.lastActionArgs = args.slice ? args.slice(0) : args
      root.lastActionKind = root.actionKind
      root.staleRetryUsed = false
    }
    actionProc.outText = ""
    actionProc.errText = ""
    actionProc.command = [root.tskCmd].concat(args)
    actionProc.running = true
    return true
  }

  function offerStaleRecovery(kind, detail) {
    if (root.staleRetryUsed) return false
    if (!Model.isJjStaleError(detail)) return false
    let taskId = ""
    let path = ""
    const args = root.lastActionArgs || []
    for (let i = 0; i < args.length; i++) {
      if (args[i] === "--repo-path" && i + 1 < args.length) path = String(args[i + 1] || "")
      if (args[i] === "--task" && i + 1 < args.length) taskId = String(args[i + 1] || "")
    }
    if (!taskId && (kind === "restore" || kind === "switch" || kind === "archive" || kind === "delete" || kind === "rename")) {
      if (args.length >= 3) taskId = String(args[2] || "")
    }
    if (!path && root.splitRepoPath) path = root.splitRepoPath
    if (!taskId && !path) {
      const row = root.selectedRow()
      if (row && row.taskId) taskId = String(row.taskId || "")
      if (row) path = Model.splitRepoPath(row) || String(row.repo_path || "")
    }
    if (!taskId && !path) return false
    root.pendingStaleTaskId = taskId
    root.pendingStalePath = path
    root.openConfirm(
      "update-stale",
      taskId || path,
      taskId || path,
      "Jj working copy is stale. Run update-stale and retry?"
    )
    return true
  }

  function beginActionSwitch(message, icon) {
    root.switchFromAction = true
    root.beginSwitchFeedback(message, icon)
    root.dismiss()
  }

  function activateIndex(index) {
    if (index < 0 || index >= displayModel.count) return
    if (actionProc.running) {
      root.showCommandError("Command already running", "Wait for the current command to finish.")
      return
    }
    const row = displayModel.get(index)
    if (!row) return
    if (root.tab === "archived") {
      root.openConfirm("restore", row.taskId, row.label, "Restore “" + row.label + "”?")
      return
    }
    if (row.kind === "new-task" || row.kind === "new-repo") {
      root.beginCreate()
      return
    }
    if (row.kind === "repo") {
      const repoId = String(row.taskId || "")
      if (!repoId) {
        root.showCommandError("Repo not found", "Selected repo has no id")
        return
      }
      root.beginNewTask(repoId)
      return
    }
    if (root.tab === "repos") return
    if (row.kind === "default") {
      root.beginActionSwitch("Switching to default…", "󰣇")
      root.runTsk(["taskspace", "default"], "default")
      return
    }
    root.beginActionSwitch("Switching to " + row.label + "…", "󱓝")
    root.runTsk(["task", "switch", row.taskId], "switch")
  }

  function submitNew() {
    const name = String(root.formName || "").trim()
    if (!name) {
      root.formError = "Name is required"
      root.errorTitle = ""
      root.errorDetail = ""
      errorDialog.opened = false
      root.formFocus = "name"
      return
    }
    const args = ["task", "new", name]
    const repo = root.formRepo
    if (!repo || repo.kind === "scratch") args.push("--scratch")
    else {
      args.push("--repo-path", repo.path)
      if (!root.formWorktree) args.push("--no-worktree")
    }
    if (root.formContainer) {
      if (createProc.running) {
        root.showCommandError("Command already running", "Wait for the current command to finish.")
        return
      }
      args.push("--container")
      root.screen = "progress"
      root.progressLog = "Creating “" + name + "”…\n"
      root.progressTaskId = ""
      root.progressDone = false
      root.progressFailed = false
      createProc.command = [root.tskCmd].concat(args)
      createProc.running = true
      return
    }
    root.runTsk(args, "create")
  }

  function submitSplit() {
    const name = String(root.formName || "").trim()
    if (!name) {
      root.formError = "Name is required"
      root.errorTitle = ""
      root.errorDetail = ""
      errorDialog.opened = false
      root.formFocus = "name"
      return
    }
    if (!root.splitSourceId || !root.splitRepoPath) {
      root.showCommandError("Cannot split", "Missing source task or repo path.")
      return
    }
    if (root.formWriteHandoff) {
      const goal = String(root.formHandoffGoal || "").trim()
      const success = String(root.formHandoffSuccess || "").trim()
      if (!goal) {
        root.formError = "Goal is required when writing a HANDOFF"
        root.formFocus = "goal"
        return
      }
      if (!success) {
        root.formError = "Success criteria are required when writing a HANDOFF"
        root.formFocus = "success"
        return
      }
    }
    const args = [
      "task", "fork", name,
      "--repo-path", root.splitRepoPath
    ]
    if (root.formChatOnly) {
      args.push("--no-worktree")
    } else {
      args.push("--from-workspace", root.splitSourceId)
    }
    if (root.formWriteHandoff) {
      args.push("--goal", String(root.formHandoffGoal || "").trim())
      args.push("--success", String(root.formHandoffSuccess || "").trim())
    }
    root.runTsk(args, "split")
  }

  function submitRename() {
    const row = root.selectedRow()
    const name = String(root.renameName || "").trim()
    if (!row || !name) {
      root.formError = "Name is required"
      root.errorTitle = ""
      root.errorDetail = ""
      errorDialog.opened = false
      return
    }
    root.runTsk(["task", "rename", row.taskId, name], "rename")
    root.showList()
  }

  function pickRepoDirectory() {
    if (folderPickProc.running) return
    root.pendingTab = "repos"
    root.pendingError = ""
    root.pendingErrorTitle = ""
    root.pendingErrorDetail = ""
    folderPickProc.outText = ""
    folderPickProc.errText = ""
    root.dismiss()
    folderPickProc.running = true
  }

  function reopenOverlay() {
    const id = (root.manifest && root.manifest.id) || "tsk.taskspace"
    if (root.shell && typeof root.shell.summon === "function")
      root.shell.summon(id, "{}")
    else
      root.open("{}")
  }

  function confirmPending() {
    if (actionProc.running) {
      confirmDialog.opened = false
      root.showCommandError("Command already running", "Wait for the current command to finish.")
      return
    }
    const action = root.confirmAction
    const id = root.confirmId
    confirmDialog.opened = false
    if (action === "update-stale") {
      const args = ["checkout", "update-stale"]
      if (root.pendingStaleTaskId)
        args.push("--task", root.pendingStaleTaskId)
      else if (root.pendingStalePath)
        args.push(root.pendingStalePath)
      else {
        root.showCommandError("Cannot update stale", "No checkout path or task id available.")
        return
      }
      root.runTsk(args, "update-stale")
      return
    }
    if (action === "archive") root.runTsk(["task", "archive", id], "archive")
    else if (action === "restore") {
      root.beginActionSwitch("Restoring " + root.confirmLabel + "…", "󱓝")
      root.runTsk(["task", "restore", id], "restore")
    }
    else if (action === "delete") root.runTsk(["task", "delete", id], "delete")
    else if (action === "remove-repo") root.runTsk(["repo", "remove", id], "remove-repo")
  }

  function cycleFormFocus(delta) {
    let fields
    if (root.screen === "split") {
      fields = ["name", "chatonly", "handoff"]
      if (root.formWriteHandoff) fields = fields.concat(["goal", "success"])
    } else {
      fields = ["repo", "name"]
      if (root.formRepo && root.formRepo.kind === "repo") fields.push("worktree")
      fields.push("container")
    }
    const index = Math.max(0, fields.indexOf(root.formFocus))
    root.formFocus = fields[(index + delta + fields.length) % fields.length]
    if (root.formFocus === "repo") root.ensureFormRepoVisible()
  }

  function ensureFormRepoVisible() {
    if (!formRepoList.visible) return
    Qt.callLater(function() {
      formRepoList.positionViewAtIndex(root.formRepoIndex, ListView.Contain)
    })
  }

  function appendFilter(target, event) {
    if (Util.editsFilter(event, target)) return Util.editedFilter(event, target)
    if (event.text && event.text.length === 1 && event.text.charCodeAt(0) >= 32 && event.text.charCodeAt(0) !== 127)
      return target + event.text
    return null
  }

  function handleSplitKey(event) {
    if (event.key === Qt.Key_Escape) { root.showList(); return true }
    if (event.key === Qt.Key_Tab) { root.cycleFormFocus(event.modifiers & Qt.ShiftModifier ? -1 : 1); return true }
    if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { root.submitSplit(); return true }
    if (root.formFocus === "handoff" && event.key === Qt.Key_Space) {
      root.formWriteHandoff = !root.formWriteHandoff
      if (!root.formWriteHandoff && (root.formFocus === "goal" || root.formFocus === "success"))
        root.formFocus = "handoff"
      return true
    }
    if (root.formFocus === "chatonly" && event.key === Qt.Key_Space) {
      root.formChatOnly = !root.formChatOnly
      return true
    }
    if (root.formFocus === "name") {
      const next = root.appendFilter(root.formName, event)
      if (next !== null) { root.formName = next; root.clearCommandError(); return true }
    }
    if (root.formFocus === "goal") {
      const next = root.appendFilter(root.formHandoffGoal, event)
      if (next !== null) { root.formHandoffGoal = next; root.clearCommandError(); return true }
    }
    if (root.formFocus === "success") {
      const next = root.appendFilter(root.formHandoffSuccess, event)
      if (next !== null) { root.formHandoffSuccess = next; root.clearCommandError(); return true }
    }
    return false
  }

  function select(delta) {
    if (displayModel.count === 0) return
    if (!root.cursorActive) {
      root.cursorActive = true
      root.selectedIndex = delta < 0 ? displayModel.count - 1 : 0
    } else {
      root.selectedIndex = (root.selectedIndex + delta + displayModel.count) % displayModel.count
    }
    resultList.positionViewAtIndex(root.selectedIndex, ListView.Contain)
  }

  function selectAbsolute(index) {
    if (displayModel.count === 0) return
    root.cursorActive = true
    root.selectedIndex = Math.max(0, Math.min(index, displayModel.count - 1))
    resultList.positionViewAtIndex(root.selectedIndex, ListView.Contain)
  }

  function setFilter(nextFilter) {
    root.filterText = nextFilter
    root.selectedIndex = 0
    root.cursorActive = true
    root.disarmPointer()
    root.rebuildDisplay()
  }

  function disarmPointer() {
    pointerGate.reset()
  }

  function selectFromPointer(index, item, mouse) {
    if (!pointerGate.moved(item, mouse)) return
    root.cursorActive = true
    root.selectedIndex = index
  }

  function handleListKey(event) {
    if (event.key === Qt.Key_Escape) {
      if (root.filterText) root.setFilter("")
      else root.dismiss()
      return true
    }
    if (event.key === Qt.Key_Tab) {
      root.cycleTab(event.modifiers & Qt.ShiftModifier ? -1 : 1)
      return true
    }
    if (event.key === Qt.Key_Left) {
      root.cycleTab(-1)
      return true
    }
    if (event.key === Qt.Key_Right) {
      root.cycleTab(1)
      return true
    }
    if (event.modifiers & Qt.AltModifier) {
      if (event.key === Qt.Key_N) { root.beginCreate(); return true }
      if (event.key === Qt.Key_S) { root.beginSplit(); return true }
      if (event.key === Qt.Key_E) { root.beginRename(); return true }
      if (event.key === Qt.Key_R) { root.requestRestore(); return true }
      if (event.key === Qt.Key_D && (event.modifiers & Qt.ShiftModifier)) { root.requestDelete(); return true }
      if (event.key === Qt.Key_D) {
        if (root.tab === "repos") root.requestDelete()
        else root.requestArchive()
        return true
      }
      return false
    }
    if (event.key === Qt.Key_Up) { root.select(-1); return true }
    if (event.key === Qt.Key_Down) { root.select(1); return true }
    if (event.key === Qt.Key_PageUp) { root.select(-6); return true }
    if (event.key === Qt.Key_PageDown) { root.select(6); return true }
    if (event.key === Qt.Key_Home) { root.selectAbsolute(0); return true }
    if (event.key === Qt.Key_End) { root.selectAbsolute(displayModel.count - 1); return true }
    if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
      if (root.cursorActive) root.activateIndex(root.selectedIndex)
      else if (displayModel.count > 0) root.cursorActive = true
      return true
    }
    if (Util.editsFilter(event, root.filterText)) {
      root.setFilter(Util.editedFilter(event, root.filterText))
      return true
    }
    if (event.text && event.text.length === 1 && event.text.charCodeAt(0) >= 32 && event.text.charCodeAt(0) !== 127) {
      root.setFilter(root.filterText + event.text)
      return true
    }
    return false
  }

  function handleNewKey(event) {
    if (event.key === Qt.Key_Escape) { root.showList(); return true }
    if (event.key === Qt.Key_Tab) { root.cycleFormFocus(event.modifiers & Qt.ShiftModifier ? -1 : 1); return true }
    if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { root.submitNew(); return true }
    if (root.formFocus === "repo" && (event.key === Qt.Key_Up || event.key === Qt.Key_Down)) {
      const count = root.formRepoChoices.length
      if (count === 0) return true
      root.formRepoIndex = (root.formRepoIndex + (event.key === Qt.Key_Up ? -1 : 1) + count) % count
      root.ensureFormRepoVisible()
      return true
    }
    if ((root.formFocus === "worktree" || root.formFocus === "container") && event.key === Qt.Key_Space) {
      if (root.formFocus === "worktree") root.formWorktree = !root.formWorktree
      else root.formContainer = !root.formContainer
      return true
    }
    if (root.formFocus === "name") {
      const next = root.appendFilter(root.formName, event)
      if (next !== null) { root.formName = next; root.clearCommandError(); return true }
    }
    return false
  }

  function handleRenameKey(event) {
    if (event.key === Qt.Key_Escape) { root.showList(); return true }
    if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { root.submitRename(); return true }
    const next = root.appendFilter(root.renameName, event)
    if (next !== null) { root.renameName = next; root.clearCommandError(); return true }
    return false
  }

  function handleProgressKey(event) {
    if (!root.progressDone) return true
    if (event.key === Qt.Key_Escape || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
      if (root.progressFailed) {
        root.screen = "list"
        root.rebuildDisplay()
        Qt.callLater(function() { keyCatcher.forceActiveFocus() })
      } else {
        root.dismiss()
      }
      return true
    }
    return true
  }

  ListModel { id: displayModel }

  PointerMoveGate {
    id: pointerGate
    referenceItem: card
  }

  Process {
    id: listProc
    command: [root.tskCmd, "task", "list", "--json", "--archived"]
    stdout: StdioCollector {
      id: listOut
      waitForEnd: true
    }
    stderr: StdioCollector {
      id: listErr
      waitForEnd: true
    }
    onExited: function(exitCode) { root.applyList(listOut.text, exitCode) }
  }

  Process {
    id: repoProc
    command: [root.tskCmd, "repo", "list"]
    stdout: StdioCollector {
      id: repoOut
      waitForEnd: true
    }
    stderr: StdioCollector {
      id: repoErr
      waitForEnd: true
    }
    onExited: function(exitCode) { root.applyRepos(repoOut.text, exitCode) }
  }

  Process {
    id: actionProc
    property string outText: ""
    property string errText: ""
    stdout: SplitParser {
      onRead: function(line) { actionProc.outText += line + "\n" }
    }
    stderr: SplitParser {
      onRead: function(line) { actionProc.errText += line + "\n" }
    }
    onExited: function(exitCode) {
      const detail = root.actionFailureText()
      const kind = root.actionKind
      const failed = Number(exitCode) !== 0
      root.actionKind = ""
      if (kind === "update-stale") {
        if (failed) {
          root.showCommandError("Could not update stale workspace", detail)
          return
        }
        root.staleRetryUsed = true
        const retryArgs = root.lastActionArgs
        const retryKind = root.lastActionKind
        if (retryArgs && retryArgs.length && retryKind && retryKind !== "update-stale")
          root.runTsk(retryArgs, retryKind)
        else
          root.clearCommandError()
        return
      }
      if (failed && root.offerStaleRecovery(kind, detail))
        return
      if (kind === "create" || kind === "split") {
        if (failed) {
          root.screen = kind === "split" ? "split" : "new"
          root.showCommandError(Model.commandFailureTitle(kind), detail)
        } else {
          root.clearCommandError()
          root.dismiss()
        }
        return
      }
      if (kind === "add-repo") {
        if (failed)
          root.queuePendingError(
            Model.commandFailureTitle(kind),
            "Could not register that folder — pick a git or jj checkout",
            detail
          )
        else
          root.clearCommandError()
        root.reopenOverlay()
        return
      }
      if (Model.isSwitchAction(kind) || root.switchFromAction) {
        root.switchFromAction = false
        if (failed) {
          root.closeSwitchFeedback(root.switchSerial)
          if (kind === "restore") root.pendingTab = "archived"
          root.queuePendingError(Model.commandFailureTitle(kind), Model.commandFailureTitle(kind), detail)
          root.reopenOverlay()
          return
        }
        root.clearCommandError()
        root.closeSwitchFeedback(root.switchSerial)
        return
      }
      if (failed) {
        root.showCommandError(Model.commandFailureTitle(kind), detail)
        return
      }
      root.clearCommandError()
      root.reloadAll()
    }
  }

  Process {
    id: folderPickProc
    property string outText: ""
    property string errText: ""
    command: [
      (root.omarchyPath || "/usr/share/omarchy") + "/bin/omarchy-file-select",
      "--directory",
      "--title",
      "Register repo"
    ]
    stdout: SplitParser {
      onRead: function(line) { folderPickProc.outText += line + "\n" }
    }
    stderr: SplitParser {
      onRead: function(line) { folderPickProc.errText += line + "\n" }
    }
    onExited: function(exitCode) {
      const path = String(folderPickProc.outText || "").trim().split("\n")[0]
      const detail = Model.commandOutput("", folderPickProc.errText)
      folderPickProc.outText = ""
      folderPickProc.errText = ""
      if (Number(exitCode) !== 0 || !path) {
        if (detail)
          root.queuePendingError("Could not pick a folder", "Could not pick a folder", detail)
        root.reopenOverlay()
        return
      }
      root.runTsk(["repo", "add", path], "add-repo")
    }
  }

  Process {
    id: createProc
    stdout: SplitParser {
      onRead: function(line) {
        root.progressLog += line + "\n"
        if (!root.progressTaskId) root.progressTaskId = Model.createdTaskId(root.progressLog)
      }
    }
    stderr: SplitParser {
      onRead: function(line) {
        root.progressLog += line + "\n"
      }
    }
    onExited: function(exitCode) {
      root.progressDone = true
      root.progressFailed = Number(exitCode) !== 0
      if (root.progressFailed) {
        root.progressLog += "\nFailed.\n"
        root.showCommandError("Could not create that task", root.progressLog, "Container setup failed")
      } else {
        root.progressLog += "\nDone. Press Enter to close.\n"
      }
    }
  }

  FileView {
    id: stateRevFile
    path: (Quickshell.env("XDG_RUNTIME_DIR") || "/run/user/0") + "/tsk/state.rev"
    watchChanges: true
    printErrors: false
    onFileChanged: reload()
    onLoaded: {
      root.maybeFinishSwitchFeedback()
      if (root.opened && root.screen === "list") root.reloadAll()
    }
  }

  // Same idea as omarchy's delayed "Launching X…" OSD: stay quiet on a fast
  // switch, then show a status card if restore is still running.
  Timer {
    id: switchDelay
    interval: 400
    onTriggered: {
      if (!root.switchPending) return
      if (!root.switchFromAction && root.readStateRev() > root.switchStartRev) {
        root.closeSwitchFeedback(root.switchSerial)
        return
      }
      root.switchOsdOpen = true
    }
  }

  Timer {
    id: switchTimeout
    interval: 15000
    onTriggered: root.closeSwitchFeedback(root.switchSerial)
  }

  PanelWindow {
    id: panel
    visible: root.opened
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"
    WlrLayershell.namespace: "tsk-taskspace"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    exclusionMode: ExclusionMode.Ignore

    Rectangle {
      anchors.fill: parent
      color: root.scrim
    }

    MouseArea {
      anchors.fill: parent
      onClicked: {
        if (errorDialog.opened || confirmDialog.opened) return
        root.dismiss()
      }
    }

    BorderSurface {
      id: card
      width: root.cardWidth
      height: root.cardHeight
      radius: root.cornerRadius
      anchors.centerIn: parent
      color: root.background
      borderSpec: root.borderSpec
      padding: root.contentMargin

      MouseArea { anchors.fill: parent; onClicked: {} }

      Item {
        id: keyCatcher
        anchors.fill: parent
        z: (confirmDialog.opened || errorDialog.opened) ? 20 : 0
        focus: true

        Keys.priority: Keys.BeforeItem
        Keys.onPressed: function(event) {
          if (errorDialog.opened) {
            if (errorDialog.handleKey(event)) event.accepted = true
            return
          }
          if (confirmDialog.opened) {
            if (confirmDialog.handleKey(event)) event.accepted = true
            return
          }
          let handled = false
          if (root.screen === "list") handled = root.handleListKey(event)
          else if (root.screen === "new") handled = root.handleNewKey(event)
          else if (root.screen === "split") handled = root.handleSplitKey(event)
          else if (root.screen === "rename") handled = root.handleRenameKey(event)
          else if (root.screen === "progress") handled = root.handleProgressKey(event)
          if (handled) event.accepted = true
        }

        ConfirmDialog {
          id: confirmDialog
          anchors.fill: parent
          opened: false
          z: 10
          background: root.background
          foreground: root.foreground
          scrim: root.scrim
          selectedBackground: root.selectedBackground
          selectedText: root.selectedText
          fontFamily: root.fontFamily
          cornerRadius: root.cornerRadius
          onCanceled: confirmDialog.opened = false
          onConfirmed: root.confirmPending()
        }

        Item {
          id: errorDialog
          anchors.fill: parent
          visible: opened
          z: 11
          property bool opened: false

          function handleKey(event) {
            if (!errorDialog.opened) return false
            if (event.key === Qt.Key_Escape || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
              errorDialog.opened = false
              return true
            }
            return true
          }

          Rectangle {
            anchors.fill: parent
            color: root.scrim
            MouseArea {
              anchors.fill: parent
              onClicked: errorDialog.opened = false
            }

            BorderSurface {
              id: errorCard
              width: Math.min(parent.width - Style.space(32), parent.width * 0.92)
              height: errorCard.contentTopInset + errorCard.contentBottomInset
                + errorTitleText.implicitHeight + Style.space(10)
                + errorBodyFlick.height + Style.space(12) + Style.space(34)
              anchors.centerIn: parent
              color: root.background
              borderSpec: Border.flat(Color.urgent, Style.normalBorderWidth)
              padding: Style.space(18)
              radius: root.cornerRadius

              MouseArea { anchors.fill: parent; onClicked: {} }

              Item {
                anchors.fill: parent
                anchors.topMargin: errorCard.contentTopInset
                anchors.rightMargin: errorCard.contentRightInset
                anchors.bottomMargin: errorCard.contentBottomInset
                anchors.leftMargin: errorCard.contentLeftInset

                Text {
                  id: errorTitleText
                  anchors.left: parent.left
                  anchors.right: parent.right
                  anchors.top: parent.top
                  text: root.errorTitle || "Command failed"
                  color: Color.urgent
                  font.family: root.fontFamily
                  font.pixelSize: Style.font.title
                  wrapMode: Text.WordWrap
                }

                Flickable {
                  id: errorBodyFlick
                  anchors.left: parent.left
                  anchors.right: parent.right
                  anchors.top: errorTitleText.bottom
                  anchors.topMargin: Style.space(10)
                  height: Math.min(errorBodyText.implicitHeight, Math.min(Style.space(260), Math.round(errorDialog.height * 0.5)))
                  clip: true
                  contentWidth: width
                  contentHeight: errorBodyText.implicitHeight
                  boundsBehavior: Flickable.StopAtBounds
                  interactive: contentHeight > height
                  flickableDirection: Flickable.VerticalFlick

                  Text {
                    id: errorBodyText
                    width: errorBodyFlick.width
                    text: root.errorDetail || root.formError
                    color: root.foreground
                    font.family: root.fontFamily
                    font.pixelSize: Style.font.caption
                    wrapMode: Text.Wrap
                  }
                }

                BorderSurface {
                  id: errorOk
                  width: Style.space(88)
                  height: Style.space(34)
                  anchors.right: parent.right
                  anchors.bottom: parent.bottom
                  color: root.selectedBackground
                  borderSpec: Border.flat(root.selectedText, Style.normalBorderWidth)
                  radius: 0

                  Text {
                    anchors.centerIn: parent
                    text: "OK"
                    color: root.selectedText
                    font.family: root.fontFamily
                    font.pixelSize: Style.font.caption
                  }

                  MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: errorDialog.opened = false
                  }
                }
              }
            }
          }
        }
      }

      Column {
        anchors.fill: parent
        anchors.topMargin: card.contentTopInset
        anchors.rightMargin: card.contentRightInset
        anchors.bottomMargin: card.contentBottomInset
        anchors.leftMargin: card.contentLeftInset
        spacing: root.contentSpacing

        Row {
          width: parent.width
          height: root.tabHeight
          spacing: Style.space(8)
          visible: root.screen === "list"

          Repeater {
            model: [
              { id: "tasks", label: "Tasks" },
              { id: "archived", label: "Archived" },
              { id: "repos", label: "Repos" }
            ]

            Rectangle {
              required property var modelData
              width: tabLabel.implicitWidth + Style.space(16)
              height: parent.height
              radius: root.cornerRadius
              color: root.tab === modelData.id ? root.selectedBackground : "transparent"

              Text {
                id: tabLabel
                anchors.centerIn: parent
                text: parent.modelData.label
                color: root.tab === parent.modelData.id ? root.selectedText : root.foreground
                font.family: root.fontFamily
                font.pixelSize: Style.font.body
              }

              MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                  root.tab = parent.modelData.id
                  root.filterText = ""
                  root.selectedIndex = 0
                  root.selectCurrentOnRebuild = root.tab === "tasks"
                  root.rebuildDisplay()
                }
              }
            }
          }
        }

        Rectangle {
          id: headerField
          width: parent.width
          height: root.headerHeight
          visible: root.screen !== "new"
          radius: root.cornerRadius
          readonly property bool focused: (root.screen === "split" && root.formFocus === "name")
            || root.screen === "rename"
          color: headerField.focused ? root.selectedBackground : "transparent"

          Text {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.leftMargin: headerField.focused ? Style.space(12) : 0
            anchors.rightMargin: headerField.focused ? Style.space(12) : 0
            text: {
              const caret = headerField.focused && headerCaret.lit ? "▌" : ""
              if (root.screen === "split") return (root.formName || "Split task name…") + caret
              if (root.screen === "rename") return (root.renameName || "Rename…") + caret
              if (root.screen === "progress") return root.progressFailed ? "Container setup failed" : "Creating container…"
              return root.filterText || (root.tab === "repos" ? "Filter repos…" : "Switch task…")
            }
            color: headerField.focused ? root.selectedText : root.foreground
            opacity: {
              if (headerField.focused) return 1
              if (root.screen === "split") return root.formName ? 1 : 0.58
              if (root.screen === "rename") return root.renameName ? 1 : 0.58
              if (root.screen === "progress") return 1
              return root.filterText ? 1 : 0.58
            }
            font.family: root.fontFamily
            font.pixelSize: Style.font.heading
            elide: Text.ElideRight
          }

          Timer {
            id: headerCaret
            interval: 530
            running: headerField.focused
            repeat: true
            property bool lit: true
            onTriggered: lit = !lit
            onRunningChanged: if (running) lit = true
          }

          MouseArea {
            anchors.fill: parent
            enabled: root.screen === "split" || root.screen === "rename"
            cursorShape: Qt.IBeamCursor
            onClicked: {
              if (root.screen === "split") root.formFocus = "name"
            }
          }
        }

        Item {
          id: errorBanner
          width: parent.width
          visible: root.formError.length > 0
          height: errorBannerColumn.implicitHeight
          implicitHeight: errorBannerColumn.implicitHeight

          Column {
            id: errorBannerColumn
            width: parent.width
            spacing: Style.space(2)

            Text {
              width: parent.width
              text: root.formError
              color: Color.urgent
              font.family: root.fontFamily
              font.pixelSize: Style.font.caption
              elide: Text.ElideRight
              wrapMode: Text.NoWrap
            }

            Text {
              width: parent.width
              visible: root.errorDetail.length > 0
              text: "Show details"
              color: root.selectedText
              font.family: root.fontFamily
              font.pixelSize: Style.font.caption
            }
          }

          MouseArea {
            anchors.fill: parent
            enabled: root.errorDetail.length > 0
            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: {
              if (root.errorDetail.length > 0) errorDialog.opened = true
            }
          }
        }

        Item {
          width: parent.width
          height: parent.height - root.footerHeight - root.contentSpacing
            - (headerField.visible ? root.headerHeight + root.contentSpacing : 0)
            - (root.screen === "list" ? root.tabHeight + root.contentSpacing : 0)
            - (errorBanner.visible ? errorBanner.implicitHeight + root.contentSpacing : 0)

          ListView {
            id: resultList
            anchors.fill: parent
            model: displayModel
            clip: true
            spacing: Style.space(4)
            boundsBehavior: Flickable.StopAtBounds
            visible: root.screen === "list" && displayModel.count > 0

            delegate: Rectangle {
              id: row
              required property int index
              required property string taskId
              required property string kind
              required property string status
              required property bool current
              required property string label
              required property string icon
              required property string detail

              readonly property bool hasCursor: root.cursorActive && index === root.selectedIndex

              width: ListView.view.width
              height: root.rowHeight
              radius: root.cornerRadius
              color: hasCursor ? root.selectedBackground : "transparent"

              Row {
                anchors.fill: parent
                anchors.leftMargin: Style.space(12)
                anchors.rightMargin: Style.space(12)
                spacing: Style.space(10)

                Text {
                  width: Style.space(22)
                  height: parent.height
                  text: row.current ? "●" : ""
                  color: row.hasCursor ? root.selectedText : root.foreground
                  font.family: root.fontFamily
                  font.pixelSize: Style.font.title
                  verticalAlignment: Text.AlignVCenter
                  horizontalAlignment: Text.AlignHCenter
                }

                Text {
                  width: Style.space(28)
                  height: parent.height
                  text: row.icon
                  color: row.hasCursor ? root.selectedText : root.foreground
                  font.family: root.fontFamily
                  font.pixelSize: Style.font.title
                  verticalAlignment: Text.AlignVCenter
                }

                Column {
                  width: parent.width - Style.space(22) - Style.space(28) - parent.spacing * 2
                  anchors.verticalCenter: parent.verticalCenter
                  spacing: 0

                  Text {
                    width: parent.width
                    text: row.label
                    color: row.hasCursor ? root.selectedText : root.foreground
                    font.family: root.fontFamily
                    font.pixelSize: Style.font.title
                    elide: Text.ElideRight
                  }

                  Text {
                    width: parent.width
                    visible: row.detail.length > 0
                    text: row.detail
                    color: row.hasCursor ? root.selectedText : root.foreground
                    opacity: 0.62
                    font.family: root.fontFamily
                    font.pixelSize: Style.font.caption
                    elide: Text.ElideRight
                  }
                }
              }

              MouseArea {
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onPositionChanged: function(mouse) { root.selectFromPointer(row.index, row, mouse) }
                onClicked: {
                  root.cursorActive = true
                  root.selectedIndex = row.index
                  root.activateIndex(row.index)
                }
              }
            }
          }

          Column {
            anchors.centerIn: parent
            spacing: Style.space(8)
            visible: root.screen === "list" && displayModel.count === 0

            Text {
              text: "󱓝"
              color: root.selectedText
              opacity: 0.8
              font.family: root.fontFamily
              font.pixelSize: Style.font.displayLarge
              horizontalAlignment: Text.AlignHCenter
              width: parent.width
            }

            Text {
              text: {
                if (root.tab === "repos" && root.repoError) return root.repoError
                if (root.listError) return root.listError
                if (root.filterText) return "No matches for “" + root.filterText + "”"
                if (root.tab === "repos") return "No repos — Alt+N to add"
                return "No tasks — Alt+N to create"
              }
              color: root.foreground
              opacity: 0.7
              font.family: root.fontFamily
              font.pixelSize: Style.font.title
              horizontalAlignment: Text.AlignHCenter
              width: parent.width
            }
          }

          Column {
            id: newTaskForm
            anchors.fill: parent
            spacing: Style.space(8)
            visible: root.screen === "new"
            clip: true

            Text {
              id: newTaskRepoLabel
              width: parent.width
              text: "Repo"
              color: root.foreground
              opacity: 0.7
              font.family: root.fontFamily
              font.pixelSize: Style.font.caption
            }

            ListView {
              id: formRepoList
              width: parent.width
              height: {
                const spacings = 4 + (newTaskWorktreeToggle.visible ? 1 : 0)
                return Math.max(
                  0,
                  parent.height
                    - newTaskRepoLabel.height
                    - newTaskNameLabel.height
                    - newTaskNameField.height
                    - (newTaskWorktreeToggle.visible ? newTaskWorktreeToggle.height : 0)
                    - newTaskContainerToggle.height
                    - parent.spacing * spacings
                )
              }
              model: root.formRepoChoices
              clip: true
              spacing: Style.space(4)
              boundsBehavior: Flickable.StopAtBounds
              currentIndex: root.formRepoIndex

              delegate: Rectangle {
                required property int index
                required property var modelData
                width: ListView.view.width
                height: Style.space(36)
                radius: root.cornerRadius
                readonly property bool chosen: root.formRepoIndex === index
                readonly property bool focused: chosen && root.formFocus === "repo"
                color: focused ? root.selectedBackground : "transparent"
                opacity: chosen && !focused ? 0.78 : 1

                Text {
                  anchors.fill: parent
                  anchors.leftMargin: Style.space(10)
                  anchors.rightMargin: Style.space(10)
                  text: (parent.chosen ? "●  " : "   ") + modelData.name + (modelData.path ? "  " + modelData.path : "")
                  color: parent.focused ? root.selectedText : root.foreground
                  font.family: root.fontFamily
                  font.pixelSize: Style.font.body
                  elide: Text.ElideMiddle
                  verticalAlignment: Text.AlignVCenter
                }

                MouseArea {
                  anchors.fill: parent
                  onClicked: {
                    root.formRepoIndex = index
                    root.formFocus = "repo"
                    root.ensureFormRepoVisible()
                  }
                }
              }
            }

            Text {
              id: newTaskNameLabel
              width: parent.width
              text: "Name"
              color: root.foreground
              opacity: 0.7
              font.family: root.fontFamily
              font.pixelSize: Style.font.caption
            }

            Rectangle {
              id: newTaskNameField
              width: parent.width
              height: root.headerHeight
              radius: root.cornerRadius
              readonly property bool focused: root.formFocus === "name"
              color: focused ? root.selectedBackground : "transparent"

              Text {
                anchors.fill: parent
                anchors.leftMargin: parent.focused ? Style.space(12) : 0
                anchors.rightMargin: parent.focused ? Style.space(12) : 0
                text: {
                  const caret = parent.focused && newTaskNameCaret.lit ? "▌" : ""
                  return (root.formName || "New task name…") + caret
                }
                color: parent.focused ? root.selectedText : root.foreground
                opacity: parent.focused || root.formName ? 1 : 0.58
                font.family: root.fontFamily
                font.pixelSize: Style.font.heading
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
              }

              Timer {
                id: newTaskNameCaret
                interval: 530
                running: newTaskNameField.focused
                repeat: true
                property bool lit: true
                onTriggered: lit = !lit
                onRunningChanged: if (running) lit = true
              }

              MouseArea {
                anchors.fill: parent
                cursorShape: Qt.IBeamCursor
                onClicked: root.formFocus = "name"
              }
            }

            Toggle {
              id: newTaskWorktreeToggle
              width: parent.width
              visible: root.formRepo && root.formRepo.kind === "repo"
              label: "Worktree"
              description: root.formWorktree ? "Create a git worktree / jj workspace" : "Use the main checkout"
              checked: root.formWorktree
              hasCursor: root.formFocus === "worktree"
              foreground: root.foreground
              fontFamily: root.fontFamily
              onClicked: root.formWorktree = !root.formWorktree
            }

            Toggle {
              id: newTaskContainerToggle
              width: parent.width
              label: "Distrobox isolation"
              description: "Launch terminal, editor, and browser in a container"
              checked: root.formContainer
              hasCursor: root.formFocus === "container"
              foreground: root.foreground
              fontFamily: root.fontFamily
              onClicked: root.formContainer = !root.formContainer
            }
          }

          Column {
            anchors.fill: parent
            spacing: Style.space(8)
            visible: root.screen === "split"

            Text {
              width: parent.width
              text: "From “" + root.splitSourceLabel + "”"
              color: root.foreground
              opacity: 0.7
              font.family: root.fontFamily
              font.pixelSize: Style.font.caption
              elide: Text.ElideMiddle
            }

            Text {
              width: parent.width
              text: root.splitRepoPath
              color: root.foreground
              opacity: 0.5
              font.family: root.fontFamily
              font.pixelSize: Style.font.caption
              elide: Text.ElideMiddle
            }

            Toggle {
              width: parent.width
              label: "Chat only"
              description: root.formChatOnly
                ? "Same checkout — no new worktree / jj workspace"
                : "New linked worktree / jj workspace from source"
              checked: root.formChatOnly
              hasCursor: root.formFocus === "chatonly"
              foreground: root.foreground
              fontFamily: root.fontFamily
              onClicked: {
                root.formChatOnly = !root.formChatOnly
                root.formFocus = "chatonly"
              }
            }

            Toggle {
              width: parent.width
              label: "Write HANDOFF"
              description: root.formWriteHandoff
                ? "Create workspace/HANDOFF.md with Goal and Success criteria"
                : "Fork only — no HANDOFF.md"
              checked: root.formWriteHandoff
              hasCursor: root.formFocus === "handoff"
              foreground: root.foreground
              fontFamily: root.fontFamily
              onClicked: {
                root.formWriteHandoff = !root.formWriteHandoff
                root.formFocus = "handoff"
              }
            }

            Text {
              width: parent.width
              visible: root.formWriteHandoff
              text: "Goal"
              color: root.foreground
              opacity: 0.7
              font.family: root.fontFamily
              font.pixelSize: Style.font.caption
            }

            Rectangle {
              width: parent.width
              height: Style.space(40)
              visible: root.formWriteHandoff
              radius: root.cornerRadius
              color: root.formFocus === "goal" ? root.selectedBackground : "transparent"

              Text {
                anchors.fill: parent
                anchors.leftMargin: Style.space(10)
                anchors.rightMargin: Style.space(10)
                text: root.formHandoffGoal || "One paragraph…"
                color: root.formFocus === "goal" ? root.selectedText : root.foreground
                opacity: root.formHandoffGoal ? 1 : 0.58
                font.family: root.fontFamily
                font.pixelSize: Style.font.body
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
              }

              MouseArea {
                anchors.fill: parent
                onClicked: root.formFocus = "goal"
              }
            }

            Text {
              width: parent.width
              visible: root.formWriteHandoff
              text: "Success criteria"
              color: root.foreground
              opacity: 0.7
              font.family: root.fontFamily
              font.pixelSize: Style.font.caption
            }

            Rectangle {
              width: parent.width
              height: Style.space(40)
              visible: root.formWriteHandoff
              radius: root.cornerRadius
              color: root.formFocus === "success" ? root.selectedBackground : "transparent"

              Text {
                anchors.fill: parent
                anchors.leftMargin: Style.space(10)
                anchors.rightMargin: Style.space(10)
                text: root.formHandoffSuccess || "1. Observable outcome…"
                color: root.formFocus === "success" ? root.selectedText : root.foreground
                opacity: root.formHandoffSuccess ? 1 : 0.58
                font.family: root.fontFamily
                font.pixelSize: Style.font.body
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
              }

              MouseArea {
                anchors.fill: parent
                onClicked: root.formFocus = "success"
              }
            }
          }

          Flickable {
            anchors.fill: parent
            visible: root.screen === "progress"
            clip: true
            contentWidth: width
            contentHeight: progressText.implicitHeight
            boundsBehavior: Flickable.StopAtBounds

            Text {
              id: progressText
              width: parent.width
              text: root.progressLog
              color: root.foreground
              font.family: root.fontFamily
              font.pixelSize: Style.font.caption
              wrapMode: Text.WrapAnywhere
            }
          }
        }

        Text {
          width: parent.width
          height: root.footerHeight
          text: {
            const details = root.errorDetail.length > 0 ? "Show details · " : ""
            if (root.screen === "new") return details + "Tab fields · ↑↓ repo · Space toggle · Enter create · Esc back"
            if (root.screen === "split") return details + "Tab fields · Space toggles · Enter fork · Esc back"
            if (root.screen === "rename") return details + "Enter save · Esc back"
            if (root.screen === "progress") return root.progressDone ? "Enter close" : "Creating…"
            if (root.tab === "archived") return details + "↵ restore · ⌥n new · ⌥e rename · ⌥⇧d delete · ←→ tabs"
            if (root.tab === "repos") return details + "↵ new task · ⌥n add · ⌥d remove · ←→ tabs"
            return details + "↵ switch · ⌥n new · ⌥s split · ⌥e rename · ⌥d archive · ⌥⇧d delete · ←→ tabs"
          }
          color: root.foreground
          opacity: 0.55
          font.family: root.fontFamily
          font.pixelSize: Style.font.caption
          elide: Text.ElideRight
          verticalAlignment: Text.AlignVCenter
        }
      }
    }
  }

  TextMetrics {
    id: switchMessageMetrics
    font.family: Style.font.family
    font.bold: true
    font.pixelSize: Style.font.title
    text: root.switchOsdMessage
  }

  TextMetrics {
    id: switchIconMetrics
    font.family: Style.font.family
    font.pixelSize: Style.font.displayLarge
    text: root.switchOsdIcon
  }

  PanelWindow {
    id: switchPanel
    visible: root.switchOsdOpen
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"
    WlrLayershell.namespace: "tsk-taskspace-switch"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    mask: Region {}

    readonly property int pad: Style.space(16)
    readonly property int gap: Math.round(Style.space(16) * 2 / 3)
    readonly property int iconInkWidth: Math.ceil(switchIconMetrics.tightBoundingRect.width)
    readonly property int messageWidth: Math.min(Math.ceil(switchMessageMetrics.advanceWidth), Style.space(325))
    readonly property int contentWidth: switchPanel.iconInkWidth + switchPanel.gap + switchPanel.messageWidth

    BorderSurface {
      id: switchCard
      width: switchCard.borderLeft + switchPanel.pad + switchPanel.contentWidth + switchPanel.pad + switchCard.borderRight
      height: switchCard.borderTop + switchPanel.pad + Style.font.displayLarge + switchPanel.pad + switchCard.borderBottom
      anchors.horizontalCenter: parent.horizontalCenter
      anchors.bottom: parent.bottom
      anchors.bottomMargin: Style.space(67)
      color: Util.alpha(Color.background, 0.97)
      borderSpec: Border.surfaceSpec("popups", "border", Color.popups.border, Math.max(1, Style.space(2)))
      radius: Style.cornerRadius
      opacity: root.switchOsdOpen ? 1 : 0

      Row {
        anchors.fill: parent
        anchors.topMargin: switchCard.borderTop + switchPanel.pad
        anchors.rightMargin: switchCard.borderRight + switchPanel.pad
        anchors.bottomMargin: switchCard.borderBottom + switchPanel.pad
        anchors.leftMargin: switchCard.borderLeft + switchPanel.pad
        spacing: switchPanel.gap

        Item {
          width: switchPanel.iconInkWidth
          height: parent.height
          Text {
            x: Math.round(-switchIconMetrics.tightBoundingRect.x)
            anchors.verticalCenter: parent.verticalCenter
            text: root.switchOsdIcon
            font: switchIconMetrics.font
            color: Color.popups.text
          }
        }

        Text {
          width: switchPanel.messageWidth
          anchors.verticalCenter: parent.verticalCenter
          text: root.switchOsdMessage
          font: switchMessageMetrics.font
          color: Color.popups.text
          elide: Text.ElideRight
          maximumLineCount: 1
        }
      }
    }
  }
}
