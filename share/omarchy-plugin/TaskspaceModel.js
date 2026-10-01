function parseTaskList(text) {
  var parsed = JSON.parse(text || "[]")
  if (Array.isArray(parsed))
    return { active: parsed, archived: [] }
  return {
    active: Array.isArray(parsed.active) ? parsed.active : [],
    archived: Array.isArray(parsed.archived) ? parsed.archived : []
  }
}

function parseRepos(text) {
  try {
    var parsed = JSON.parse(text || "[]")
    if (Array.isArray(parsed)) return parsed
  } catch (e) {
  }
  return parseRepoText(text)
}

function parseRepoText(text) {
  var lines = String(text || "").split("\n")
  var out = []
  for (var i = 0; i < lines.length; i++) {
    var line = lines[i]
    if (!line || line.indexOf("No repos") === 0) continue
    var id = line.substring(0, 20).trim()
    var rest = line.substring(22)
    var split = rest.indexOf("  ")
    if (split < 0) continue
    out.push({
      id: id,
      name: rest.substring(0, split),
      path: rest.substring(split + 2),
      url: null
    })
  }
  return out
}

function rowLabel(item) {
  if (!item) return ""
  if (item.kind === "new-task") return "New Task"
  if (item.kind === "new-repo") return "New Repo"
  if (item.kind === "default") return "default taskspace"
  if (item.kind === "repo") return item.name || item.path || item.id || ""
  return item.name || item.id || ""
}

function rowIcon(item) {
  if (!item) return ""
  if (item.kind === "new-task" || item.kind === "new-repo") return "󰐕"
  if (item.kind === "default") return "󰣇"
  if (item.kind === "repo") return "󰣞"
  if (item.status === "archived") return "󰀼"
  return "󱓝"
}

function rowDetail(item) {
  if (!item) return ""
  if (item.kind === "new-task" || item.kind === "new-repo" || item.kind === "default") return ""
  if (item.kind === "repo") return item.path || ""
  return item.repo_name || ""
}

function matches(item, query) {
  if (!query) return true
  var hay = (rowLabel(item) + " " + (item.id || "") + " " + (item.path || "") + " " + (item.repo_name || "")).toLowerCase()
  return hay.indexOf(query) !== -1
}

function lastActiveAtMs(item) {
  var raw = item && item.last_active_at
  if (!raw) return 0
  var ms = Date.parse(raw)
  return isNaN(ms) ? 0 : ms
}

function sortItems(items) {
  return items.slice().sort(function(left, right) {
    if (left.kind === "default" && right.kind !== "default") return -1
    if (right.kind === "default" && left.kind !== "default") return 1
    var accessed = lastActiveAtMs(right) - lastActiveAtMs(left)
    if (accessed !== 0) return accessed
    var nameCmp = String(rowLabel(left)).toLowerCase().localeCompare(String(rowLabel(right)).toLowerCase())
    if (nameCmp !== 0) return nameCmp
    return String(left.id || "").localeCompare(String(right.id || ""))
  })
}

function createdTaskId(text) {
  var match = String(text || "").match(/Created task\s+(\S+)/)
  return match ? match[1] : ""
}

function commandOutput(stdout, stderr) {
  var err = String(stderr || "").trim()
  var out = String(stdout || "").trim()
  if (err && out && err !== out) return err + "\n" + out
  return err || out
}

function isJjStaleError(detail) {
  var text = String(detail || "").toLowerCase()
  if (!text) return false
  if (text.indexOf("working copy is stale") >= 0) return true
  if (text.indexOf("workspace update-stale") >= 0) return true
  return text.indexOf("stale") >= 0 && text.indexOf("update-stale") >= 0
}

function commandErrorSummary(detail) {
  var text = String(detail || "").replace(/\r/g, "").trim()
  if (!text) return ""
  var lines = text.split("\n")
  for (var i = 0; i < lines.length; i++) {
    var line = String(lines[i] || "").replace(/^error:\s*/i, "").trim()
    if (line) return line
  }
  return ""
}

function commandFailureTitle(kind) {
  switch (String(kind || "")) {
    case "create": return "Could not create that task"
    case "split": return "Could not split that task"
    case "restore": return "Could not restore that task"
    case "add-repo": return "Could not register that folder"
    case "switch": return "Could not switch task"
    case "default": return "Could not switch to default"
    case "rename": return "Could not rename that task"
    case "archive": return "Could not archive that task"
    case "delete": return "Could not delete that task"
    case "remove-repo": return "Could not unregister that repo"
    default: return "Command failed"
  }
}

function isSwitchAction(kind) {
  return kind === "restore" || kind === "switch" || kind === "default"
}

/** Repo path for `tsk task new --repo-path` when splitting from a menu task. */
function splitRepoPath(item) {
  if (!item) return ""
  return String(item.source_repo_path || item.repo_path || "").trim()
}

function canSplit(item) {
  if (!item || item.kind !== "task") return false
  if (item.status === "archived") return false
  return !!String(item.source_repo_path || "").trim()
}

/** Build a validating HANDOFF.md from Goal + Success (other required sections stubbed). */
function buildHandoffMarkdown(goal, success) {
  var g = String(goal || "").trim()
  var s = String(success || "").trim()
  return [
    "# HANDOFF",
    "",
    "## Goal",
    g,
    "",
    "## Scope",
    "1. Complete the goal above.",
    "",
    "## Out of scope",
    "- Anything not listed in the goal or success criteria.",
    "",
    "## Success criteria",
    s,
    "",
    "## Constraints",
    "- One concern per task",
    "- Fail closed",
    ""
  ].join("\n")
}
