# Research: vibe-read-hook

The two features this spec adds to Vibe. Sources: Vibe 3.2.3 (the
installed Python package on this machine, its own skill text — the
`vibe` and `vibe-cli` skills — read as text; confirmed 2026-12-11), the
mmhmem code that already speaks the four other hook contracts
(`src/hook/`, `src/setup/check_hook.rs`), and the Vibe setup
integration this extends (`vibe-native-setup`, `src/setup/agents/vibe*.rs`).

## §1 Vibe's hook system (the container)

- Vibe runs user hooks from `hooks.toml` files, separate from
  `config.toml`: the user file `~/.vibe/hooks.toml`, loaded second, and
  a trusted project's `.vibe/hooks.toml`, loaded first. Both Vibe apps
  (the CLI and Vibe Desktop, which share `VIBE_HOME`) load the user
  file; setup installs there, as it does for every other global
  integration.
- A hook is one element of the top-level `[[hooks]]` array of tables:
  `name` (unique within the file), `type` (for mmhmem:
  `pre_tool`), `match`, `command`, `timeout` (seconds, `60.0` the
  default), optional `description`, and `strict`. A duplicate `name`
  across the two files is a config issue (the project entry wins); a
  hook with a missing or invalid field is skipped alone; invalid TOML
  skips every hook of the file. mmhmem therefore owns one whole named
  element — `mmhmem-read-routing` — and must keep it valid, like every
  other element it owns.
- Hooks bind when a session starts: after an install the user starts a
  new session (the CLI's `/clear` starts one); there is no
  reload-on-the-fly for hooks.
- `match` selects tool names: an exact name, an fnmatch glob, or a
  regex full match with the `re:` prefix (case-insensitive). The
  payload's `tool_name` is the qualified name (`file_system.read_file`,
  `file_system.bash`, `process_start`), and Vibe's own guidance for
  shell guards is `re:bash|process_start`. The shell tool is
  `git_bash` or `powershell` on native Windows (Git Bash preferred,
  PowerShell when it is missing), `bash` on POSIX, and background
  commands go through `process_start`. MCP tools are named
  `mcp_<server>.<tool>` (`mcp_mmhmem.smart_read`); the matcher is the
  first gate — a call the matcher does not select never reaches the
  hook, so `smart_read` itself is never denied. mmhmem's matcher,
  covering the read tool and the shell tools but no MCP tool:
  `re:^(file_system\.)?(read_file|bash|git_bash|powershell|process_start)$`.
- The `pre_tool` payload on stdin is one JSON object:
  `hook_event_name` (`"pre_tool"`), `session_id`, `cwd`, `tool_name`,
  `tool_call_id`, `tool_input` (the tool's arguments, e.g.
  `{"file_path": "a.txt", "offset": 3, "limit": 5}` for `read_file`,
  `{"command": "cat a.txt"}` for `bash`/`process_start`).
- The answer is the exit code plus stdout; stderr is never parsed:
  - exit 0, empty stdout: pass, the call proceeds;
  - exit 0, a structured response `{"decision": "deny", "reason": "…"}`:
    the call is denied, the reason becomes the tool error the model
    sees (`decision: "allow"` is the default and needs no output);
  - non-zero exit, timeout, spawn failure, or unparseable stdout: the
    failure path, fail open — a UI warning, and the call proceeds.
- `strict = true` escalates any failure to a deny. mmhmem must NOT set
  it: like Claude Code, Codex and OpenCode, a broken or missing hook
  must let reads through (read-routing-hooks Req 3.1). Vibe needs no
  pass answer to stay alive (unlike Antigravity, which blocks on empty
  stdout), so its fail-open output is the empty string.

## §2 The command Vibe runs (the shell forms)

A hook `command` is a shell line run in the session's working
directory: `/bin/sh` on macOS and Linux; on native Windows the same
shell the `bash` tool uses — Git Bash when Vibe can resolve a usable
`bash.exe` (from `PATH`, Git for Windows, or standard Git install
locations), otherwise PowerShell (`pwsh.exe`, then `powershell.exe`).

- POSIX: a single-quoted path with `'\''` quoting, or a bare path of
  plain characters — exactly the form `record_shell.rs`
  (`codex_command`) already writes for Codex on POSIX.
- PowerShell: a quoted first word needs the call operator, and
  PowerShell single-quote doubling: `& 'C:\…\mmhmem.exe' hook vibe` —
  exactly the form `record_shell.rs` writes for Codex on Windows.
- The two forms are not interchangeable: `&` is a syntax error in sh,
  and a bare Windows path in bash loses its backslashes. mmhmem
  therefore writes the POSIX form on macOS and Linux, and on Windows
  the POSIX form when a `bash.exe` is resolvable the way Vibe resolves
  it (`PATH`, then the Git for Windows locations), else the
  PowerShell form. A resolution that disagrees with Vibe's own fails
  open (Vibe warns, the read proceeds), the same way a broken hook
  does.
- A path with a control character, or that is not Unicode, cannot go
  into either form safely (`record_shell.rs`); the hook element is
  then left out with a problem that says so, as Antigravity leaves its
  hook out when its command cannot be written. A path with spaces is
  fine in both forms (unlike Antigravity, which passes quotes
  literally).

## §3 What Vibe's read and shell tools send

- `read_file`: `tool_input` = `file_path` (absolute), and, when the
  read is ranged, `offset` and `limit`. **`offset` is zero-indexed**
  (unlike Claude Code's `Read`, where the offset is the first line
  number): `offset: 3` means the file from its fourth line. mmhmem's
  `LineRange` is 1-based, so the adapter maps `offset` to
  `max(offset + 1, 1)`; `limit` keeps its meaning (a positive count;
  absent or zero reads to the end — `LineRange::from_offset_limit`).
- `bash` (and `git_bash`/`powershell` on Windows), `process_start`
  (background commands): `tool_input` = `command` as a string (a list
  form is not a read mmhmem can analyse; it passes). The shell
  recogniser `src/hook/shell.rs` (`recognise`) already parses
  whole-file and partial readers (`cat`, `sed -n`, `tail`, `type`,
  `Get-Content`, …) for Claude Code's `Bash`/`PowerShell` and Codex's
  shell; Vibe's commands are the same shell lines.
- `session_id` is a string (the session's id), `cwd` the session's
  working directory; both feed the hook's state and audit records as
  for the other harnesses.

## §4 The Vibe skill

Vibe loads skills from `~/.vibe/skills/<name>/SKILL.md` (user global,
one folder per skill, YAML frontmatter with `name` and
`description`). The `unified-memory` skill mmhmem already embeds
(`src/setup/assets.rs`, `deploy/skills/unified-memory/SKILL.md`) and
installs for Claude Code, Claude Desktop, Codex and OpenCode is in
that format; Vibe needs the same file at
`~/.vibe/skills/unified-memory/SKILL.md`. A skill the model loads on
demand is advisory (like the AGENTS.md routing section), so it
complements the hook rather than replacing anything; the check does
not sample it (as it does not for the other agents either).

## §5 What the existing pieces give us (mmhmem side)

- The hook program (`mmhmem hook <harness>`, `src/cli/hook.rs`) is
  harness-pluggable: `Harness` (parse/render/fail-open per harness)
  in `src/hook/adapters.rs`; adding a variant is the documented
  extension point. The decision core (`decide`, repeat window,
  security paths, audit) is shared and untouched.
- The check's hook sample (`src/setup/check_hook.rs`) runs the binary
  with a harness-shaped event; adding the Vibe event and answer
  classification is a match arm, and the sample's line count stays far
  above the threshold. Without a worker model `Steps::hook` skips the
  sample and notes that the hook stays inactive (Vibe, like Claude
  Code, Codex and OpenCode, does not need `hook_always`: it fails
  open, so an unanswered hook blocks nothing).
- `Target::TomlArrayElement` and the array-element editor
  (`src/setup/edit/toml_element.rs`) are already proven on Vibe's
  `[[mcp_servers]]`; the hook element in `~/.vibe/hooks.toml` is the
  same shape with a different key and entry (`name`, `type`, `match`,
  `command`, `timeout`). The editor's element functions key on the
  element's `name` value, so they are reusable; only the typed entry
  setter is new.
- `Feature::ReadHook` and `Feature::Skill`, the review text (`What`),
  the record, drift, the per-feature removal and the tools screen all
  exist; the Vibe agent module grows the two features the way
  Claude Code's has all five.
- The Vibe default rule stays as its spec set it (Requirement 2.4:
  what the user ticks Vibe for is on by default); with two more
  features, ticking Vibe switches on all four. Recorded installs keep
  what they chose: an update offers Vibe whole only to installs from
  before v1.3.0 (the release that first has Vibe), so an existing
  Vibe install gets the hook and the skill by running setup's
  *change* flow and ticking them — the same rule as any feature the
  other agents gained after their first release.

## §6 Not researched / not used

- A recap command and Vibe's plugin format stay out of scope (the
  request was the hook and the skill; the plugin bundle under
  `plugins/` is its own spec).
- `session_start` hooks, `post_tool` rewriting, hook `description`
  text: not needed; the element stays minimal, as for the other
  agents.
- Vibe's exact `bash.exe` candidate list on Windows is reduced to
  `PATH` plus the Git for Windows folders in this implementation;
  a disagreement fails open (§2).
