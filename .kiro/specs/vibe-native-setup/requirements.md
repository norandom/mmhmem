# Requirements Document: vibe-native-setup

## Project Description (Input)

The requester uses Mistral Vibe — the Vibe CLI and Vibe Desktop, which
share one home — together with the tools `mmhmem setup` already configures
(Claude Code, Claude Desktop, Codex, OpenCode, Antigravity, ZCode). On
2026-12-08 they asked for the same two things the zcode recipe added:
Vibe's Model Context Protocol server entry and its global instructions
("the recipe can be extracted and it is the same").

Vibe keeps its user configuration in `~/.vibe/config.toml` (TOML), takes its
Model Context Protocol servers from the `[[mcp_servers]]` array of tables
in that file, and loads `~/.vibe/AGENTS.md` as instructions for every
workspace. The Vibe CLI and Vibe Desktop both read these files. None of
this was recorded in this repository before (see `research.md`).

## Introduction

This specification adds Vibe to `mmhmem setup` as a seventh tool with two
features: shared memory (the server element in Vibe's settings file) and
agent instructions (mmhmem's delimited section in Vibe's user instruction
file). It covers detection, the install, the update and re-run, the
functional check, removal, the user-facing text and the documentation.

## Boundary Context

- **In scope:** the Vibe entry on the tools screen and its two features;
  the two files setup changes for Vibe; detection of Vibe; the functional
  check for Vibe; the defaults switched on when the user ticks Vibe;
  removal; the setup text and the documentation about Vibe; the array
  element editor and record/drift support Vibe's element needs; tests
  that prove all of this.
- **Out of scope:** a read-routing hook for Vibe (its hook contract is
  not researched against mmhmem's read hook); the memory guide skill and
  the recap command for Vibe (not asked for); servers a Vibe plugin adds
  through its own `mcp.json`; moving Vibe's home with `VIBE_HOME` (the
  override is honoured where setup reads paths, nothing else); the plugin
  bundle under `plugins/`; any other tool's integration.
- **Adjacent expectations:** the safe-write foundation, install record,
  review screen, update and removal flows of `reliable-installers` keep
  working unchanged and are reused; the server element and the
  instruction section are the same ones the other tools get; the
  project's release pipeline publishes the resulting binary.

## Requirements

### Requirement 1: Vibe is registered where it loads servers

**Objective:** As a user who selects Vibe in setup, I want mmhmem to
appear among Vibe's servers after setup finishes, so that I add nothing
by hand.

#### Acceptance Criteria

1. When the user selects Vibe with shared memory, setup shall register mmhmem in the settings file Vibe loads its servers from, without any manual step.
2. When setup changes that file, it shall change only mmhmem's element and keep every other server, key and the file's formatting unchanged, with the same backup, validation and atomic-write guarantees as for the other tools.
3. If the settings file does not exist yet, then setup shall create it with only the mmhmem element.
4. The mmhmem element shall name mmhmem, use the stdio transport, and start the installed binary with the `stdio` argument, in a form Vibe starts verbatim.
5. The setup review shall not show the contents of that settings file, because it can hold other servers' secrets.
6. While an existing settings file is changed, setup shall keep its permissions as they are.

### Requirement 2: Global instructions for Vibe

**Objective:** As a user who selects Vibe, I want Vibe to be told how to
use the shared memory in every workspace, so that it actually uses mmhmem.

#### Acceptance Criteria

1. When the user selects Vibe with agent instructions, setup shall add mmhmem's marked section to the instruction file Vibe loads for every workspace.
2. If that file does not exist yet, then setup shall create it with only mmhmem's section; otherwise it shall keep everything else in the file unchanged.
3. When setup runs again and the section is already the one it would write, setup shall leave the file as it is.
4. If the user ticks Vibe on the tools screen, then setup shall switch on shared memory and agent instructions by default.
5. If the section's markers in that file are repeated or not closed, then setup shall skip Vibe and name the file, rather than guess.

### Requirement 3: Detection reflects the installed Vibe

**Objective:** As a user, I want the tools screen to tick Vibe exactly
when Vibe is installed, so that I am neither offered it by mistake nor
without it.

#### Acceptance Criteria

1. When Vibe's own folders or settings files exist in the user's home folder, or the `vibe` program is on `PATH`, setup shall report Vibe as installed.
2. If none of them exists, then setup shall report Vibe as not installed and say so in the same words as for the other tools.
3. While it detects Vibe, setup shall run the `vibe` program only with `--version`, which prints the version and exits; nothing else of Vibe is started.

### Requirement 4: The functional check reads what Vibe reads

**Objective:** As a user, I want "pass" for Vibe to mean Vibe can start
and use mmhmem, so that the result list is trustworthy.

#### Acceptance Criteria

1. When checking Vibe, setup shall read the mmhmem registration back from the file Vibe loads, not from setup's own plan, and shall start exactly that command for the handshake.
2. If mmhmem is switched off in Vibe's settings, either its element alone (`disabled`) or all servers together (`enable_mcp`), then the check shall fail and say that mmhmem is switched off.
3. When the check for Vibe has started mmhmem, the result shall also say that Vibe itself was not asked because it has no command for it, and that only the settings file was checked.
4. If the check fails for Vibe after its files were changed, then setup shall restore the original files and say that it did, as for the other tools.

### Requirement 5: Change and removal

**Objective:** As a user, I want to switch one Vibe feature off or remove
mmhmem completely without losing anything of my own, so that I stay in
control.

#### Acceptance Criteria

1. When the user switches one Vibe feature off, setup shall take out only that feature's entry and keep the other.
2. When the user removes mmhmem, setup shall take mmhmem's element out of Vibe's settings file and its section out of the instruction file, leaving every other server, the rest of both files and the file's formatting unchanged.
3. mmhmem's element goes whole, the way Vibe's own `vibe mcp remove` takes it: Vibe refuses its whole settings file while any one element is invalid, so a shell of the element without its `transport` and `command` would break Vibe's startup, and keys the user set inside mmhmem's own element go with it.
4. If a removal leaves a file empty that setup created, then setup shall delete that file.
5. When setup runs again on an unchanged install, then it shall plan no change for Vibe.
6. Keys the user adds inside mmhmem's element shall not count as drift while the element is installed.

### Requirement 6: Guidance tells the truth

**Objective:** As a user reading the README, the installation guide or
the setup screens, I want the Vibe text to match what setup does.

#### Acceptance Criteria

1. The README and the installation guide shall name Vibe among the tools, say which files setup changes for it, that both Vibe apps read them, and that only a new session is left.
2. When setup finishes for Vibe, the only step left for the user shall be to start a new Vibe session.
3. The project's recorded agent facts shall state the confirmed Vibe settings locations and server-element rules with their sources and the version they were confirmed against.
4. The manual example the installation guide points to for Vibe shall be a valid settings file content for that file.

### Requirement 7: Existing installs are offered Vibe by the update

**Objective:** As a user with mmhmem already set up from an earlier
release, I want the update to a release that supports Vibe to offer Vibe
to me, so that I do not have to know to look for it.

#### Acceptance Criteria

1. Every run that follows an update (the restarted run, the update that needs no restart, and the install command run again on an installed system) shall offer a tool that is installed, unrecorded and first offered by a release later than the one updated from, with its default features and as a reviewed change.
2. Vibe shall first be offered by the release this work ships in.
3. Only that update offers the tool, so one the user switched off is not offered again.
