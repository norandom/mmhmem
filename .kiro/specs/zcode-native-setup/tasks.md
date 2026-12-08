# Implementation Plan

All tasks are required. Order: the facts, then the agent id and registry,
then the two planned entries with their guard, the check, the text, the
integration test, the documentation, and finally the gates and the
validation log. Every change must pass the project gates (`cargo fmt
--check`, `cargo clippy --all-targets -- -D warnings`, `cargo nextest run`),
including the size caps: at most 500 lines per `src/` file, 80 per function,
800 per file under `tests/`.

- [x] 1. Record the ZCode facts
  - Write `research.md` of this spec from ZCode 4.2.0's own runtime (read as
    text, never started) and its bundled configuration guide: the settings
    file, `mcp.servers`, the strict entry schema, the user instruction file,
    the fallback file and its rule, the global MCP switch, and why the
    `zcode` program must never be started.
  - Done when `research.md` names a source function or document for every
    finding and states the version and the date they were confirmed against.
  - _Requirements: 7.3_

- [x] 2. Agent id, label, registry and defaults
  - Add `AgentId::Zcode` (key `zcode`) last in `DISPLAY_ORDER`, its label
    "ZCode", the module, and the agent in `Registry::builtin` and in the
    registry the flow builds.
  - Add `Agent::default_features` with the rule the flow used to hard-code
    (shared memory, plus the read-routing hook where the agent has one), and
    use it on the tools screen and in the default selection.
  - Add `AgentProblem::McpFallbackHidden` with its message (paths and a
    count only).
  - Done when the registry test lists six agents in display order, the other
    five agents' defaults are unchanged, and the problem's message is
    covered by a test.
  - _Requirements: 2.4_

- [x] 3. Server entry in ZCode's settings file
  - In `zcode.rs`: the paths (`config_file`, `instructions_file`,
    `fallback_file`), detection from the `cli` and `v2` folders, the two
    files and the `zcode` program (looked up on `PATH`, never started), and
    the planned entry `mcp.servers.mmhmem` with the managed keys `type`,
    `command`, `args`, edited leaf key by leaf key.
  - The change hides its diff (the file can hold other servers' secrets)
    and keeps the file's permissions.
  - Done when unit tests show: a missing file is created with exactly
    mmhmem's entry and the parent count recorded; over a golden file with
    other servers and unrelated settings, add then remove is byte-identical
    (LF and CRLF); keys the user added inside the entry survive; the entry
    is updated when the program moves; detection finds each mark and none,
    and no call reaches the command runner.
  - _Boundary: ZCode agent_
  - _Depends: 2_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 3.1, 3.2, 3.3_

- [x] 4. Instructions section, removal and re-planning
  - Plan mmhmem's `routing` section in `~/.zcode/AGENTS.md` with
    `edit::markdown`; a new file gets only the section, an existing one
    keeps its bytes.
  - Plan the removal of a de-selected feature's recorded entries: the
    managed keys of the server entry (then the entry and the parents this
    install created when nothing is left), and the section (the file is
    deleted when nothing is left and setup created it).
  - Re-planning an unchanged, recorded install plans nothing.
  - Done when unit tests show: the section in a new file and beside existing
    notes without a final newline; repeated or unclosed markers are a
    problem naming the file; switching one feature off keeps the other's
    entry; removal gives back the user's bytes; the second plan is empty.
  - _Boundary: ZCode agent_
  - _Depends: 3_
  - _Requirements: 2.1, 2.2, 2.3, 2.5, 6.1, 6.2, 6.3, 6.4, 6.5_

- [x] 5. Fallback guard
  - Before planning the server entry: when the settings file lists no server
    and `~/.agents/mcp.json` is valid JSON whose `mcpServers` holds at least
    one key, stop with `McpFallbackHidden` (both paths, the count). An
    unreadable or invalid fallback file is ignored.
  - Done when unit tests show the three cases (hidden → problem naming both
    files and the count; settings file already lists a server → planned;
    fallback file invalid or empty → planned) and that nothing was written
    in the first case.
  - _Boundary: ZCode agent_
  - _Depends: 3_
  - _Requirements: 4.1, 4.2, 4.3_

- [x] 6. Functional check and registration reader
  - Add `Registration::from_zcode_json` (`mcp.servers.<name>`; `type` absent
    or `stdio`; `enabled`, `command`, `args`, `env`, `cwd`).
  - In `zcode_check.rs`: `Steps::start` with the registration read back from
    the settings file; then the config-load step, which fails with
    `Disabled` when the file says `features.mcp: false`; the note that only
    the settings file was checked, shown only when the check did not fail.
  - Done when unit tests show: a pass with the note and `agent_command`
    skipped; the probe got exactly the entry's command; `features.mcp:
    false` fails with "mmhmem is switched off in ZCode"; `enabled: false`
    fails at the registration step; an `http` entry is not local; a failed
    handshake carries no note.
  - _Boundary: ZCode check_
  - _Depends: 3_
  - _Requirements: 5.1, 5.2, 5.3_

- [x] 7. Text, next step and menu snapshots
  - Add `NEXT_ZCODE` ("ZCode: start a new session.") to `text.rs`,
    `next_step` and `ALL`; ZCode emits no pending step.
  - Update the menu snapshots for the one more line on the home and tools
    screens, after checking that only that line changed.
  - Done when the plain-language test passes with ZCode in every list and
    the snapshots show the ZCode line.
  - _Requirements: 7.2_

- [x] 8. Integration test
  - `tests/setup_cli_zcode.rs`: the flow without a terminal on a temporary
    home with the real program — the first install (both files, the record,
    the passing check with its note, the next step), the re-run with nothing
    to change, the fallback guard (nothing written, the reason shown), the
    switched-off failure (files restored), and the removal through the
    menu's calls.
  - Done when the test passes on Linux and its file stays under 800 lines.
  - _Boundary: Integration test_
  - _Depends: 4, 5, 6, 7_
  - _Requirements: 1.1, 1.5, 2.4, 4.1, 5.3, 5.4, 6.2, 6.3, 6.5, 7.2_

- [x] 9. Documentation and manual example
  - README and `docs/installation.md`: ZCode among the tools, the two files,
    the check without a command, the fallback rule, and the next step.
  - `deploy/examples/zcode-config.json` for
    `~/.zcode/cli/config.json`, linked from the guide.
  - A docs test in `tests/install_docs.rs` for the step and the example.
  - Done when the docs test passes and the guide's code blocks still start
    with the two release one-liners.
  - _Requirements: 7.1, 7.4_
  - _Depends: 3_

- [x] 10. Gates and validation
  - Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
    `cargo nextest run`; fix everything they report.
  - Run the real `mmhmem setup` flow against the ZCode on the research
    machine in an isolated home (never the user's own files), then start the
    entry it wrote and complete the handshake.
  - Write `validation.md` with the evidence per requirement and what was not
    exercised.
  - Done when the three gates pass and `validation.md` states the results.
  - _Requirements: 1.1, 5.1_

- [x] 11. Installer end-to-end phase
  - A `zcode` phase in `scripts/e2e-scenarios.ps1` and three steps in
    `installer-e2e.yml` after Antigravity's, ending in
    `assert-installed -Run zcode`.
  - Offline cases for its assertions in `scripts/test-e2e-harness.ps1`.
  - Done when the phase passes through the harness and the logic tests pass.
  - _Requirements: 1.1, 2.1, 5.1, 5.3_
  - _Depends: 8, 10_

- [x] 12. The update offers ZCode to existing installs
  - `AgentId::new_since` (ZCode since v1.2.2); `--updated-from <tag>` with
    the restart; `Flow::selection_after_update`, used by `resume()` and by
    the update that needs no restart.
  - Tests in `flow_update_tests.rs`, the ZCode CLI suite and the argument
    parsing; the Update sections of the README and the guide.
  - Done when the run an update starts offers an installed, unrecorded
    ZCode with its default features and nothing else changes.
  - _Requirements: 8_
  - _Depends: 11_

## Implementation Notes

- 1: `research.md` cites ZCode 4.2.0 runtime functions and its bundled
  configuration guide, confirmed 2026-12-08.
- 2: `AgentId::Zcode` last in `DISPLAY_ORDER`, label "ZCode", registered in
  `Registry::builtin` and `Flow::registry`; `Agent::default_features` added
  and used by the tools screen and default selection; `McpFallbackHidden`
  added with a paths-and-count message. Covered by `registry_tests.rs`,
  `text_tests.rs`.
- 3-5: `zcode.rs` / `zcode_plan.rs` plan the entry leaf key by leaf key with
  `hide_diff` and kept permissions, the `routing` section via
  `edit::markdown`, the fallback guard, and removal that prunes only
  created parents (a setup-created settings file stays as `{}`).
  Covered by `zcode_tests.rs` (26 tests) and `zcode_more_tests.rs`.
- 6: `Registration::from_zcode_json` plus `zcode_check.rs` (`Steps::start`,
  config-load step failing on `features.mcp: false`, the "only the settings
  file was checked" note). Covered by `zcode_check_tests.rs`.
- 7: `NEXT_ZCODE` in `text.rs`; 9 menu snapshots updated (only the ZCode
  line changed); `text_tests.rs` passes.
- 8: `tests/setup_cli_zcode.rs` (5 tests) drives the no-terminal flow on a
  temporary home with the real program. The earlier 120 s nextest timeouts
  were root-caused to the unoptimized `sha2` hashing the ~282 MB debug
  binary (plan, pre-write check and apply each hash it; ~25 s per pass in
  debug on this host), fixed with `[profile.dev.package.sha2] opt-level = 3`
  in `Cargo.toml`; all 5 tests pass (1.4–7.7 s each alone). Four of the
  test's own assertions were corrected against the record's conventions:
  paths are shown with `~`, a tool skipped at planning keeps an entry with
  `skipped`, the rollback of a failed check drops the agent entry, and
  `created_file` is omitted when false.
- 9: README and `docs/installation.md` name ZCode, both files, the check
  without a command, the fallback rule and the next step;
  `deploy/examples/zcode-config.json` is linked; `tests/install_docs.rs`
  has the ZCode docs test.
- 10: gates pass on the final tree — `cargo fmt --check` OK,
  `cargo clippy --all-targets -- -D warnings` exit 0,
  `cargo nextest run` 1051 passed / 1 skipped / 0 failed (57.6 s), with
  `setup_cli_zcode` 5/5 and `setup_cli_antigravity` 3/3 in 24–52 s each
  inside the parallel run.
  The earlier 120 s timeouts were root-caused to the unoptimized `sha2`
  hashing the ~282 MB debug binary and fixed with
  `[profile.dev.package.sha2] opt-level = 3`. Live validation in an isolated
  HOME (setup writes both files, the check passes, the exact command from
  `config.json` completes `initialize` + `tools/list`) is recorded with the
  per-requirement evidence in `validation.md`.
- 11: `Invoke-ZcodePhase` and `Get-ZcodeFailures` in
  `scripts/e2e-scenarios.ps1`; `zcode` registered in `scripts/e2e-run.ps1`
  (phase set, `-Run`, machine phases, dispatch); three steps in
  `installer-e2e.yml` after Antigravity's; 13 offline cases in
  `scripts/test-e2e-harness.ps1`. Run through the harness on Linux:
  `zcode: OK` (see `validation.md`).
- 12: `AgentId::new_since` (ZCode since v1.2.2); `--updated-from <tag>`
  passed with the restart; `Flow::selection_after_update`, used by every
  caller of `plan_recorded`: `resume()`, the update without a restart, and
  the installer's own `update::bootstrap`. Found by the owner updating an
  existing install to v1.2.0: ZCode was installed and detected but never
  offered. v1.2.1 (b2f9407) covered only the restart paths; the published
  installer still did not offer ZCode, found by replaying the owner's
  scenario with the published binaries. Tests: `flow_update_tests.rs`,
  `update_tests.rs` (the install command's path), the ZCode CLI suite
  (both paths with the real program), the argument parsing; the Update
  sections of the README and the guide.
