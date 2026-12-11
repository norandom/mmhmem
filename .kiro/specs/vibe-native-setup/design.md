# Design Document: vibe-native-setup

## Overview

Vibe becomes the seventh agent of `mmhmem setup`, built on the existing
`Agent` trait in `src/setup/agents/`. A new module plans two things as
whole-file bytes chained per file, exactly as the other agents do:

- mmhmem's element in the `[[mcp_servers]]` array of tables of
  `~/.vibe/config.toml`, the settings file both Vibe apps load; the
  element is named `mmhmem`, `transport = "stdio"`,
  `command = ["<installed binary>"]` (a list, which Vibe starts verbatim;
  a string would be shell-split, so a path with spaces could not be
  written) and `args = ["stdio"]`;
- mmhmem's delimited `routing` section in `~/.vibe/AGENTS.md`, the user
  instruction file Vibe loads for every workspace.

Vibe's settings file is TOML and its servers are an **array of tables**
with the server's name *inside* each element, so the existing TOML editor
(which edits named tables for Codex) gains array-element functions:
find mmhmem's element by its `name` key, update only the managed keys in
place, append a new element, or remove mmhmem's element whole. A new
`Target::TomlArrayElement` records the element in the install record and
drift-hashes it cut to the managed keys, so keys the user adds inside the
element are not drift.

Detection looks for Vibe's own folders and files and runs the program only
with `--version`. The check reads the element back from the settings file,
starts that command and runs the standard Model Context Protocol steps;
Vibe has no command that lists its servers, so the check says so, as for
ZCode. There is no ZCode-style fallback guard: Vibe reads servers only
from its own settings (research.md §5).

The facts this design rests on are in `research.md`; every one of them was
read from Vibe 3.2.3's own runtime on 2026-12-08.

### Goals

- Ticking Vibe installs both features the requester asked for, with no
  manual step left but a new session, for the CLI and the Desktop alike.
- A "pass" for Vibe means what it means for the other tools: the command
  Vibe would start answers as mmhmem, and nothing in Vibe's settings stops
  Vibe from using it.
- The same review, backup, journal, rollback and removal as for the other
  six tools, with no new mechanism.
- Nothing of the user's is lost: other servers, the rest of both files,
  file permissions.

### Non-Goals

- A read-routing hook for Vibe (its hook contract is not researched
  against mmhmem's read hook).
- The memory guide skill or the recap command for Vibe.
- Servers a Vibe plugin adds through its own `mcp.json`, or per-project
  `.vibe/config.toml` files.
- Validating mmhmem's element against Vibe's whole `MCPStdio` schema (the
  schema belongs to Vibe and will change; mmhmem writes only the four
  keys Vibe needs to start it).
- Asking Vibe itself whether it sees mmhmem (it has no command for that).

## Boundary Commitments

### This Spec Owns

- The Vibe agent module: detection, the two planned entries, their
  removal and the functional check.
- The Vibe id, label and display position in the registry, and its line
  of the next steps.
- `Target::TomlArrayElement`, `ElementMatcher::MmhmemServer`, and the
  array-element functions of `edit::toml` (`get_element_json`,
  `set_element`, `remove_element`).
- `Registration::from_vibe_toml`, `Env::vibe_home` / `ScanEnv.vibe_home`
  (`VIBE_HOME`), and the Vibe text in the README, the installation guide
  and the manual example under `deploy/examples/`.

### Out of Boundary

- Every other agent's module and behavior; their defaults do not change.
- The plan engine, the install record's schema (a new target kind, schema
  version unchanged: `Target` is internally tagged by `kind` and a record
  without Vibe reads as before), the review screen, the check pipeline,
  the update and removal flows: reused, not redesigned.
- The routing instructions text (`deploy/instructions/mmhmem-routing.md`).
- Vibe's own files other than the two named (`.env`, keyring caches,
  sessions, plugins).
- Marketplace plugin manifests under `plugins/` and `.marketplace/`.

### Allowed Dependencies

- `vibe.rs` may use `Env`, `FileChain`, `AgentProblem`, the record types,
  `edit::toml` (the new element functions), `edit::markdown`, the
  embedded routing instructions and the change summaries, like
  `zcode.rs`.
- `vibe_check.rs` may use `Registration`, `Steps`, `read_registration`
  and the record types, like `zcode_check.rs`.
- Nothing in `setup` starts the `vibe` program except `vibe --version`
  during detection.

### Revalidation Triggers

- A Vibe release that moves `~/.vibe/config.toml` or `~/.vibe/AGENTS.md`,
  renames `mcp_servers`, changes the `MCPStdio` element schema, splits
  the CLI and Desktop homes, or adds a command that lists its servers
  (research.md names the runtime functions to re-check).
- A request for a Vibe read-routing hook, skill or recap command.
- A change to `Agent::default_features` or to how the tools screen picks
  defaults.

## Architecture

### Existing Architecture Analysis

Each agent is one module implementing `Agent`
(`src/setup/agents/mod.rs`): `detect`, `features`, `plan` (whole-file
bytes chained per file through `FileChain`), `check`, `plan_remove` and
`pending_steps`. The registry lists them in `DISPLAY_ORDER`; the flow
(`src/setup/ui/flow.rs`) builds the same list again with the Claude
Desktop profile. Checks share `Steps`, which runs the registration and
handshake steps and then the agent's own steps; a failed check rolls the
agent's files back (`plan_apply.rs`).

ZCode (`zcode.rs`, `zcode_check.rs`) is the recipe this spec extracts:
a settings file edited leaf key by leaf key, a check that reads the
registration back from the file and skips the command step because the
agent has no command for it. Vibe differs in one way: its settings file
is TOML and its servers sit in a shared array of tables, so the element
editor of `edit::toml` is new; Codex's `config.toml` integration already
exercises the TOML half of the pipeline (validate, drift, review).

### Architecture Pattern & Boundary Map

```
tools screen / default selection
   └─ Agent::default_features (Vibe: memory + instructions)
flow.rs registry ──► Registry::builtin ──► vibe::Vibe
                                              │ detect   (folders/files; only `--version` is run)
                                              │ plan     (mcp element, instructions section)
                                              │ check    (vibe_check.rs)
                                              └─ plan_remove
edit::toml element functions (new), edit::markdown, assets::ROUTING_INSTRUCTIONS
Target::TomlArrayElement + ElementMatcher::MmhmemServer (new, record + drift)
plan engine, record, review, rollback                      (unchanged)
```

### Technology Stack

Unchanged: Rust, `toml_edit` (already a dependency for Codex), the
project's own Markdown editor, the existing check pipeline. No new
dependency.

## File Structure Plan

### Directory Structure

New files:

- `src/setup/agents/vibe.rs` — the Vibe agent: paths, detection, the two
  planned entries and removal.
- `src/setup/agents/vibe_check.rs` — the functional check.
- `src/setup/agents/vibe_plan.rs` — the two entries' drafts and the
  planner (as `zcode_plan.rs`).
- `src/setup/agents/vibe_tests.rs` — unit tests of detection, planning,
  re-planning and removal.
- `src/setup/agents/vibe_check_tests.rs` — unit tests of the check and
  the registration reader.
- `src/setup/edit/toml_element.rs` — array-of-tables element edits
  (wired into `edit::toml` as `toml_json.rs` and `toml_keys.rs` are), with
  `toml_element_tests.rs`.
- `tests/setup_cli_vibe.rs` — the setup flow for Vibe on a temporary home
  with the real program.
- `tests/fixtures/setup/agents/vibe/README.md` — what the fixtures are.
- `tests/fixtures/setup/agents/vibe/config-other-servers.toml` — a
  hand-written settings file in the shape Vibe writes, with other servers
  and unrelated settings.
- `tests/fixtures/setup/agents/vibe/agents-md-other-notes.md` — a
  hand-written instruction file with the user's own notes.
- `deploy/examples/vibe-config.toml` — the manual registration example.

### Modified Files

- `src/setup/record_types.rs` — `ElementMatcher::MmhmemServer`.
- `src/setup/record.rs` — `Target::TomlArrayElement`, `AgentId::Vibe`.
- `src/setup/record_drift.rs` — observation of a TOML array element.
- `src/setup/edit/toml.rs` — the element submodule and its re-exports.
- `src/setup/agents/mod.rs` — the module, `DISPLAY_ORDER`, `key`,
  `new_since`, `Registry::builtin`.
- `src/setup/adopt.rs` — `ScanEnv.vibe_home` (`VIBE_HOME`).
- `src/setup/agents/env.rs` — `Env::vibe_home`.
- `src/setup/adopt_plan.rs` — the label "Vibe".
- `src/setup/check_registration.rs` — `Registration::from_vibe_toml`.
- `src/setup/plan.rs`, `src/setup/plan_check.rs`, `src/setup/adopt_scan.rs`
  — the new target kind (its file and its TOML validation).
- `src/setup/ui/text.rs` — `NEXT_VIBE`, `next_step`, `ALL`.
- `src/setup/ui/flow.rs` — the registry the flow builds.
- Tests that list the agents: `registry_tests.rs`, `text_tests.rs`,
  `tests/install_docs.rs`; the menu snapshots under
  `src/setup/ui/snapshots/`.
- `README.md`, `docs/installation.md`.

## System Flows

### Plan for Vibe (install, update and re-run)

1. For each of the two features in menu order: selected, or not.
2. Selected, shared memory: read the settings file (or empty when
   absent). Set `name`, `transport`, `command` and `args` of mmhmem's
   `[[mcp_servers]]` element — the element with `name = "mmhmem"` —
   updating only those keys in place, or appending a new element when
   Vibe has none. When the four values already match and the record
   lists the entry, nothing is planned; when they match and it does not,
   the element is kept and tracked, as OpenCode's planner does.
3. Selected, agent instructions: write the `routing` section into
   `~/.vibe/AGENTS.md`. When the section on disk equals the one wanted
   and the record lists it, nothing is planned.
4. Not selected: the recorded entry of that feature is taken out (the
   element whole, the section alone).
5. The changes go to the review screen and through the unchanged plan
   engine.

### Check for Vibe

1. The registration is read from the settings file's bytes with
   `Registration::from_vibe_toml` and started for the standard steps.
2. While those passed, the config-load step reads `enable_mcp` from the
   same file: `false` fails with "mmhmem is switched off in Vibe".
3. The command step stays skipped and the result carries the note that
   only the settings file was checked.
4. A failed check rolls Vibe's files back, as for every agent.

## Requirements Traceability

| Requirement | Component | Tests |
|---|---|---|
| 1.1, 1.2, 1.3 | `vibe.rs` `mcp_change` | `vibe_tests.rs` (missing file, golden file, byte-identical round trip) |
| 1.4 | `vibe.rs` constants and values; `edit::toml` element functions | `vibe_tests.rs` (exact element); `toml_element_tests.rs`; `tests/install_docs.rs` (example) |
| 1.5 | `Draft.hide_diff` | `vibe_tests.rs` (hidden diff); `tests/setup_cli_vibe.rs` |
| 1.6 | `owner_only: false` on the change (plan engine keeps the mode) | `vibe_tests.rs` (mode kept) |
| 2.1, 2.2, 2.3 | `vibe.rs` `instructions_change`, `edit::markdown` | `vibe_tests.rs` |
| 2.4 | `Vibe::default_features` | `vibe_tests.rs`, `tests/setup_cli_vibe.rs` |
| 2.5 | `AgentProblem::Markdown` from `edit::markdown` | `vibe_tests.rs` |
| 3.1, 3.2, 3.3 | `vibe.rs` `detect` | `vibe_tests.rs` (only `--version` reaches the runner) |
| 4.1 | `check_registration.rs`, `vibe_check.rs` | `vibe_check_tests.rs`, `tests/setup_cli_vibe.rs` |
| 4.2 | `vibe_check.rs` `mcp_switch`; `from_vibe_toml` (`disabled`) | `vibe_check_tests.rs` |
| 4.3 | `vibe_check.rs` note `NO_CLI` | `vibe_check_tests.rs`, `tests/setup_cli_vibe.rs` |
| 4.4 | unchanged rollback (`flow_apply.rs`) | `tests/setup_cli_vibe.rs` |
| 5.1, 5.2, 5.3 | `vibe_plan.rs` `Planner::remove`, `edit::toml::remove_element` | `vibe_tests.rs`; `tests/setup_cli_vibe.rs` |
| 5.4 | `section_left` and the record's `created_file` | `vibe_tests.rs` |
| 5.5 | `same && recorded` checks | `vibe_tests.rs` (re-plan), `tests/setup_cli_vibe.rs` |
| 5.6 | `Target::TomlArrayElement` with `managed_keys` | `record_drift` tests in `vibe_tests.rs` |
| 6.1, 6.4 | `README.md`, `docs/installation.md`, `deploy/examples/vibe-config.toml` | `tests/install_docs.rs` |
| 6.2 | `text.rs` `NEXT_VIBE`; no `pending_steps` | `text_tests.rs`, `tests/setup_cli_vibe.rs` |
| 6.3 | `research.md` of this spec | review |
| 7.1–7.3 | `AgentId::new_since` (Vibe since v1.3.0) | `registry_tests.rs`, `tests/setup_cli_vibe.rs` |

## Components and Interfaces

### setup/edit (the element editor, `toml_element.rs`)

- `get_element_json(input, array, name) -> Result<Option<Json>, TomlEditError>`:
  the element of the array at `array` (e.g. `["mcp_servers"]`) whose `name`
  key is `name`, as JSON by the module rule of `toml_json.rs`; `None` when
  the array or the element is absent. Works for `[[…]]` blocks and inline
  arrays alike (read-only).
- `set_element(input, array, name, entry: &ElementEntry) -> Result<String, TomlEditError>`:
  sets the managed keys of mmhmem's element — `name` (a string), and the
  `ElementEntry`'s `transport`, `command` (a list of strings) and `args`.
  An existing element is updated in place: each key keeps its surrounding
  whitespace and inline comment, missing keys are appended to it, and
  every other key of the element, every other element and every byte
  outside them stays unchanged. Without mmhmem's element a new
  `[[<array>]]` element is appended at the end of the document (after a
  blank line, as `set_table` appends). Without the array the array is
  created. An inline array (`mcp_servers = [...]`) or a same-named table
  is `UnsupportedLayout`, as for Codex. Setting identical values returns
  the input unchanged; the result is re-parsed and mixed line endings are
  refused.
- `remove_element(input, array, name) -> Result<String, TomlEditError>`:
  takes mmhmem's element whole (its header and key/value lines), with the
  blank-line tidying of `delete_region`. Absent: input unchanged.

### setup/record

- `Target::TomlArrayElement { file, key: Vec<KeySegment>, matcher: ElementMatcher, managed_keys: Option<Vec<KeySegment>> }`:
  mmhmem's element of the shared array at `key` (e.g. `["mcp_servers"]`),
  found by `matcher`, hashed cut to `managed_keys` (as for
  `Target::JsonEntry`).
- `ElementMatcher::MmhmemServer`: the array element whose `name` key is
  the string `mmhmem`. Serialized as `mmhmem_server`.
- `AgentId::Vibe`, key `vibe`, last in `DISPLAY_ORDER` (after ZCode), so
  no existing record changes meaning.

### setup/agents

#### Vibe agent (`vibe.rs`)

- `pub struct Vibe { pub binary: PathBuf }`, `Vibe::new(binary)`.
- Paths: `Vibe::config_file(env)` is `<vibe home>/config.toml`,
  `Vibe::instructions_file(env)` is `<vibe home>/AGENTS.md`, where the
  vibe home is `Env::vibe_home` (`VIBE_HOME`, or `~/.vibe`).
- Constants: `PROGRAM = "vibe"`, the version argument `--version`, the
  folder mark `logs`, the file marks `vibehistory`, `config.toml`,
  `trusted_folders.toml` and `AGENTS.md`, the array `mcp_servers`, the
  managed keys `name`, `transport`, `command`, `args`, the entry values
  `mmhmem`, `stdio`, `[<binary>]`, `["stdio"]`.
- `features()` → `[Feature::Mcp, Feature::Instructions]`;
  `default_features()` → the same two.
- `detect`: found when `vibe` is on the `PATH` (its version is asked with
  `--version`, the only invocation; the printed `vibe <version>` prefix is
  stripped) or any of Vibe's own marks exists. Not found: "Vibe is not
  installed".
- `plan(env, want, rec)`: the flow above, through the same `Planner` as
  ZCode's (`vibe_plan.rs`): `put` adds one change unless the record
  already holds an identical entry, and turns an identical but unrecorded
  entry into "keep and track"; `remove` takes one recorded entry out.
- The server change has `hide_diff: true` (the file can hold other
  servers' secrets) and `owner_only: false` (an existing file keeps its
  permissions; a new one gets the engine's default).
- `plan_remove`: every recorded entry out; the element goes whole
  (`remove_element`, Requirement 5.3), the section with `section_left`.
  A file that no longer parses is left alone and stays in the record for
  the drift report. The instruction file is deleted when setup created
  it and nothing is left in it; the settings file is Vibe's own file and
  stays even when emptied (as for the other agents).
- `pending_steps`: none.

#### Vibe check (`vibe_check.rs`)

- `check(env, rec) -> CheckReport`: `Steps::start` with the registration
  from `Registration::from_vibe_toml(bytes, "mmhmem")`; then, while no
  step failed, the config-load step from `mcp_switch(file)` and the note
  `NO_CLI`. Notes are prefixed `● Vibe — ` only when the check did not
  fail, as in `zcode_check.rs`.
- `mcp_switch(file) -> StepResult`: `Pass` unless the settings file says
  `enable_mcp = false`, which is `Fail(AgentFailure::Disabled)`.

#### Registration (`check_registration.rs`)

- `Registration::from_vibe_toml(bytes, name)`: mmhmem's element of
  `mcp_servers` as JSON; `transport` absent is `BadField("transport")`
  (Vibe cannot load the element without it), anything but `"stdio"` is
  `NotLocal`; `disabled: true` is `Disabled`; `command` a non-empty
  string names the program (Vibe splits a string command like a shell
  line; mmhmem never writes one) and a list names the program first with
  the rest prepended to `args`; `args`, `env` and `cwd` as in the Codex
  reader.

### setup/ui

#### Text (`text.rs`)

- `NEXT_VIBE = "Vibe: start a new session."`, returned by `next_step` and
  listed in `ALL`.

## Data Models

### Install record (`install.json`) for Vibe after an install

```json
"vibe": {
  "features": {"mcp": true, "instructions": true},
  "managed": [
    {
      "kind": "toml_array_element",
      "file": "<home>/.vibe/config.toml",
      "key": ["mcp_servers"],
      "matcher": "mmhmem_server",
      "managed_keys": ["name", "transport", "command", "args"],
      "sha256": "…", "backup": "backups/<time>/…", "missing_parents": 1,
      "created_file": true, "state": "done"
    },
    {
      "kind": "markdown_section",
      "file": "<home>/.vibe/AGENTS.md",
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

`missing_parents` counts the array mmhmem created (1 when the settings
file had no `mcp_servers` array). The schema stays version 1: a record
without `vibe` reads as before.

## Error Handling

### Error Strategy

| Situation | Behavior |
|---|---|
| Settings file missing | created with only the mmhmem element |
| Settings file not valid TOML | `AgentProblem::Toml` naming the file; Vibe is skipped, nothing written |
| `mcp_servers` an inline array or a table | `AgentProblem::Toml` (`UnsupportedLayout`) naming the file; skipped |
| Instruction file not UTF-8 | `AgentProblem::Unreadable` (invalid data); skipped |
| Section markers repeated or not closed | `AgentProblem::Markdown`; skipped |
| `enable_mcp` is `false` (check) | the check fails with `Disabled`; files restored |
| Element `disabled: true` (check) | registration is `Disabled`; the check fails; files restored |
| Element `transport` not `stdio` (check) | `NotLocal`; the check fails; files restored |
| A recorded file that no longer parses at removal | left alone; its entry stays for the drift report |

Failures hold paths, key names and counts only; no file text reaches a
message, a `Display` or a `Debug`.

### Monitoring

Nothing new. The check's stored details show `agent_command` as skipped
for Vibe, which is the expected shape.

## Testing Strategy

### Unit Tests

- `toml_element_tests.rs`: set into a missing file, a file without the
  array, an array with other elements (byte-identical round trip, LF and
  CRLF), an existing mmhmem element updated in place (decor kept, user
  keys kept), identical values a no-op, an inline array refused, a
  non-string `name` element skipped over, duplicate mmhmem elements
  (first updated; both hashed as drift duplicates), removal of the
  element whole with blank-line tidying, `get_element_json` over blocks
  and inline arrays.
- `vibe_tests.rs`: detection for each mark, for the program with its
  `--version` call, and for none; the file paths (with and without
  `VIBE_HOME`); a missing settings file created with exactly mmhmem's
  element; a golden settings file (other servers, unrelated settings,
  comments, LF and CRLF): add then remove is byte-identical; a moved
  program updates the element; an exact but unrecorded element is kept
  and tracked; a de-selected feature loses only its own entry;
  re-planning an unchanged recorded install plans nothing and drift sees
  user keys inside the element as unchanged; the hidden diff; the
  instruction file (new, existing notes, no final newline, ambiguous
  markers); `default_features`.
- `vibe_check_tests.rs`: pass with the note and `agent_command` skipped;
  `enable_mcp: false` fails with `Disabled`; `disabled: true` fails at
  the registration step; `transport: "streamable-http"` is not local;
  `from_vibe_toml` reads a string and a list `command`, `args`, `env` and
  `cwd`; a failed probe carries no note.

### Integration Tests

- `tests/setup_cli_vibe.rs`: the flow without a terminal on a temporary
  home with the real program — first install (both files, the record, the
  passing check, the next step), the re-run with nothing to change, the
  switched-off failure (files restored), the install over the golden
  files and the removal through the menu's calls, and the two
  update-offer paths (Requirement 7).
- `tests/install_docs.rs`: the README and the guide carry the Vibe step
  naming both files and both apps; the example is valid TOML and uses
  only the element keys.
- `registry_tests.rs`, `text_tests.rs`: Vibe is listed; the
  update-offer release facts.
- Menu snapshots: one more line for Vibe on the home and tools screens.

### Update

`AgentId::new_since`: Vibe since v1.3.0, alongside ZCode since v1.2.2.
Every run that follows an update plans the recorded choices plus every
tool that is installed, absent from the record and first offered by a
release later than the one updated from, with its default features, as a
reviewed change (the mechanism of the zcode fixes, unchanged).

### E2E

Extended. `scripts/e2e-scenarios.ps1` has a `vibe` phase
(`Invoke-VibePhase`), run by `installer-e2e.yml` after ZCode's on every
runner and shell: a fresh home plus `~/.vibe/logs` (no fake program:
detection must not depend on one), the one-liner without a terminal,
then `Get-VibeFailures` checks both files, the record entry, each check
step (five pass; `agent_command` and `hook_sample` stay skipped) and the
result lines; `assert-installed -Run vibe` follows. The same assertions
have offline cases in `scripts/test-e2e-harness.ps1`.
