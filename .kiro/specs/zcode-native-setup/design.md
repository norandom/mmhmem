# Design Document: zcode-native-setup

## Overview

ZCode becomes the sixth agent of `mmhmem setup`, built on the existing
`Agent` trait in `src/setup/agents/`. A new module plans two things as
whole-file bytes chained per file, exactly as the other agents do:

- the server entry `mcp.servers.mmhmem` (`type`, `command`, `args`) in
  `~/.zcode/cli/config.json`, the settings file ZCode loads;
- mmhmem's delimited `routing` section in `~/.zcode/AGENTS.md`, the user
  instruction file ZCode loads for every workspace.

Detection works from ZCode's own folders and never starts a program. The
check reads the entry back from the settings file, starts that command and
runs the standard Model Context Protocol steps; it cannot ask ZCode itself,
so it says so. One guard protects a user's other servers: when ZCode is
reading the shared fallback file `~/.agents/mcp.json`, setup skips ZCode
rather than make ZCode stop reading it.

The facts this design rests on are in `research.md`; every one of them was
read from ZCode 4.2.0's own runtime on 2026-12-08.

### Goals

- Ticking ZCode installs both features the requester asked for, with no
  manual step left but a new session.
- A "pass" for ZCode means what it means for the other tools: the command
  ZCode would start answers as mmhmem, and nothing in ZCode's settings stops
  ZCode from using it.
- The same review, backup, journal, rollback and removal as for the other
  five tools, with no new mechanism.
- Nothing of the user's is lost: other servers, keys inside mmhmem's entry,
  the rest of the instruction file, file permissions.

### Non-Goals

- A read-routing hook for ZCode (its hook contract is not researched).
- The memory guide skill or the recap command for ZCode.
- Servers for a workspace's own ZCode settings, or for other tools through
  `~/.agents/mcp.json`.
- Validating mmhmem's entry against ZCode's strict entry schema (the list of
  accepted keys belongs to ZCode and will change).
- Asking ZCode itself whether it sees mmhmem (it has no command for that).

## Boundary Commitments

### This Spec Owns

- The ZCode agent module: detection, the two planned entries, their removal
  and the functional check.
- The ZCode id, label and display position in the registry, and its line of
  the next steps.
- The `Agent::default_features` trait method and its use by the tools screen
  and the default selection.
- The `McpFallbackHidden` agent problem and the `from_zcode_json`
  registration reader.
- The ZCode text in the README, the installation guide and the manual
  example under `deploy/examples/`.

### Out of Boundary

- Every other agent's module and behavior; their defaults do not change.
- The plan engine, the install record, the review screen, the check
  pipeline, the update and removal flows: reused, not modified.
- The routing instructions text (`deploy/instructions/mmhmem-routing.md`).
- ZCode's own files other than the two named, and anything under
  `~/.zcode/v2` (listed as a detection path, never opened).
- Marketplace plugin manifests under `plugins/` and `.marketplace/`.

### Allowed Dependencies

- `zcode.rs` may use `Env`, `FileChain`, `AgentProblem`, the record types,
  `edit::json`, `edit::markdown`, the embedded routing instructions and the
  change summaries, like `antigravity.rs`.
- `zcode_check.rs` may use `Registration`, `Steps`, `read_registration` and
  the record types, like `antigravity_check.rs`.
- Nothing in `setup` may start the `zcode` program.
- `zcode.rs` reads `~/.agents/mcp.json` only to count its servers; it never
  writes it.

### Revalidation Triggers

- A ZCode release that moves `~/.zcode/cli/config.json` or
  `~/.zcode/AGENTS.md`, renames `mcp.servers`, or changes when the fallback
  file is read (research.md names the runtime functions to re-check).
- A request for a ZCode read-routing hook, skill or recap command.
- A change to `Agent::default_features` or to how the tools screen picks
  defaults.

## Architecture

### Existing Architecture Analysis

Each agent is one module implementing `Agent` (`src/setup/agents/mod.rs`):
`detect`, `features`, `plan` (whole-file bytes chained per file through
`FileChain`), `check`, `plan_remove` and `pending_steps`. The registry lists
them in `DISPLAY_ORDER`; the flow (`src/setup/ui/flow.rs`) builds the same
list again with the Claude Desktop profile. The tools screen and the default
selection both hard-code the same rule, "shared memory plus the read-routing
hook where the agent has one". Checks share `Steps`, which runs the
registration and handshake steps and then the agent's own steps; a failed
check rolls the agent's files back (`plan_apply.rs`).

Antigravity (`antigravity.rs`, `antigravity_check.rs`) is the closest
pattern: a settings file edited leaf key by leaf key, a check that reads the
registration back from the file and skips the command step when the agent's
program is absent.

### Architecture Pattern & Boundary Map

```
tools screen / default selection
   └─ Agent::default_features (new; ZCode: memory + instructions)
flow.rs registry ──► Registry::builtin ──► zcode::Zcode
                                              │ detect   (folders only; no program is started)
                                              │ plan     (mcp entry, instructions section;
                                              │           fallback guard)
                                              │ check    (zcode_check.rs)
                                              └─ plan_remove
edit::json, edit::markdown, assets::ROUTING_INSTRUCTIONS  (unchanged)
plan engine, record, review, rollback                      (unchanged)
```

### Technology Stack

Unchanged: Rust, the project's own JSON and Markdown editors, the existing
check pipeline. No new dependency.

## File Structure Plan

### Directory Structure

New files:

- `src/setup/agents/zcode.rs` — the ZCode agent: paths, detection, the two
  planned entries, the fallback guard and removal.
- `src/setup/agents/zcode_check.rs` — the functional check.
- `src/setup/agents/zcode_tests.rs` — unit tests of detection, planning,
  re-planning and removal.
- `src/setup/agents/zcode_check_tests.rs` — unit tests of the check and the
  registration reader.
- `tests/setup_cli_zcode.rs` — the setup flow for ZCode on a temporary home
  with the real program.
- `tests/fixtures/setup/agents/zcode/README.md` — what the fixtures are.
- `tests/fixtures/setup/agents/zcode/config-other-servers.json` — a
  hand-written settings file in the shape ZCode writes, with other servers
  and unrelated settings.
- `tests/fixtures/setup/agents/zcode/agents-md-other-notes.md` — a
  hand-written instruction file with the user's own notes.
- `deploy/examples/zcode-config.json` — the manual registration example.

### Modified Files

- `src/setup/record.rs` — `AgentId::Zcode`.
- `src/setup/agents/mod.rs` — the module, `DISPLAY_ORDER`, `key`,
  `Registry::builtin`, and `Agent::default_features`.
- `src/setup/agents/problem.rs` — `AgentProblem::McpFallbackHidden`.
- `src/setup/adopt_plan.rs` — the label "ZCode".
- `src/setup/check_registration.rs` — `Registration::from_zcode_json`.
- `src/setup/ui/text.rs` — `NEXT_ZCODE`, `next_step`, `ALL`.
- `src/setup/ui/flow.rs` — the registry the flow builds.
- `src/setup/ui/flow_select.rs`, `src/setup/ui/flow_home.rs` — defaults
  from `Agent::default_features`.
- Tests that list the agents: `registry_tests.rs`, `text_tests.rs`,
  `tests/install_docs.rs`; the menu snapshots under
  `src/setup/ui/snapshots/`.
- `README.md`, `docs/installation.md`.

## System Flows

### Plan for ZCode (install, update and re-run)

1. For each of the two features in menu order: selected, or not.
2. Selected, shared memory: read the settings file (or `{}` when absent).
   If its `mcp.servers` has no key and `~/.agents/mcp.json` holds at least
   one server, stop with `McpFallbackHidden` (nothing is written for ZCode).
   Otherwise set `type`, `command` and `args` of `mcp.servers.mmhmem`.
   When the three values already match and the record lists the entry,
   nothing is planned.
3. Selected, agent instructions: write the `routing` section into
   `~/.zcode/AGENTS.md`. When the section on disk equals the one wanted and
   the record lists it, nothing is planned.
4. Not selected: each recorded entry of that feature is taken out.
5. The changes go to the review screen and through the unchanged plan
   engine.

### Check for ZCode

1. The registration is read from the settings file's bytes with
   `Registration::from_zcode_json` and started for the standard steps.
2. While those passed, the config-load step reads `features.mcp` from the
   same file: `false` fails with "mmhmem is switched off in ZCode".
3. The command step stays skipped and the result carries the note that only
   the settings file was checked.
4. A failed check rolls ZCode's files back, as for every agent.

## Requirements Traceability

| Requirement | Component | Tests |
|---|---|---|
| 1.1, 1.2, 1.3 | `zcode.rs` `mcp_change` | `zcode_tests.rs` (missing file, golden file, byte-identical round trip) |
| 1.4 | `zcode.rs` constants `MANAGED`, the values written | `zcode_tests.rs` (exact entry); `tests/install_docs.rs` (example) |
| 1.5 | `zcode.rs` `Draft.hide_diff` | `zcode_tests.rs` (hidden diff); `tests/setup_cli_zcode.rs` |
| 1.6 | `owner_only: false` on the change (plan engine keeps the mode) | `zcode_tests.rs` (mode kept) |
| 2.1, 2.2, 2.3 | `zcode.rs` `instructions_change`, `edit::markdown` | `zcode_tests.rs` |
| 2.4 | `Agent::default_features`, `Zcode::default_features` | `zcode_tests.rs`, `tests/setup_cli_zcode.rs` |
| 2.5 | `AgentProblem::Markdown` from `edit::markdown` | `zcode_tests.rs` |
| 3.1, 3.2, 3.3 | `zcode.rs` `detect` | `zcode_tests.rs` (no call reaches the runner) |
| 4.1, 4.2, 4.3 | `zcode.rs` `hidden_fallback` | `zcode_tests.rs`; `tests/setup_cli_zcode.rs` |
| 5.1 | `check_registration.rs`, `zcode_check.rs` | `zcode_check_tests.rs`, `tests/setup_cli_zcode.rs` |
| 5.2 | `zcode_check.rs` `mcp_switch`; `from_zcode_json` (`enabled`) | `zcode_check_tests.rs` |
| 5.3 | `zcode_check.rs` note `NO_CLI` | `zcode_check_tests.rs`, `tests/setup_cli_zcode.rs` |
| 5.4 | unchanged rollback (`flow_apply.rs`) | `tests/setup_cli_zcode.rs` |
| 6.1, 6.2, 6.3, 6.4 | `zcode.rs` `remove_entry` | `zcode_tests.rs`; `tests/setup_cli_zcode.rs` |
| 6.5 | `same && recorded` checks | `zcode_tests.rs` (re-plan), `tests/setup_cli_zcode.rs` |
| 7.1, 7.4 | `README.md`, `docs/installation.md`, `deploy/examples/zcode-config.json` | `tests/install_docs.rs` |
| 7.2 | `text.rs` `NEXT_ZCODE`; no `pending_steps` | `text_tests.rs`, `tests/setup_cli_zcode.rs` |
| 7.3 | `research.md` of this spec | review |

## Components and Interfaces

### setup/agents

#### ZCode agent (`zcode.rs`)

- `pub struct Zcode { pub binary: PathBuf }`, `Zcode::new(binary)`.
- Paths: `Zcode::config_file(env)` is `~/.zcode/cli/config.json`,
  `Zcode::instructions_file(env)` is `~/.zcode/AGENTS.md`,
  `Zcode::fallback_file(env)` is `~/.agents/mcp.json`.
- Constants: `PROGRAM = "zcode"`, the folders `cli` and `v2`, the entry
  path `mcp.servers.mmhmem`, the managed keys `type`, `command`, `args`.
- `features()` → `[Feature::Mcp, Feature::Instructions]`;
  `default_features()` → the same two.
- `detect`: found when `zcode` is on the `PATH` (looked up, never started)
  or any of `~/.zcode/cli`, `~/.zcode/v2`, `~/.zcode/cli/config.json`,
  `~/.zcode/AGENTS.md` exists. The version is always `None`. Not found:
  "ZCode is not installed".
- `plan(env, want, rec)`: the flow above. One `Planner` holds the record and
  the `FileChain`; `put` adds one change unless the record already holds an
  identical entry, and turns an identical but unrecorded entry into "keep
  and track" (as OpenCode's planner does). `remove` takes one recorded entry
  out.
- The server change has `hide_diff: true` (the file can hold other servers'
  secrets) and `owner_only: false` (an existing file keeps its permissions;
  a new one gets the engine's default, `0600` on Unix).
- `plan_remove`: every recorded entry out; a file that no longer parses is
  left alone and stays in the record for the drift report. When the last
  entry and the parents this install created are pruned from the settings
  file, the file stays as `{}` — it is ZCode's own file, as for the other
  agents (only a whole file mmhmem owns is deleted); the instruction file is
  deleted when setup created it and nothing is left in it.
- `pending_steps`: none.
- `hidden_fallback(config, input, fallback)`: `Some(count)` only when the
  settings text has no server and the fallback file is valid JSON whose
  `mcpServers` is an object with at least one key.

#### ZCode check (`zcode_check.rs`)

- `check(agent, env, rec) -> CheckReport`: `Steps::start` with the
  registration from `Registration::from_zcode_json(bytes, "mmhmem")`; then,
  while no step failed, the config-load step from `mcp_switch(file)` and
  the note `NO_CLI`. Notes are prefixed `● ZCode — ` only when the check
  did not fail, as in `antigravity_check.rs`.
- `mcp_switch(file) -> StepResult`: `Pass` unless the settings file says
  `features.mcp: false`, which is `Fail(AgentFailure::Disabled)`.

#### Registry and trait (`mod.rs`, `flow.rs`)

- `AgentId::Zcode`, key `zcode`, last in `DISPLAY_ORDER` (after
  Antigravity), so no existing record changes meaning.
- `Agent::default_features(&self) -> Vec<Feature>`: the default gives shared
  memory and, where the agent has one, the read-routing hook — the rule the
  flow used to hard-code. `Zcode` overrides it.
- `Registry::builtin` and the flow's `registry()` both add `Zcode`.

#### Agent problem (`problem.rs`)

- `AgentProblem::McpFallbackHidden { config, fallback, servers }`, shown
  as: "ZCode reads {fallback} only while {config} lists no server; adding
  mmhmem there would stop ZCode loading the {n} server(s) from {fallback}.
  Add them in ZCode's settings first, then run setup again". Paths only,
  never file text.

#### Registration (`check_registration.rs`)

- `Registration::from_zcode_json(bytes, name)`: the object at
  `mcp.servers.<name>`; `type` absent or `stdio` (anything else is
  `NotLocal`); `enabled: false` is `Disabled`; `command` must be a non-empty
  string; `args`, `env` and `cwd` as in the Claude reader.

### setup/ui

#### Text (`text.rs`)

- `NEXT_ZCODE = "ZCode: start a new session."`, returned by `next_step` and
  listed in `ALL`.

## Data Models

### Install record (`install.json`) for ZCode after an install

```json
"zcode": {
  "features": {"mcp": true, "instructions": true},
  "managed": [
    {
      "kind": "json_entry",
      "file": "<home>/.zcode/cli/config.json",
      "pointer": ["mcp", "servers", "mmhmem"],
      "managed_keys": ["type", "command", "args"],
      "sha256": "…", "backup": "backups/<time>/…", "missing_parents": 3,
      "created_file": true, "state": "done"
    },
    {
      "kind": "markdown_section",
      "file": "<home>/.zcode/AGENTS.md",
      "section": "routing",
      "sha256": "…", "backup": null, "created_file": true, "state": "done"
    }
  ],
  "pending_user_steps": [],
  "last_check": {"at": "…", "result": "pass", "details": [
    {"step": "registration", "outcome": "pass"},
    {"step": "handshake", "outcome": "pass"},
    {"step": "tools_list", "outcome": "pass"},
    {"step": "status_tool", "outcome": "pass"},
    {"step": "agent_command", "outcome": "skipped"},
    {"step": "hook_sample", "outcome": "skipped"},
    {"step": "config_load", "outcome": "pass"}
  ]}
}
```

The schema stays version 1: `AgentId` is an open-by-name string in the
record, and a record without `zcode` reads as before.

## Error Handling

### Error Strategy

| Situation | Behavior |
|---|---|
| Settings file missing | created with only the mmhmem entry |
| Settings file not valid JSON | `AgentProblem::Json` naming the file; ZCode is skipped, nothing written |
| Instruction file not UTF-8 | `AgentProblem::Unreadable` (invalid data); skipped |
| Section markers repeated or not closed | `AgentProblem::Markdown`; skipped |
| Fallback file holds servers while the settings file lists none | `AgentProblem::McpFallbackHidden`; skipped, nothing written |
| Fallback file unreadable or invalid | ignored; mmhmem is registered (nothing is proven to be lost) |
| `features.mcp` is `false` (check) | the check fails with `Disabled`; files restored |
| Entry `enabled: false` (check) | registration is `Disabled`; the check fails; files restored |
| A recorded file that no longer parses at removal | left alone; its entry stays for the drift report |

Failures hold paths, key names and counts only; no file text reaches a
message, a `Display` or a `Debug`.

### Monitoring

Nothing new. The check's stored details show `agent_command` as skipped
for ZCode, which is the expected shape.

## Testing Strategy

### Unit Tests

- `zcode_tests.rs`: detection for each mark and for none (and that the
  runner receives no call); the file paths; a missing settings file created
  with exactly mmhmem's entry and three missing parents; a golden settings
  file (other servers, unrelated settings, odd formatting, LF and CRLF):
  add then remove is byte-identical, unrelated settings untouched; user
  keys inside the entry survive install and removal; a moved program updates
  the entry; a de-selected feature loses only its own entry; re-planning an
  unchanged recorded install plans nothing; the hidden diff; the fallback
  guard in its three cases; the instruction file (new, existing notes,
  no final newline, ambiguous markers); `default_features`.
- `zcode_check_tests.rs`: pass with the note and `agent_command` skipped;
  `features.mcp: false` fails with `Disabled`; `enabled: false` fails at
  the registration step; `type: "http"` is not local; `from_zcode_json`
  reads `args`, `env` and `cwd`; a failed probe carries no note.

### Integration Tests

- `tests/setup_cli_zcode.rs`: the flow without a terminal on a temporary
  home with the real program — first install (both files, the record, the
  passing check, the next step), the re-run with nothing to change, the
  fallback guard (nothing written, the reason shown), the switched-off
  failure (files restored), and the removal through the menu's calls.
- `tests/install_docs.rs`: the README and the guide carry the ZCode step
  naming both files; the example is valid and uses only schema keys.
- `registry_tests.rs`, `text_tests.rs`: ZCode is listed.
- Menu snapshots: one more line for ZCode on the home and tools screens.

### Update

Every run that follows an update plans the recorded choices plus every tool
that is installed, absent from the record and first offered by a release
later than the one updated from (`AgentId::new_since`: ZCode since v1.2.2),
with its default features, as a reviewed change. Each caller of
`Flow::plan_recorded` names that release, so none can forget it: the run
the restart starts (`Flow::resume`, told by `--updated-from <tag>`, an
internal argument like `--restarted`), the update that needs no restart,
and the install command run again on an installed system
(`update::bootstrap`, which holds the recorded release). v1.2.1 covered
only the first two. Only that update offers the tool: every later one
comes from a release that knows it, so a tool the user switched off is not
offered again.

### E2E

Extended. `scripts/e2e-scenarios.ps1` has a `zcode` phase
(`Invoke-ZcodePhase`), run by `installer-e2e.yml` after Antigravity's on
every runner and shell: a fresh home plus `~/.zcode/cli` (no fake program:
setup must never start the desktop app), the one-liner without a terminal,
then `Get-ZcodeFailures` checks both files, the record entry, each check
step (five pass; `agent_command` and `hook_sample` stay skipped) and the
result lines; `assert-installed -Run zcode` follows. The same assertions
have offline cases in `scripts/test-e2e-harness.ps1`.
