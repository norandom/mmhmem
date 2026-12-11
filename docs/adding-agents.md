# Adding a new agent

mmhmem supports a coding agent (a CLI, an IDE or a desktop app) when
`mmhmem setup` can find it, configure it and prove the configuration works.
This page is the recipe, extracted from the two most recent additions —
[ZCode](../.kiro/specs/zcode-native-setup/) and
[Vibe](../.kiro/specs/vibe-native-setup/) — and it is what a new agent
integration is measured against.

## What "supported" means

An agent is supported when setup can do all of this for it:

1. **Detect it** — from its own folders or files in the user's home, or its
   program on `PATH` — without starting anything that would open a window.
2. **Register the shared memory** — mmhmem's server entry in the settings
   file the agent itself loads, edited leaf key by leaf key so nothing of
   the user's moves.
3. **Tell it how to use the memory** — the delimited `routing` section in
   the agent's instructions file, and, where the agent has a hook or plugin
   contract, a read-routing hook that sends large file reads through
   `smart_read`.
4. **Check it** — read the registration back from the agent's own file,
   start exactly that command, and prove the handshake, the tool list and
   the read-only `status` call.
5. **Offer it to existing installs** — the update from an earlier release
   lists the new agent with its default features, as a reviewed change.
6. **Remove it cleanly** — take out only what the record says mmhmem added,
   leaving the user's bytes identical.

## The workflow

Adding an agent is spec work (see `AGENTS.md`): one spec under
`.kiro/specs/<agent>-native-setup/` with `research.md`, `requirements.md`,
`design.md`, `tasks.md` and `spec.json`, written before the code and
finished with `validation.md`. The three phase approvals stay with the
owner; a fast-track in one run happens only at the owner's ask, as it did
for ZCode and Vibe.

The implementation order that has worked twice:

1. `research.md` — the facts, from the agent's own runtime read as text,
   never from a forum: its home folder and the environment variable that
   moves it; the settings file it loads servers from and the exact shape
   of an entry (a strict schema, or unknown keys ignored); whether a
   string command is split like a shell line; where its instructions live;
   whether it has a command that lists servers; what a global or per-entry
   off switch looks like; what a hook would take; which of these can be
   confirmed and against which version.
2. Record support — a new `Target` kind when the entry's shape is new
   (`record.rs`), its drift observation (`record_drift.rs`), and an
   `ElementMatcher` when the entry sits in a shared array.
3. Editor support — a new module under `src/setup/edit/` when the format
   is new, with the standing guarantees: everything outside mmhmem's own
   entry stays byte-identical, every result is re-parsed, and errors carry
   positions, never file contents.
4. The registry — `AgentId` (key, label, last in `DISPLAY_ORDER`,
   `new_since` naming the release that first offers the tool), the
   home-override in `ScanEnv` if the agent has one, and the agent module
   (`<agent>.rs`, `<agent>_plan.rs`, `<agent>_check.rs`) in
   `Registry::builtin` and the registry the flow builds.
5. The text and the guidance — the `NEXT_*` constant in `ui/text.rs`, the
   README and `docs/installation.md` steps, the manual example under
   `deploy/examples/`, and the `tests/install_docs.rs` assertions that
   keep them true.
6. The tests — unit tests beside the module, the setup-flow integration
   test `tests/setup_cli_<agent>.rs` with fixtures under
   `tests/fixtures/setup/agents/<agent>/`, and the one-line-per-screen
   menu snapshots.
7. The installer end-to-end — a phase in `scripts/e2e-scenarios.ps1`
   (`Get-<Agent>Failures` and `Invoke-<Agent>Phase`), offline cases for
   its assertions in `scripts/test-e2e-harness.ps1`, the phase in
   `scripts/e2e-run.ps1`, and the steps in
   `.github/workflows/installer-e2e.yml`. These are PowerShell and run in
   CI, not on a Linux dev box.

## The rules every agent follows

- **One module per agent** under `src/setup/agents/`, implementing the
  `Agent` trait from `mod.rs`: `detect`, `features`, `plan`, `check`,
  `plan_remove`, `pending_steps`.
- **Whole-file bytes, chained per file.** Plans read the file as the
  previous change left it (`FileChain`) and write whole files; mmhmem
  edits only its own leaf keys and never rewrites a user-visible object
  or array. `missing_parents` is recorded before a set, so a removal
  prunes only what this install created.
- **Secrets stay hidden.** A settings file that can hold other servers'
  tokens has `hide_diff: true`; its permissions are kept (`owner_only:
  false`); no error, summary or log line contains file contents.
- **The record names the entry, not the text.** A `Target` kind with
  `managed_keys` covers each entry, so keys the user adds inside mmhmem's
  entry are not drift. A removal takes only what the record lists; when
  the agent's own validation would break on what removal leaves behind
  (Vibe refuses its whole settings file while one array element is
  invalid), the rule is stated in the spec and the entry goes the way the
  agent's own remove command takes it.
- **The check reads what the agent reads.** The registration comes from
  the agent's own file, not the plan; the standard steps start exactly
  that command; the agent's own CLI is asked only if it has a listing
  command (`vibe mcp` has none, so the check says so); a global off switch
  fails the check; a failure restores the files.
- **Defaults:** shared memory, plus the read-routing hook where the agent
  has one; an agent without the hook gets the instructions instead, on by
  default. Never start the agent during detection unless a documented
  version flag prints and exits (`--version`).

## Where each piece lives

| Concern | Where |
|---|---|
| The agent trait, the registry, display order | `src/setup/agents/mod.rs` |
| One agent (detect, plan, check, removal) | `src/setup/agents/<agent>.rs` (+ `_plan.rs`, `_check.rs`) |
| Home-folder overrides (`<AGENT>_HOME`) | `ScanEnv` in `src/setup/adopt.rs`, `Env` in `agents/env.rs` |
| Labels and update offers | `adopt_plan.rs` (`agent_label`), `AgentId::new_since` |
| Whole-file edits, byte-identical guarantees | `src/setup/edit/` — one module per format (`json.rs`, `json_array.rs`, `toml.rs`, `toml_element.rs`, `markdown.rs`, …) |
| The install record and drift | `record.rs` (`Target`, `AgentId`), `record_drift.rs`, `record_types.rs` (`ElementMatcher`) |
| The functional check pipeline | `check_agent.rs`, `check_registration.rs` (with a reader per agent: `from_zcode_json`, `from_vibe_toml`, …) |
| Screens, summaries, next steps | `src/setup/ui/` (`text.rs`, `flow.rs`, snapshots) |
| The flow without a terminal (the install script's path) | `ui/fallback.rs` |
| Embedded guidance the agent reads | `src/setup/assets.rs` → `deploy/` |
| Docs and the manual example | `README.md`, `docs/installation.md`, `deploy/examples/` |
| Docs assertions | `tests/install_docs.rs` |
| Setup-flow integration test and fixtures | `tests/setup_cli_<agent>.rs`, `tests/fixtures/setup/agents/<agent>/` |
| Installer end-to-end | `scripts/e2e-*.ps1`, `.github/workflows/installer-e2e.yml` |
| The spec itself | `.kiro/specs/<agent>-native-setup/` |

## The gates

The change is done when it passes the project gates on the final tree:

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo nextest run` (the full suite, including `tests/loc_caps.rs`: at
  most 500 lines per `src/` file, 80 per function, 800 per test file)
- the installer end-to-end phases in CI

## Worked examples

- `.kiro/specs/zcode-native-setup/` — a desktop app never started, a JSON
  settings file with a strict entry schema, a shared fallback server file
  that needs a guard, and the update-offer mechanism.
- `.kiro/specs/vibe-native-setup/` — two apps sharing one home, a TOML
  array-of-tables of servers (a new `Target` kind and a new editor module),
  a list command written because a string would be split, and a removal
  that follows the agent's own remove semantics.
