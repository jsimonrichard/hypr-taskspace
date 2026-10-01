# Lane UX in tsk — one-pager

> **Implementation status (2026-10-01):** Superseded by the HANDOFF-centered API on
> `main`. Shipped: `workspace/HANDOFF.md` + `tsk task instruct` / `handoff` /
> `--handoff`, `--from*` fork flags, Omarchy **Alt+S** → `tsk task fork` (optional
> HANDOFF + chat-only), `.tsk/AGENT_NOTES.md`, enriched `tsk task list` (goal +
> age). **No `tsk lane.*` wrapper.** Remaining from the original draft: wait /
> overnight nudge chips (Phase 2). See also deferred product notes that landed
> alongside: `no-max-open-tasks`, `taskspace-switch-skip-same-global`,
> `jj-stale-prompt-update`.

**Status:** design draft (2026-09-21); superseded 2026-10-01  
**Audience:** hypr-taskspace implementers  
**Context:** orch HANDOFF (`~/Desktop/orchestration/HANDOFF.md`) is private and underused mid-flow. Usage Scout weekly reviews (mega-threads, overnight resumes, skipped Lane B) + Fri Sep 18 narsil “continue the agent brief” burst show the *good* shape already happens when the door is small. Put that door in **tsk + Omarchy**, not a second CLI.

Related in-repo: `notes/task-new-fork-from.md` (VCS fork-from flags — complementary, not the same as chat/lane split).

---

## Decision

**Fold lane / split UX into tsk.** Keep **planner brains** out (private orch or a thin script that shells out to `tsk`).

| In tsk (public product) | Stay private / out of tsk |
|-------------------------|---------------------------|
| Mid-flow **split / fork** (handoff → optional new task → editor) | Parse a multi-concern plan → N lanes |
| **Brief** write/show conventions (`AGENT_BRIEF.md`) | Portfolio prioritization / “what next” |
| Omarchy **nudges** (wait / turn-cap / overnight) | Auto-implementing agents |
| `tsk lane status` (parked vs live + goal one-liner) | Usage metering (Usage Scout) |
| Composite create+brief+editor when useful | House-rules prose (install gist into *product* repos) |

Principle (unchanged): **one concern × one jj/git workspace × one tsk task × one agent thread.** tsk owns environment + interrupt UX; planners only *call* it.

---

## Why (evidence, short)

- Desk week: Cursor median gap ~3 min, ~90 mid waits, mega-threads 55/50/46, overnight resumes up — babysit tax.
- Orch `lane provision` exists conceptually but loses to ceremony at the moment of pain (mid-thread, not pre-plan).
- Laptop Fri: many short “continue the work in the agent brief” composers across ADL tsk tasks + Claude in parallel — prove briefs+multi-task work when starting cost is low.

---

## Target UX

### 1. `split-from-here` / `tsk task fork` (primary)

One command or Omarchy action from the **current** task:

1. Snapshot a 5-line handoff into the brief (goal / done / next / risks / concern name).
2. `tsk task new <slug>` with linked checkout — prefer **`--from-current`** once `task-new-fork-from` lands (same parent `@`, new workspace).
3. Write canonical `AGENT_BRIEF.md` (see schema below).
4. Optionally switch + `tsk task editor`.
5. Leave the old task/thread parked (do not auto-continue the old composer).

**Chat-only mode:** `--no-worktree` or “same checkout, new brief + open editor cue” when the split is conversational, not a VCS concern.

### 2. Soft nudges (Omarchy / bar / overlay)

Non-modal chips, one click → fork:

| Trigger | Chip |
|---------|------|
| Agent busy / wait ≥ ~10 min | “Lane B?” |
| Same thread ~12–15 user turns | “Split remaining?” |
| Resume task idle ≥ ~8h | Default **Fresh + handoff**, not Continue |

Nudges are optional config; defaults should favor split without nagging every minute.

### 3. Briefs as first-class

- Canonical path: `~/tsk-tasks/<id>/.tsk/AGENT_BRIEF.md` (promote beyond unused `agent-notes.md`, or make notes an alias / append-only log and brief the structured contract).
- CLI: `tsk task brief show|write|edit` (or `tsk task instruct` writing the same file).
- Lane agents: first action = read brief (document in `docs/cursor.md`).

### 4. `tsk lane status` (thin)

List active tasks with brief **Goal** one-liner + age since last switch. Wrapper over `tsk task list` + brief head — enough to see parallel portfolio without orch.

---

## AGENT_BRIEF.md schema (v0)

Canonical: `~/tsk-tasks/<task-id>/.tsk/AGENT_BRIEF.md`

```markdown
# AGENT_BRIEF

- **task_id:** t…
- **task_name:** human slug
- **split_from:** optional parent task id / “chat”
- **created:** ISO-8601
- **repo:** TSK_TASK_REPO
- **source_repo:** main checkout if linked

## Goal
One paragraph.

## Done so far
Bullets (from split snapshot).

## Scope
Numbered steps for *this concern only*.

## Out of scope
Other lanes / parent thread owns these.

## Success criteria
Numbered, observable.

## Handoff notes
Repro, failing command, links.
```

Fail closed on write if Goal + Success criteria missing (when called from `fork` / `brief write --strict`).

---

## Shipping slices (suggested order)

1. **Brief I/O** — write/validate/show `AGENT_BRIEF.md`; seed or migrate from `agent-notes.md`.
2. **`tsk task fork`** — name + optional concern blurb → new task (`--from-current` when available) → brief → optional `--open-editor` / `--no-switch`.
3. **Wire `task-new-fork-from`** — land `--from` / `--from-current` / `--from-workspace` (see that note); fork depends on it for correct jj parent.
4. **Omarchy: Split action** — keybind / menu → `tsk task fork` (prompt for slug + one-line goal).
5. **Omarchy: wait / overnight chips** — best-effort hooks (idle timer, or documented manual “Split” until Cursor exposes wait signals).
6. **`tsk lane status`** — brief goal one-liners.
7. **Later** — composite RPC create+brief+editor; Cursor/Claude “open with brief” if APIs exist; private orch becomes `for concern in plan: tsk task fork …`.

---

## Out of scope (for hypr-taskspace)

- Plan parsing / portfolio brain (private orch)
- Prompt-injecting into Cursor/Claude agent runtimes (until a stable API; today: file + human/composer open)
- Multi-root `task.code-workspace` as a substitute for N tasks
- Vendoring house-rules / gate into tsk (gist → product repos only)
- Changing default fork base away from trunk/main except via explicit flags

---

## Success criteria

1. From a live task, one keybind/command creates a sibling task with a valid brief and opens the editor on the new checkout in &lt; ~5s of user input (slug + one-line goal).
2. Default fork uses a **new** jj workspace / git worktree (`--from-current` when set), not a shared dirty tree.
3. Omarchy exposes Split without opening a second terminal to remember orch flags.
4. `docs/cursor.md` documents “read `AGENT_BRIEF.md` first.”
5. Private orch (if kept) only shells out to these verbs — no duplicate provision logic.

---

## Open decisions

1. **Name:** `tsk task fork` vs `tsk task split` vs `tsk lane spawn`?
2. **Brief vs notes:** replace `agent-notes.md`, dual-write, or notes=log / brief=contract?
3. **Chat-only split:** first-class flag, or tell users to open a new composer manually after `brief write`?
4. **Nudge signals:** ship manual Split only in MVP, or invest in idle/wait detection in the shell?
5. **Upstream vs private:** land fork-from + fork in public hypr-taskspace (yes for UX); keep plan→N as private caller only.

---

## One-line summary

**tsk becomes the lane door Omarchy can open mid-flow; orch keeps the rare plan→N brain.**
