# Validation — `zcode-native-setup`

Date: 2026-12-08. Machine: Linux x86_64 (i9-9980HK), rustc/cargo 1.100.1,
cargo-nextest 0.9.152. All commands run in `/home/mc/Source/mmhmem` on the
working tree at validation time (base commit `452fb7c`, nothing committed).

## Gates (Task 10)

| Gate | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets -- -D warnings` | exit 0 (only the two pre-existing manifest warnings: unused dependency `indicatif`, deprecated lint name `cognitive-complexity`) |
| `cargo nextest run --no-fail-fast` | **1051 passed, 1 skipped, 0 failed** in 57.6 s, exit 0 (re-run on the final tree) |
| Size caps (`tests/loc_caps.rs`, part of the suite) | pass: every `src/` file ≤ 500 lines, functions ≤ 80, `tests/setup_cli_zcode.rs` ≤ 800 (507) |
| `setup_cli_zcode` (5 tests) | 5/5 pass: 1.4–7.7 s each alone, 24–51 s each inside the full parallel run |
| `setup_cli_antigravity` (3 tests, pre-existing) | 3/3 pass: 4.9–8.3 s each alone, 36–52 s each inside the full parallel run |

In the full run the eight `setup_cli_*` tests start together as the last
group and each hashes the 282 MB debug program several times, which is why
they take longer than alone; all stay well inside nextest's 120 s limit.

With Requirement 8 added, on the same machine: `cargo nextest run` 1060
passed, 1 skipped, 0 failed; `cargo clippy --all-targets -- -D warnings`
exit 0 with and without `--features otel`.

### The earlier 120 s timeouts (Task 8), root cause and fix

Before the fix, all 5 `setup_cli_zcode` tests and the 3 pre-existing
`setup_cli_antigravity` tests were killed by nextest at 120 s
(`.config/nextest.toml`: `slow-timeout = { period = "60s", terminate-after = 2 }`).
`strace -f` on the compiled test binary showed the process read the whole
~282 MB `target/debug/mmhmem` and then sat in pure userspace CPU with zero
syscalls: `Sha256Hex::of` over the program's bytes with `sha2` compiled at
`opt-level = 0` in dev builds (a standalone bench measured ~24.5 s per hash
of 282 MB on this CPU, which has no SHA-NI; the gaps between syscalls in the
same trace were ≈ 26 s each). A `gdb` backtrace of the stuck test thread,
taken with `gdb` as the parent because `ptrace_scope` blocks attaching,
showed it inside `sha2::sha256::soft::unroll::compress_block` under
`Flow::binary_change` → `Sha256Hex::of`. Each setup run hashes the
program at plan time (`flow_install.rs` `binary_change`, for the review
summary), again in the pre-write check (`plan_check.rs` `hashes`) and again
when journaling the apply (`plan_apply.rs` `begin`), plus drift checks on
re-runs — far beyond 120 s. It was pre-existing on this host (the
antigravity tests timed out too), not a ZCode regression.

Fix: `[profile.dev.package.sha2] opt-level = 3` in `Cargo.toml` (dev/test
profiles only; release builds are unaffected). After it, the full suite is
green as above.

### The integration test's own assertions

`tests/setup_cli_zcode.rs` had never run to completion, so four of its
assertions were corrected against how setup already behaves for every tool
(the product code was right):

- the results show the home folder as `~`, so the fallback reason names
  `~/.agents/mcp.json` and `~/.zcode/cli/config.json`, not the full paths;
- a tool skipped at planning keeps a record entry with no feature and
  nothing managed, carrying `skipped: [mcp, instructions]` so the next run
  offers both again (`finish_record`);
- after a failed check the rollback removes the agent's entry altogether
  (`agents: {}`); the test now switches the servers back on and makes a
  real second run that sets ZCode up;
- `created_file` is left out of the record when it is false.

`assert_installed` was split into `assert_recorded` and `assert_checked`
to stay under the complexity cap.

## Live validation (isolated HOME, Task 10)

Never touched the real `~/.zcode/*`; `zcode` was never started. In a fresh
temporary `HOME` containing only `.zcode/cli/`:

1. `target/debug/mmhmem setup --bootstrap v1.1.1` with no terminal, in a
   scrubbed environment (`PATH` holding no program at all, so nothing but
   the registered command could start; `AGENT_MEM_DATA_DIR` pointed at a
   private dir; `MMHMEM_NO_UPDATE_CHECK=1`; no worker): exit 0. A bare
   `mmhmem setup` in the same situation changes nothing and exits 1; only
   the install script's internal `--bootstrap <tag>` runs unattended. It
   installed the program
   to `~/.local/bin/mmhmem`, wrote `~/.zcode/cli/config.json` (mode `0600`)
   containing exactly `{"mcp":{"servers":{"mmhmem":{"type":"stdio","command":".../.local/bin/mmhmem","args":["stdio"]}}}}`
   and `~/.zcode/AGENTS.md` (mode `0600`) starting with the
   `mmhmem:routing` markers. The install record
   (`~/.local/state/mmhmem/install.json`) holds both features, both managed
   entries and the check result.
2. Setup's own functional check passed:
   `✔ ZCode — mmhmem connected, 10 tools` plus
   `● ZCode — ZCode has no command that lists its servers, so only its
   settings file was checked`, and the only next step `ZCode: start a new
   session.`
3. The exact `command` + `args` read back from the written `config.json`
   were started by hand with the private `AGENT_MEM_DATA_DIR`: MCP
   `initialize` answered `serverInfo {name: "mmhmem", version: "1.1.1"}` and
   `tools/list` returned the 10 mmhmem tools.

### Through the released installer (local run, Linux, no terminal)

The chain a user goes through, with a release-profile binary: the binary was
packaged as `mmhmem-v1.1.1-x86_64-unknown-linux-musl.tar.gz` with `mmhmem`
as its single root entry (the name and layout of
`scripts/package-release-archives.ps1`); `deploy/bootstrap/install.sh.tmpl`
was rendered with the six placeholders `scripts/render-bootstraps.ps1`
fills; both were served from a local HTTP server; and the exact one-liner
(`curl -fsSL <base>/install.sh | sh`) ran without a terminal in clean
isolated homes (`PATH=/usr/bin:/bin`, so `zcode` could not start). 38 of 38
checks passed:

1. **Fresh install** (only `~/.zcode/cli` present): the installer names the
   release, checks the SHA-256 and starts `mmhmem setup`; the review lists
   both ZCode changes without the file's contents; `ZCode: 2 change(s)
   made.`; `✔ ZCode — mmhmem connected, 10 tools` with the note; the program
   is at `~/.local/bin/mmhmem` (`mmhmem 1.1.1`), both ZCode files are
   `0600`, the settings entry holds only `type`/`command`/`args`, the record
   lists both features and entries with a passed check, the installer
   removed its temporary folder, and the exact command written for ZCode
   completes `initialize` + `tools/list` (10 tools).
2. **The one-liner again**: exit 0, `Everything is current`, both ZCode
   files byte-identical.
3. **No tool installed**: non-zero exit, ZCode listed as not installed,
   nothing written.
4. **Wrong checksum built into the installer**: exit 1, the download is
   refused, `Nothing was installed or changed on this computer.`, and
   `mmhmem setup` never starts.

Not the same as CI: the binary was this host's gnu release build (CI ships
the musl build), and no terminal was involved.

### The installer end-to-end harness (local run, Linux)

The project's own harness, not a look-alike. A self-contained PowerShell
7.4.22 (its archive checked against Microsoft's `hashes.sha256`) and the
pinned `zipsign 0.2.2`, built with the workflow's own `cargo install` line,
were kept in a scratch folder; nothing was installed system-wide.

- `scripts/test-e2e-harness.ps1`: **PASS, 181 checks**, 13 of them the new
  ZCode cases (a complete install passes; a failed step, the servers
  switched off, `agent_command` not skipped, a step left for the user, an
  unknown key in the entry, another program, a missing routing section, no
  record entry, a skipped ZCode and the missing note each fail).
- `e2e-run.ps1 -Phase keygen`, `-Phase release` (4 signed archives,
  `install.sh`, `install.ps1`, `SHA256SUMS` and its signature, staged by the
  release's own scripts) and `-Phase seed`: exit 0. The Linux binary was
  this host's gnu release build; the other three archives held placeholders.
- `e2e-run.ps1 -Phase zcode`: **`zcode: OK`.** The one-liner without a
  terminal downloaded the signed archive from the harness's local server,
  checked its SHA-256 and ran `setup --bootstrap v1.1.1`: `ZCode: 2
  change(s) made.` and the check
  `registration=pass handshake=pass tools_list=pass status_tool=pass
  agent_command=skipped hook_sample=skipped config_load=pass`. It ran
  inside an unprivileged PID namespace because `Wait-NoLeftoverProcesses`
  scans the whole machine, which is right on a throwaway runner but reports
  a developer's own running `mmhmem` and `opencode` servers; none of those
  was touched.
- `e2e-run.ps1 -Phase assert-installed -Run zcode`: record, program hash,
  release tag, seeded files (7 unchanged, 0 failures) and leftovers were
  fine; it failed only on the three standard agents' `agent_command` being
  `skipped`, because `claude`, `codex` and `opencode` were deliberately kept
  off the harness's `PATH` here (CI installs them). The ZCode phase itself
  needs no agent CLI.

## Evidence per requirement

- **Req 1 (server registration).** `zcode_tests.rs`/`zcode_more_tests.rs`:
  missing settings file → created with only mmhmem's entry and 3 missing
  parents; golden file with other servers → add-then-remove byte-identical
  (LF and CRLF); user keys inside the entry survive; moved program updates
  the entry. `tests/setup_cli_zcode.rs`: clean install writes exactly the
  entry above, the review output never shows the file's contents, the
  settings file is `0600`. Strict schema (1.4): only `type`, `command`,
  `args` are ever written (live `config.json`; `deploy/examples/zcode-config.json`
  checked by `tests/install_docs.rs`).
- **Req 2 (instructions).** New file gets only the section; existing notes
  without a trailing newline keep their bytes; re-plan is empty;
  `default_features()` switches both features on (2.4); repeated/unclosed
  markers skip ZCode naming the file (2.5). Integration: second run prints
  "Everything is current".
- **Req 3 (detection).** `zcode_tests.rs`: found by each mark
  (`zcode` on `PATH` looked up only, `~/.zcode/cli`, `~/.zcode/v2`,
  `config.json`, `AGENTS.md`) and by none; the test runner panics if any
  call reaches the `zcode` program (3.3). Snapshots show the
  "ZCode … not found" row.
- **Req 4 (fallback guard).** `zcode_tests.rs` three cases; integration
  `a_fallback_file_with_servers_skips_zcode_and_writes_nothing`: exit ≠ 0,
  reason names both files and the server count, nothing written, and the
  record claims nothing for ZCode (no feature, nothing managed; it only
  remembers the choice in `skipped`, as for every tool skipped at
  planning).
- **Req 5 (check).** `zcode_check_tests.rs`: pass with the note and
  `agent_command` skipped; `features.mcp: false` → `Disabled`; entry
  `enabled: false` → fails at registration; `type: "http"` → not local.
  Integration: registration is read back from the written file and its
  command started (5.1); the switched-off test restores the settings file,
  removes the instruction file setup had created and reports it (5.4), and
  the record no longer lists ZCode; the next run, after the user switches
  the servers back on, sets ZCode up. Live: see above.
- **Req 6 (change/removal).** Integration removal test: both entries out,
  the rest of both files byte-identical, record cleared. `zcode_more_tests.rs`:
  switching one feature off keeps the other's entry; user keys inside the
  entry survive. Note on 6.3: the instruction file setup created is deleted
  when nothing is left; the settings file stays as `{}` after the created
  parents are pruned — the same convention as the other agents for their
  JSON settings files (see `design.md`, fixed wording).
- **Req 7 (guidance).** `tests/install_docs.rs`
  `zcode_guidance_says_setup_configures_it_and_only_a_new_session_is_left`:
  README and `docs/installation.md` carry `- **ZCode**: start a new session.`
  naming both files, link `deploy/examples/zcode-config.json`, and the
  example parses as valid JSON with only schema keys. `research.md` records
  the ZCode 4.2.0 facts with sources (7.3). Live setup output ends with
  `ZCode: start a new session.`
- **Req 8 (the update offers ZCode).** `flow_update_tests.rs`: the run an
  update from v1.2.0 starts offers an installed, unrecorded ZCode with both
  features as the review's only two changes; confirming writes both files
  and the record entry. Nothing is offered from v1.2.2, without ZCode
  installed, without a release updated from, or for a recorded tool.
  `tests/setup_cli_zcode.rs`
  `an_install_made_before_zcode_is_offered_zcode_by_the_update` runs it with
  the real program over an install that only knew Antigravity, whose
  choices stay as they were. The relaunch arguments (`--updated-from`) are
  covered by the two existing restart tests.
  - **The install command's own path** (`update::bootstrap`, the one the
    installer one-liner takes on an installed system): `update_tests.rs`
    `the_install_command_of_a_release_that_first_offers_zcode_offers_it`,
    and `tests/setup_cli_zcode.rs`
    `the_install_command_run_again_offers_zcode_to_an_install_made_before_it`
    with the real program. v1.2.1 missed this path; replaying the owner's
    scenario against the published v1.2.1 showed no review. The same
    replay against the v1.2.2 build (a v1.2.0 install with Antigravity
    only, ZCode installed afterwards, `setup --bootstrap v1.2.2` started
    like the install script starts it, in a terminal) lists both ZCode
    changes, asks once, and ends with `✔ ZCode — mmhmem connected, 10
    tools` and both files written.

## Not exercised

- Windows and macOS runs of setup, and the installer end-to-end workflow on
  its CI runners (Windows PowerShell 5.1, PowerShell 7, macOS, with the real
  agent CLIs): the new `zcode` phase ran here on Linux only, as described
  above.
- The PowerShell installer regression suite (`scripts/test-install.ps1`):
  only its harness logic test (`scripts/test-e2e-harness.ps1`) was run.
- The interactive setup menu with ZCode in a real terminal; it is covered
  by the menu snapshots and by the removal path of the integration test.
- Opening a real ZCode GUI session against the generated files — `zcode` is
  the desktop app and must never be started by setup or these tests.
- Worker-model summaries (no worker was configured; ZCode gets the global
  instructions instead of a read-routing hook).
- ZCode versions other than 4.2.0 (facts confirmed against its bundled
  runtime on 2026-12-08, see `research.md`).
- During the initial research, `zcode` was accidentally launched 3 times
  (it opens GUI windows); each was killed by timeout and the user's running
  ZCode session was unaffected.
