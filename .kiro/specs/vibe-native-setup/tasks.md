# Implementation Plan

All tasks are required. Order: the facts, the record's new target kind,
then the TOML element editor, then the agent id and registry, the two
planned entries, the check, the text, the integration test, the
documentation, the installer end-to-end, and finally the gates and the
validation log. Every change must pass the project gates (`cargo fmt
--check`, `cargo clippy --all-targets -- -D warnings`, `cargo nextest
run`), including the size caps: at most 500 lines per `src/` file, 80 per
function, 800 per file under `tests/`.

Extracted from the zcode-native-setup plan, as requested ("the recipe can
be extracted and it is the same"); the differences are named per task.

- [x] 1. Record the Vibe facts
  - Write `research.md` of this spec from Vibe 3.2.3's own runtime on the
    research machine (the installed Python package, read as text; the
    skill text it ships; `vibe --version` and `vibe mcp --help`): the one
    home both apps share (`VIBE_HOME`, `~/.vibe`), the `[[mcp_servers]]`
    element schema with the name inside the element, the string-command
    split, the two switches (`disabled`, `enable_mcp`), the invalid
    element breaking the whole file, the user instruction file, and the
    absence of a servers-listing command.
  - Done when `research.md` names a source function or document for every
    finding and states the version and the date they were confirmed
    against.
  - _Requirements: 6.3_

- [x] 2. The record can point at a TOML array element
  - `ElementMatcher::MmhmemServer` (the element whose `name` key is
    `mmhmem`) and `Target::TomlArrayElement { file, key, matcher,
    managed_keys }`, serialized as `toml_array_element`; the drift
    observation reads the element as JSON cut to its managed keys, with
    `Missing` for no match and a duplicates hash for several.
  - The plan engine, the plan check and the adopt scan learn the target
    kind: the file is the element's file, the content validates as TOML.
  - Done when a unit test shows the whole round trip (user keys inside the
    element are not drift, a managed key change is, the element gone is
    `Missing`, duplicates never match) and the serialized kind.
  - _Requirements: 5.6_
  - _Depends: 1_

- [x] 3. The TOML element editor
  - `src/setup/edit/toml_element.rs`, wired into `edit::toml` as
    `pub mod element`: `get_element_json`/`elements_json` (read, over
    `[[…]]` blocks and inline arrays alike), `set_element` (update the
    managed keys of mmhmem's element in place, or append one, creating
    the array), `remove_element` (the element whole), `missing_parents`
    (the array, then the element). The module rules of `toml.rs` hold:
    positions only in errors, re-parse before return, mixed line endings
    refused, inline arrays and same-named tables `UnsupportedLayout`.
  - Done when `toml_element_tests.rs` shows: a missing file, an existing
    array, an existing element (decor and user keys kept, identical
    values a no-op), the duplicate case, CRLF kept, the refused layouts,
    and every element as JSON.
  - _Requirements: 1.2, 1.4, 5.2, 5.3_
  - _Depends: 2_

- [x] 4. Agent id, home, label, registry and defaults
  - `AgentId::Vibe` (key `vibe`) last in `DISPLAY_ORDER`, its label
    "Vibe", the module, and the agent in `Registry::builtin` and in the
    registry the flow builds; `ScanEnv.vibe_home` (`VIBE_HOME`, or
    `~/.vibe`) with `Env::vibe_home`; `new_since` v1.3.0.
  - Done when the registry test lists seven agents in display order, the
    other agents' defaults are unchanged (ZCode's override included), and
    the update-offer release facts are asserted.
  - _Requirements: 2.4, 7.1, 7.2_
  - _Depends: 1_

- [x] 5. Server element in Vibe's settings file
  - In `vibe.rs`/`vibe_plan.rs`: the paths (`config_file`,
    `instructions_file`), detection from the `logs` folder, the
    `vibehistory` and `trusted_folders.toml` files and the `vibe` program
    (asked for `--version`, nothing else), and the planned element of
    `[[mcp_servers]]` with the managed keys `name`, `transport`,
    `command`, `args` — `command` a list, which Vibe starts verbatim.
  - The change hides its diff (the file can hold other servers' secrets)
    and keeps the file's permissions.
  - Done when unit tests show: a missing file is created with exactly
    mmhmem's element and the parent count recorded; over a golden file
    with other servers and unrelated settings, add then remove is
    byte-identical (LF and CRLF); keys the user added inside the element
    survive the install and are not drift; the element is updated when
    the program moves; detection finds each mark and none, and only
    `--version` reaches the runner.
  - _Boundary: Vibe agent; element editor_
  - _Depends: 3, 4_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 3.1, 3.2, 3.3, 5.6_

- [x] 6. Instructions section, removal and re-planning
  - Plan mmhmem's `routing` section in `~/.vibe/AGENTS.md` with
    `edit::markdown`; a new file gets only the section, an existing one
    keeps its bytes.
  - Plan the removal of a de-selected feature's recorded entries: the
    element whole, the way `vibe mcp remove` takes it (Vibe refuses its
    whole settings file while any one element is invalid, so a shell of
    the element would break Vibe's startup), and the section (the file
    is deleted when nothing is left and setup created it; the settings
    file is Vibe's own and stays, even emptied).
  - Re-planning an unchanged, recorded install plans nothing.
  - Done when unit tests show: the section in a new file and beside
    existing notes without a final newline; repeated or unclosed markers
    are a problem naming the file; switching one feature off keeps the
    other's entry; removal gives back the user's bytes; a file that no
    longer parses is left alone; the second plan is empty.
  - _Boundary: Vibe agent_
  - _Depends: 5_
  - _Requirements: 2.1, 2.2, 2.3, 2.5, 5.1, 5.2, 5.3, 5.4, 5.5_

- [x] 7. The functional check
  - `Registration::from_vibe_toml` (mmhmem's element of `mcp_servers`;
    `transport` required, `stdio` or remote; `disabled`; a string or a
    list `command`) and `vibe_check.rs`: the registration read back from
    the settings file's bytes and started, the `enable_mcp` config-load
    step, the `NO_CLI` note (Vibe has no command that lists its servers).
  - Done when unit tests show: pass with the note and the two steps Vibe
    has no counterpart for skipped; `enable_mcp: false` fails with
    `Disabled`; `disabled: true` fails before anything starts; the
    reader takes both `command` forms and refuses every other shape.
  - _Boundary: Vibe check_
  - _Depends: 5_
  - _Requirements: 4.1, 4.2, 4.3_

- [x] 8. Guidance
  - `text.rs` `NEXT_VIBE`, `next_step`, `ALL`; the README and the
    installation guide (the tool lists, the Vibe step naming both files
    and both apps, the checks paragraph, the update paragraph, the manual
    example list); `deploy/examples/vibe-config.toml`.
  - Done when `text_tests.rs` lists Vibe's next step and
    `tests/install_docs.rs` asserts the guidance and validates the
    example.
  - _Requirements: 6.1, 6.2, 6.4_
  - _Depends: 4_

- [x] 9. The setup flow end to end
  - `tests/fixtures/setup/agents/vibe/` (the golden settings file, the
    instruction notes, the README) and `tests/setup_cli_vibe.rs`: a clean
    install (both files, the record, the passing check, the next step,
    the hidden diff, the re-run), the private file modes, the inline
    array skip, the switched-off rollback, the install over the golden
    files, the removal through the menu's calls, and the two update-offer
    paths (`--updated-from v1.2.2`, offered v1.3.0; the install command
    run again).
  - The menu snapshots gain one Vibe line each.
  - Done when the suite is green with the size caps.
  - _Requirements: 1, 2, 4.4, 5, 7_
  - _Depends: 5, 6, 7, 8_

- [x] 10. The installer end to end
  - `scripts/e2e-scenarios.ps1`: `Get-VibeFailures` and
    `Invoke-VibePhase` (seed `~/.vibe/logs`, no fake program); offline
    cases in `scripts/test-e2e-harness.ps1`; the `vibe` phase and
    `-Run vibe` in `scripts/e2e-run.ps1`; three steps in
    `.github/workflows/installer-e2e.yml` after ZCode's.
  - Done when the harness cases pass in CI and the workflow runs the
    phase on every runner and shell. (PowerShell is not on the research
    machine; see validation.md.)
  - _Requirements: 1.1, 2.1, 4.1, 4.3, 6.2_
  - _Depends: 9_

- [x] 11. Gates and validation
  - `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
    `cargo nextest run` and the size caps on the final tree; the
    validation log in this spec.
  - Done when `validation.md` records the results and what was not run.
  - _Depends: 10_
