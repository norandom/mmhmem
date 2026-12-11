# Requirements Document: vibe-read-hook

## Project Description (Input)

The requester uses Mistral Vibe — the Vibe CLI and Vibe Desktop, which
share one home — with the mmhmem integration `vibe-native-setup` added:
the server entry in `~/.vibe/config.toml` and the routing section in
`~/.vibe/AGENTS.md`. On 2026-12-11 they reported that the Vibe CLI
still ignores mmhmem for full file reads ("the vibe cli seems to
ignore the mmhmem"), the same failure they had seen with Antigravity
before its hook existed, and asked for the two features the first Vibe
spec left out as unasked for: the read-routing hook and the
`unified-memory` skill.

Vibe runs user hooks from `~/.vibe/hooks.toml` (`[[hooks]]` elements,
`pre_tool` events, a fail-open protocol) and loads skills from
`~/.vibe/skills/`. mmhmem's hook program already speaks four such
contracts (Claude Code, Codex, OpenCode, Antigravity); none of the Vibe
facts were recorded in this repository before (see `research.md`).

## Introduction

This specification adds the read-routing hook and the memory skill to
Vibe's integration: a `pre_tool` hook element in Vibe's user hook file
that sends large whole-file reads through `smart_read`, the Vibe
adapter in the mmhmem hook program, the skill file, the check's hook
sample, the per-feature removal, the tools-screen defaults, the
documentation and the installer end-to-end coverage.

## Boundary Context

- **In scope:** the `Harness::Vibe` adapter and the `hook vibe`
  command; mmhmem's named hook element in `~/.vibe/hooks.toml`; the
  command form for the shell Vibe runs hooks with; the skill file in
  `~/.vibe/skills/unified-memory/`; the two features on the tools
  screen, in the plan, the record, drift, the check and the removal;
  the hook sample in the functional check; the guidance text and the
  documentation; the installer end-to-end phase and its offline harness
  cases; tests that prove all of this.
- **Out of scope:** the server entry and the instructions (they exist,
  `vibe-native-setup`); the recap command for Vibe; Vibe's plugin
  format and the bundle under `plugins/`; a Vibe Desktop-specific
  integration (both apps share one home, so both get the same files);
  touching the read-routing decision core, the repeat window or the
  audit of the hook program beyond the new adapter.
- **Adjacent expectations:** the safe-write foundation, install record,
  review screen, update and removal flows of `reliable-installers`, the
  hook contracts of the other four harnesses, and the Vibe integration
  of `vibe-native-setup` keep working unchanged and are reused; the
  project's release pipeline publishes the resulting binary.

## Requirements

### Requirement 1: The hook program speaks Vibe's protocol

**Objective:** As a user whose Vibe calls `mmhmem hook vibe`, I want
the hook to answer with Vibe's own decision protocol, so that Vibe
understands every answer.

#### Acceptance Criteria

1. When mmhmem is started as `hook vibe` with a `pre_tool` event on
   stdin, it shall parse `tool_name` (short or `file_system.`-qualified),
   `tool_input`, `cwd` and `session_id`, ignore every other field, and
   treat anything missing, oversized or malformed as "not a read"
   (pass), as for the other harnesses.
2. When the tool is `read_file`, the adapter shall map `offset` as
   zero-indexed (plus one for the 1-based mmhmem range start) and
   `limit` as the count (`LineRange::from_offset_limit` semantics), so
   a ranged read under the threshold passes.
3. When the tool is `bash`, `git_bash`, `powershell` or
   `process_start`, the adapter shall run the same shell recogniser the
   other harnesses use on `tool_input.command`, so whole-file shell
   reads are judged like native ones and partial readers keep their
   range.
4. No MCP tool name (`mcp_<server>.<tool>`) shall be treated as a
   read, so mmhmem's own `smart_read` is never denied.
5. When the decision is a redirect, the adapter shall print exit 0 and
   one JSON object `{"decision":"deny","reason":…}` whose reason points
   to `smart_read` with the project identity and `agent_harness
   "vibe"`, the ranged fallback and the repeat window, in the wording
   the other harnesses use; any pass, fail-open or error prints
   nothing, which Vibe reads as "proceed".
6. When the hook cannot decide, it shall fail open with empty output
   and exit 0, like Claude Code, Codex and OpenCode.

### Requirement 2: Vibe's read-routing hook is installed in its hook file

**Objective:** As a user who selects Vibe's read hook in setup, I want
Vibe to route large whole-file reads through `smart_read` after setup
finishes, so that I add nothing by hand.

#### Acceptance Criteria

1. When the user selects Vibe with the read hook, setup shall add
   mmhmem's element to the `[[hooks]]` array of `~/.vibe/hooks.toml`,
   named `mmhmem-read-routing`, with `type = "pre_tool"`, a `match`
   that selects Vibe's read and shell tools and no MCP tool, a
   `command` that runs the installed binary as `hook vibe`, and a
   timeout of 10 seconds; it shall set no `strict`.
2. When setup changes that file, it shall change only mmhmem's
   element, keep every other hook, key, comment and the file's
   formatting byte-identical, and create a missing file with only
   mmhmem's element — with the same backup, validation and
   atomic-write guarantees as for the other tools.
3. The `command` shall be quoted for the shell Vibe runs hooks with:
   the POSIX form on macOS and Linux, and on Windows the POSIX form
   when a Git Bash `bash.exe` is resolvable the way Vibe resolves it,
   else the PowerShell call-operator form.
4. If the binary's path cannot be quoted safely (a control character,
   or not Unicode text), then setup shall leave only the read hook out,
   plan Vibe's other features, and say why as a feature problem.
5. The hook element shall stay valid TOML after every install, update
   and removal, because Vibe skips the whole file otherwise.

### Requirement 3: The record and drift cover the two entries

**Objective:** As a user who re-runs setup or updates mmhmem, I want
the record to name exactly what mmhmem manages for Vibe, so that
nothing of mine moves and nothing of mmhmem's is lost.

#### Acceptance Criteria

1. Setup shall record the hook element as a TOML array element
   (`[[hooks]]`, matched by name `mmhmem-read-routing`) with its
   managed keys, and the skill as the whole file
   `~/.vibe/skills/unified-memory/SKILL.md`.
2. The record shall attribute each entry to its feature (hook element →
   read hook, skill file → skill), so switching one feature off takes
   out only that entry, and a removal takes out only what the record
   lists.
3. When drift is observed, a user change inside mmhmem's managed keys
   shall be drift and a key the user adds inside mmhmem's hook element
   shall not, as for the server element.
4. When the record holds a hook entry whose command can no longer be
   written, the plan shall take the element out, as Antigravity's does.

### Requirement 4: The skill is installed where Vibe loads it

**Objective:** As a user who selects Vibe's skill, I want the memory
guide in Vibe's skills folder, so that Vibe can load it on demand.

#### Acceptance Criteria

1. When the user selects Vibe with the skill, setup shall write the
   embedded `unified-memory` `SKILL.md` to
   `~/.vibe/skills/unified-memory/SKILL.md`, creating the folder.
2. When setup runs again and the file is already exactly that one, it
   shall leave it as it is; the user's own skills and folders are never
   touched.

### Requirement 5: The functional check proves the hook

**Objective:** As a user who ran setup with Vibe, I want the result
line to mean Vibe really routes large reads, so that the result list
is trustworthy.

#### Acceptance Criteria

1. When the read hook is selected and recorded, the check shall run
   the hook sample: the binary started as `hook vibe` on Vibe's
   documented `pre_tool` payload for a whole-file read, judged on
   Vibe's protocol (redirect with `smart_read` in the reason, with a
   worker model configured).
2. Without a worker model the sample shall be skipped and the report
   shall say the hook stays inactive, which is never a failure, as for
   Claude Code, Codex and OpenCode.
3. If the read hook is selected but was left out, the check shall say
   so instead of sampling.
4. The check shall not start either Vibe app; the MCP steps and the
   `enable_mcp` switch check stay as they are.

### Requirement 6: The defaults, the text and the documentation

**Objective:** As a user who ticks Vibe on the tools screen, I want
the two new features on by default and the guidance to tell the truth,
so that I know what to expect.

#### Acceptance Criteria

1. When the user ticks Vibe on the tools screen, the read hook and
   the skill shall be switched on by default, with shared memory, the
   instructions and the two new features offered with the same labels
   as the other agents.
2. An install recorded before this release shall keep its recorded
   choices; the hook and skill arrive through the change flow (the
   tools screen pre-ticks the recorded choices, the user ticks the
   new features), and an update offers Vibe whole only to installs
   from before v1.3.0.
3. The next-steps guidance for Vibe shall say to start a new session
   (hooks bind when a session starts), and the documentation shall
   describe the hook, the skill and the defaults truthfully; the
   existing truth tests keep them so.
4. The installer end-to-end phase and its offline harness cases shall
   assert the two new entries, the four recorded features, the check
   outcomes and the guidance lines for Vibe.
