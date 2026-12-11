# Validation — `vibe-native-setup`

Date: 2026-12-08. Machine: Linux x86_64 (i9-9980HK), rustc/cargo 1.100.1,
cargo-nextest 0.9.152. All commands run in `/home/mc/Source/mmhmem` on the
working tree at validation time (base commit `65548cd`, nothing committed).

## Gates (Task 7's evidence; `reliable-installers` task 10 gates reused)

| Gate | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets -- -D warnings` | exit 0 (only the two pre-existing manifest warnings: unused dependency `indicatif`, deprecated lint name `cognitive-complexity`; both present on the base commit too) |
| `cargo nextest run --no-fail-fast` | **1101 passed, 1 skipped, 0 failed** in 49.9 s, exit 0 (re-run on the final tree) |
| Size caps (`tests/loc_caps.rs`, part of the suite) | pass: every `src/` file ≤ 500 lines (`toml.rs` 499, `vibe_tests.rs` 451), functions ≤ 80, `tests/setup_cli_vibe.rs` ≤ 800 (604) |
| `setup_cli_vibe` (7 tests) | 7/7 pass: 21–39 s each inside the full parallel run, well inside nextest's 120 s limit |

In the full run the `setup_cli_*` tests start together as the last group and
each hashes the debug program several times; the Vibe tests stay well
inside the limit thanks to the sha2 dev-profile fix of the zcode spec.

## What the Vibe tests prove (Requirements 1–7)

- **Unit** (`vibe_tests.rs`, `vibe_more_tests.rs`, 17 tests): the two file
  paths follow `VIBE_HOME`; the defaults are shared memory plus the
  instructions and no other tool's defaults change; each of Vibe's own
  marks alone is found and nothing is started except `vibe --version`;
  a missing settings file is created with only mmhmem's element
  (`missing_parents` 2: the array and the element); over the golden file
  (LF and CRLF) only the element is added and add-then-remove is
  byte-identical; user keys inside the element survive the install and
  are not drift; a moved program updates the element and an exact but
  unrecorded one is kept and tracked; an inline `mcp_servers` array and
  an invalid file are refused, naming the file and never its text; the
  instructions keep the user's notes first, refuse ambiguous markers, and
  the change's summary and diff are the standard ones; switching one
  feature off takes out only that entry; a file setup created is left
  empty, not deleted, and a file that no longer parses is left alone.
- **Element editor** (`toml_element_tests.rs`, 7 tests): set into a
  missing file, an existing array, an existing element (decor and user
  keys kept), identical values a no-op, the duplicate case, CRLF kept and
  mixed endings refused, inline arrays and same-named tables refused,
  every element readable as JSON.
- **Check** (`vibe_check_tests.rs`, 8 tests): pass with the note and
  `agent_command`/`hook_sample` skipped; `enable_mcp = false` fails with
  `Disabled`; `disabled = true` fails at the registration step before
  anything starts; a string or a list `command` is read back with
  `args`, `env` and `cwd`; a probe failure carries no note; the reader
  refuses every shape Vibe cannot load.
- **Record/drift** (`record_entry_tests.rs`): the element hashes cut to
  its managed keys, user keys inside it are not drift, a missing element
  is `Missing` and duplicates never match the recorded hash; the target
  serializes as `toml_array_element` with matcher `mmhmem_server`.
- **Integration** (`tests/setup_cli_vibe.rs`, 7 tests, the real
  program): a clean install writes both files, hides the settings file's
  diff, records both entries, passes the check (five steps; the two
  Vibe has no counterpart for stay skipped) and leaves only a new
  session; the created files are owner-only (0600); an inline servers
  array skips Vibe with the record remembering the choice; servers
  switched off fail the check and the files are restored, then a re-run
  over the fixed switch succeeds; the golden files keep everything else
  byte-identical through install and removal; an install made before
  Vibe is offered Vibe by the update's restarted run
  (`--updated-from v1.2.2`, offered v1.3.0) and by the install command
  run again, both as reviewed changes that leave Antigravity's recorded
  choices untouched.
- **Guidance** (`tests/install_docs.rs`): the README and the guide carry
  the Vibe step naming both files and both apps, the checks paragraph
  names Vibe with no command, the update paragraph names Vibe in v1.3.0,
  and `deploy/examples/vibe-config.toml` is valid TOML with the element
  keys (a list `command`, the stdio transport).
- **Registry/text** (`registry_tests.rs`, `text_tests.rs`, the menu
  snapshots): Vibe is listed last, `new_since` is v1.3.0 with ZCode's
  v1.2.2 untouched, and every home/tools screen snapshot gained exactly
  one Vibe line.

## What was adjusted while the tests were written

- The element's `missing_parents` counts the array and the element (2 on a
  fresh file), mirroring ZCode's three parents; the record keeps the
  first install's count across updates, as ZCode's does.
- Removal takes mmhmem's element whole (Requirement 5.3): Vibe validates
  the whole `mcp_servers` list and refuses the entire settings file while
  any one element is invalid, so a shell of the element would break
  Vibe's startup; `vibe mcp remove` takes the element whole too. This
  deviates from ZCode's "user keys survive a removal" rule, and the reason
  is recorded in the requirements and research.
- `toml.rs` grew past the 500-line cap with the element wiring, so the
  element module is `pub mod element;` (called by path) instead of a
  five-line re-export block; the header was reflowed to stay within the
  cap (499 lines).

## Not run here

- The installer end-to-end phases (`scripts/e2e-run.ps1 -Phase vibe` and
  `-Run vibe`, `.github/workflows/installer-e2e.yml`): PowerShell is not
  on this machine, so they are CI-only. The harness logic itself has
  offline cases in `scripts/test-e2e-harness.ps1` (Get-VibeFailures:
  12 assertions over a complete install, failed steps, the switched-off
  case, `agent_command` staying skipped, a pending user step, a string
  `command`, a key outside the four managed ones, another program, a
  missing routing section, no record entry, a skipped Vibe and the
  missing note), which run in the CI job that parses the harness.
- `cargo build --release --locked` (the CI release gate): not run; the
  debug suite above compiles the same code.

## The first CI runs (v1.3.0)

The first runs of the pushed feature caught three things the local
gates could not, all fixed the same day:

- The harness logic test failed on both PowerShell flavors:
  `Get-VibeFailures` collected the `[[mcp_servers]]` element groups with
  `+=`, which flattens a list into the receiving array, so every
  "element" was a single line and the mmhmem "element" was just its
  `name` line. The groups now go into a `List[object]` with `.Add`.
- The Windows lib suite failed two fixtures that hand-write TOML with
  `format!` around a real path: on Windows the path carries backslashes,
  which a TOML basic string must escape, so the seeded settings file did
  not parse. The fixtures now go through a `toml_path` helper that
  escapes them; on Linux the two tests are unchanged. No production
  code was wrong: the element editor writes through `toml_edit`, whose
  escaping the install-based tests already prove on Windows.
- The real installer phase then passed — Vibe connected, 10 tools —
  but its assertions compared exact rendered lines, and `toml_edit`
  writes a backslash-carrying Windows path as a TOML literal string
  (`'...'`), not the basic string the harness hardcoded. The written
  settings file loads in Vibe either way; the harness now takes either
  quote style, with an offline case seeding a literal-string command
  so the shape is checked on every platform.
