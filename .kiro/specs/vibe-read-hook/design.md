# Design Document: vibe-read-hook

The requirements in their setting: `reliable-installers` (the safe-write
foundation, the record, the plan engine, review, update, removal),
`read-routing-hooks` (the hook program and its decision core),
`shunt-cache-efficiency` (the redirect wording), `antigravity-native-setup`
(the recipe for a hook on an agent that had none) and
`vibe-native-setup` (the Vibe agent this extends). Nothing here changes
those; everything here is the same shapes one more time.

## §1 The Vibe adapter (`src/hook/adapters.rs`, `src/hook/vibe.rs`)

One more `Harness` variant, wired at the three documented points:
`parse`, `render`, `fail_open_output` (`adapters.rs`); the enum grows
`Vibe` with `name() == "vibe"` (the `hook vibe` argument, the state
key, the audit `harness`) and `agent_harness() == "vibe"` (the
`smart_read` call the redirect names; every harness hardcodes its own,
as `opencode` and `antigravity` do). The CLI maps the argument
(`src/cli/hook.rs` `parse_harness`: `"vibe" => Some(Harness::Vibe)`);
everything else of `run_hook` (fail open, one line of stderr, the
panic hook, exit 0) is shared.

`src/hook/vibe.rs`, modelled on `opencode.rs` (Vibe's protocol is the
OpenCode tool's protocol: a JSON deny object, an empty-string pass):

- **Parse** (`pre_tool`): `tool_name`, `tool_input`, `cwd`,
  `session_id` from the one JSON object; an empty `cwd` is not a read.
  The tool name is accepted short (`read_file`) or qualified
  (`file_system.read_file`): strip one `file_system.` prefix when
  present; a name with any other prefix — an MCP tool
  `mcp_<server>.<tool>` — is never a read (Req 1.4), so `smart_read`
  itself can never be denied even if a hand-written matcher widens.
  - `read_file`: `file_path` (joined on `cwd` when relative, like
    Claude Code's), `offset` **zero-indexed** (research.md §3): the
    1-based `LineRange` start is `offset + 1` (`0` and absent both
    start at 1); `limit` as the count through
    `LineRange::from_offset_limit`. Only non-negative integers count;
    another type is not a read, as for the other adapters.
  - `bash`, `git_bash`, `powershell`, `process_start`: `command` as a
    string through the shared shell recogniser
    (`shell::recognise`), exactly as Claude Code's `Bash` and Codex
    are judged; a `command` that is not a string (a list) is not a
    read.
  - `command` (the compact rewrite of `compact.rs`) stays `None`:
    command compaction is Claude Code's opt-in only.
- **Render**: a redirect prints
  `{"decision":"deny","reason":…}` (exit 0), the same reason sentence
  the OpenCode adapter prints with its own names: `smart_read` with
  `project`, `agent_harness "vibe"` and `file_path` first, then the
  ranged fallback naming Vibe's own `read_file` with `offset` and
  `limit` under the threshold, then the `smart_read` slice, then the
  repeat window (`shunt-cache-efficiency` Req 3.4/3.6 word order,
  `adapters::assert_redirect_text` asserts it in the tests). A pass,
  the fail-open answer and every error print nothing: Vibe reads empty
  stdout as "proceed" (Req 1.5, 1.6), so `fail_open_output` is the
  empty string like Claude Code's, Codex's and OpenCode's.

Non-ASCII: Vibe pipes the hook's stdout to its own JSON parser, not
through a re-encoding shell, so the adapter prints plain JSON (no
`ascii_json`); the reason stays ASCII anyway because the path is
printed with `to_string_lossy` of a lossless byte path.

## §2 The hook element (`src/setup/agents/vibe_hook.rs`)

mmhmem owns one whole named element of the top-level `[[hooks]]` array
of `~/.vibe/hooks.toml` (`Env::vibe_home` + `hooks.toml`, so
`VIBE_HOME` moves it with everything else):

```toml
[[hooks]]
name = "mmhmem-read-routing"
type = "pre_tool"
match = "re:^(file_system\\.)?(read_file|bash|git_bash|powershell|process_start)$"
command = "<the binary> hook vibe"   # quoted per §3
timeout = 10.0
```

- **Managed keys**: `name`, `type`, `match`, `command`, `timeout` —
  the five mmhmem writes; a key the user adds inside the element
  (a `description`, say) is not drift, exactly as a key inside the
  server element is not. No `strict` is ever written (a strict hook
  would deny reads on failure; Req 2.1).
- **The matcher** selects Vibe's own read and shell tools, short or
  qualified, and no `mcp_*` tool (research.md §1). Vibe's matcher
  syntax is a regex full match with the `re:` prefix; in TOML the
  backslash of `\.` is escaped, hence the double backslash above.
- **Target**: `Target::TomlArrayElement { file, key: ["hooks"],
  matcher: ElementMatcher::MmhmemReadHook, managed_keys }` — the same
  target kind as the server element, one more matcher rule: the
  element whose `name` key is `mmhmem-read-routing`. Drift, the
  duplicates hash and the per-feature removal come with the target
  kind (`record_drift.rs` `observe_toml_element`); the plan engine and
  plan check already validate TOML element targets.
- **The editor** (`src/setup/edit/toml_element.rs`): the element
  functions key on the element's `name` value, so
  `elements_json`, `get_element_json`, `missing_parents` and
  `remove_element` are reused as they are. The typed setter is
  extended: `set_element` keeps its `ElementEntry` (the server
  element's four keys), and a new `HookEntry` (`name`, `type`,
  `match`, `command`, `timeout: f64`) is set by a `set_hook_element`
  that shares the in-place/append machinery — `append_element`
  takes the value-setter as a parameter, so one append path serves
  both entries and the byte-identical guarantees stay proven by one
  module. `timeout` is written as the float Vibe's own examples use.
- **Removal**: the element goes whole (`remove_element` by name), as
  `vibe mcp remove` takes a server: Vibe skips a hook element with a
  missing field, so a shell of the element would break every hook of
  the file (Req 2.5). The file itself is never deleted (other hooks,
  comments and the user's formatting stay).

### §3 The command (the shell forms)

The command is one shell line (research.md §2): the POSIX form on
macOS and Linux; on Windows the POSIX form when a Git Bash `bash.exe`
is resolvable the way Vibe resolves one — `bash.exe` on `PATH`, then
`C:\Program Files\Git\bin\bash.exe`, then
`C:\Program Files (x86)\Git\bin\bash.exe` — else the PowerShell
call-operator form. The forms are those of `record_shell.rs`:
`'<path>' hook vibe` (or a bare plain-character path) POSIX;
`& '<path>' hook vibe` PowerShell (single-quote doubling included).
A path with a control character, or not Unicode text, has no safe
form in either shell: `Vibe::feature_problems` returns one problem
(`AgentProblem::UnsafeBinaryPath`, the Codex variant reused — its text
already says "turn the read hook off", and the reviewer note is that
its Display names Codex; a Vibe-specific variant would duplicate the
cause) and the plan leaves only the read hook out (Req 2.4), the way
Antigravity's hook is left out when its command cannot be written. A
recorded hook whose command cannot be written is taken out by the
plan, as Antigravity's is (Req 3.4).

The review shows the hooks file's diff (no secrets there, unlike
`config.toml`, whose diff stays hidden); the file keeps its
permissions (`owner_only: false`).

## §4 The skill (`vibe_plan.rs`)

The skill is an owned whole file, as for Claude Code and Claude
Desktop: `~/.vibe/skills/unified-memory/SKILL.md`, the bytes of the
embedded `UNIFIED_MEMORY_SKILL` asset (`src/setup/assets.rs`), with
the folder created on write and pruned empty folders left alone
(`missing_parents: None`, matching Claude Code's skill entry). The
target is `Target::File`; the record's `feature_of` maps it to
`Feature::Skill` by its `SKILL.md` file name, as Claude Code's does.
Re-running with the same file plans nothing (the "keep and track" of
`Planner::put`); the user's own skills are never touched.

## §5 The agent (`src/setup/agents/vibe.rs`, `vibe_plan.rs`)

- **Features**: `FEATURES` grows to
  `[Mcp, Skill, Instructions, ReadHook]` in the menu order of the
  other agents (Claude Code, OpenCode). The defaults stay what
  `vibe-native-setup` Requirement 2.4 set — what Vibe has, on by
  default — so `default_features` keeps returning `FEATURES.to_vec()`
  and ticking Vibe switches on all four (Req 6.1). Recorded installs
  keep their recorded choices; the update offer stays keyed to
  `AgentId::Vibe = v1.3.0`, so only pre-Vibe installs are offered the
  agent whole (Req 6.2).
- **`plan`**: the per-feature loop stays; the `Feature` match grows a
  `ReadHook` arm (`vibe_hook::hook_change`) and a `Skill` arm
  (`skill_change`), the unselected loop removes the deselected
  features' recorded entries through the same `Planner::remove`, and
  `feature_problems` reports the unquotable path (§3).
- **`feature_of`**: today every `TomlArrayElement` is Mcp; with two
  array elements it decides by the file — `hooks.toml` is the read
  hook, `config.toml` the server — with `SKILL.md` mapping to the
  skill and the Markdown section to the instructions, as for the other
  agents.
- **`check` (`vibe_check.rs`)**: the MCP steps, the `enable_mcp` step
  and the "no listing command" note stay. After them: when the read
  hook is selected and recorded (`Steps::hook`,
  `check_agent::hook_selected` plus a recorded-look for the hooks
  target), the sample runs with a worker model and is skipped without
  one — Vibe fails open, so a dead hook blocks nothing and needs no
  `hook_always` (Req 5.2) — and a selected hook that setup left out is
  named in the notes instead of sampled (Req 5.3), as Antigravity's
  is. The sample (`src/setup/check_hook.rs`): the Vibe event is the
  documented `pre_tool` shape with `tool_name
  "file_system.read_file"` and the sample file in `tool_input`; the
  answer classification is OpenCode's (`{"decision":"deny"}` with
  `smart_read` in the reason = redirect, empty = pass, anything else
  = other; Vibe has no `pass` decision object), and the
  `HARNESSES` test table grows to five.

## §6 Text, docs, e2e

- **Text** (`ui/text.rs`): no new constants — `What::ReadHook`,
  `What::Guide` and the feature labels exist; Vibe's rows now show
  four features. The next-steps line for Vibe keeps "start a new
  session" (the instruction file already needs it; hooks bind at
  session start, research.md §1).
- **Docs**: `README.md` and `docs/installation.md` replace "Vibe
  offers only these two; the instructions are on by default because
  Vibe has no mmhmem read-routing hook yet" with the four features and
  the hook's one new-session step; `docs/usage.md` names Vibe among
  the hooked harnesses if its line enumerates them;
  `deploy/examples/vibe-config.toml` (the server entry) stays; the
  hook example lives in the documentation text, as Antigravity's does.
  `tests/install_docs.rs` asserts the sentences stay true.
- **Installer e2e** (`scripts/e2e-scenarios.ps1`,
  `test-e2e-harness.ps1`, `.github/workflows/installer-e2e.yml`):
  `Get-VibeFailures` asserts the hooks element (its five keys, the
  matcher string, the command shape for the runner's shell, the 10 s
  timeout), the skill file's bytes, the four recorded features, four
  managed entries (server element, routing section, hook element,
  skill file), the check outcomes (`hook_sample` skipped: the e2e home
  configures no worker model) and the guidance lines; the offline
  harness cases cover each failure message, as the Vibe section does
  today (both quote styles included, the Windows fixtures escaping
  backslashes). `Invoke-VibePhase` seeds the logs folder as today and
  the assertions do the rest; the workflow's comment names the two new
  entries.

## §7 What stays as it is

Detection (the `logs` folder, `--version` only), the server element
and its hidden diff, the instruction section, the `enable_mcp` check,
the "no listing command" note, `VIBE_HOME`, the update offer, the
removal of the first two features, the plan engine, the record schema
(the new matcher is a value of an existing enum), and the whole of the
hook program's decision core.

## §8 Risks

- **Vibe's Git Bash resolution may disagree with ours on Windows**
  (research.md §6): the disagreement fails open — Vibe warns and the
  read proceeds — and the e2e phase asserts the form for the shell the
  runner actually has (Git Bash exists on the Windows runners).
- **A `[[hooks]]` layout that is not array-of-tables** (an inline
  array, a same-named table): `UnsupportedLayout`, the element is left
  alone and the hook feature reports the file, as the server element
  does for `config.toml`.
- **Line caps** (`tests/loc_caps.rs`): `vibe.rs` gains a module
  (`vibe_hook.rs`) rather than lines; the new tests spread over
  `vibe_more_tests.rs`, a new `vibe_hook` test module and the existing
  files' caps are watched.
