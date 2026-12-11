# Implementation Plan

All tasks are required. Order: the facts are recorded; then the hook
program's adapter; then the record's matcher, the editor's hook entry,
the agent's two features and its check; then the text, the
documentation and the installer end-to-end; finally the gates. Every
change must pass the project gates (`cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo nextest run`),
including the size caps: at most 500 lines per `src/` file, 80 per
function, 800 per file under `tests/`.

- [x] 1. Record the Vibe hook and skill facts
  - `research.md`: the `hooks.toml` element schema and the fail-open
    protocol, the shell forms per OS, the `pre_tool` payload and the
    zero-indexed `offset`, the skill folder, the reusable mmhmem
    pieces; every finding named with its source (Vibe 3.2.3's own
    skill text, confirmed 2026-12-11).
  - Done when `research.md` names a source for every finding and the
    version and date it was confirmed against.
  - _Requirements: 1.1-1.6, 2.1-2.5, 4.1, 4.2_

- [x] 2. The hook program speaks Vibe
  - `Harness::Vibe` in `src/hook/adapters.rs` (name `vibe`,
    `agent_harness` `vibe`), the parse/render/fail-open branches, the
    `"vibe"` arm in `src/cli/hook.rs`, and the adapter
    `src/hook/vibe.rs` (qualified or short tool names, MCP names never
    a read; `read_file` with the zero-indexed offset mapping;
    `bash`/`git_bash`/`powershell`/`process_start` through the shell
    recogniser; the deny object with the redirect wording).
  - Done when unit tests cover: whole and ranged `read_file` (the
    zero-index mapping), shell reads, MCP names passing, malformed
    input passing, the redirect object's shape and word order, the
    empty pass, and `hook vibe` answering through `run_hook`'s
    fail-open path.
  - _Requirements: 1.1-1.6_

- [x] 3. The record and the editor take the hook element
  - `HookHarness::Vibe` ("vibe") and `ElementMatcher::MmhmemReadHook`
    (the `[[hooks]]` element whose `name` is `mmhmem-read-routing`) in
    `record_types.rs`; `HookEntry` and `set_hook_element` in
    `src/setup/edit/toml_element.rs`, the append path shared with the
    server element.
  - Done when unit tests show the round trip (add, update in place,
    keep user keys, remove, CRLF, the two quote styles) and the drift
    of a managed key versus a user key inside the element.
  - _Requirements: 2.1, 2.2, 2.5, 3.1, 3.3_

- [x] 4. The Vibe agent plans, checks and removes the two features
  - `vibe.rs`: `FEATURES` with the read hook and the skill, the two
    plan arms, `feature_of` by file, `feature_problems` for the
    unquotable path; `vibe_hook.rs`: the element, the command forms
    (POSIX; Windows: Git Bash found → POSIX, else PowerShell) with the
    `bash.exe` candidates; `vibe_plan.rs`: `skill_change`, the removal
    arms for the new targets; `vibe_check.rs`: the hook sample step,
    the left-out note.
  - Done when the unit tests show: a plan with all four features, a
    deselection taking out one entry only, the skill's keep-and-track,
    the unquotable path leaving only the hook out, the Windows command
    forms, and the check running the sample with a worker and skipping
    without one.
  - _Requirements: 2.1-2.4, 3.2, 3.4, 4.1, 4.2, 5.1-5.3, 6.1, 6.2_

- [x] 5. The check's sample speaks Vibe
  - `src/setup/check_hook.rs`: the Vibe `pre_tool` sample event
    (qualified `file_system.read_file`, the sample file in
    `tool_input`), the answer classification (empty = pass, deny with
    `smart_read` = redirect, else other), the `HARNESSES` table at
    five.
  - Done when the sample tests prove the event parses as a whole-file
    read of the sample file with the check's session id, and the
    classification per answer form.
  - _Requirements: 5.1, 5.2, 1.5_

- [x] 6. The text and the documentation tell the truth
  - `README.md`, `docs/installation.md`: the four Vibe features, the
    new-session step, the hook and the skill; the truth tests in
    `tests/install_docs.rs` extended.
  - Done when the docs assertions pass and no sentence says Vibe has
    no hook.
  - _Requirements: 6.3_

- [x] 7. The integration test
  - `tests/setup_cli_vibe.rs` and the fixtures: the two new files in
    the review and on disk, the four features in the record, the
    per-feature removal, the defaults.
  - Done when the flow test runs the install, a re-run (nothing to
    do), a change (one feature off) and a removal against the
    fixtures.
  - _Requirements: 2.1-2.3, 3.2, 4.1, 4.2, 6.1_

- [x] 8. The installer end-to-end
  - `scripts/e2e-scenarios.ps1` (`Get-VibeFailures`,
    `Invoke-VibePhase`), the offline cases in
    `scripts/test-e2e-harness.ps1`, the phase list and the workflow
    comment in `.github/workflows/installer-e2e.yml`.
  - Done when the harness logic tests pass offline and the phase's
    assertions name the two new entries, the four features and the
    check outcomes.
  - _Requirements: 6.4_

- [x] 9. The gates
  - `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
    `cargo nextest run` on the final tree; the e2e phases run in CI.
  - Done when all three pass on the final tree.
