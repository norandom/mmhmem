# Requirements Document

## Project Description (Input)

The requester uses ZCode, the Z.ai coding agent, together with the tools
`mmhmem setup` already configures (Claude Code, Claude Desktop, Codex,
OpenCode, Antigravity). On 2026-12-08 they asked for two things to be added
so ZCode can use mmhmem: its Model Context Protocol server entry and its
global instructions.

ZCode is a desktop application. It keeps its user settings in
`~/.zcode/cli/config.json`, takes its Model Context Protocol servers from
`mcp.servers` in that file, and loads `~/.zcode/AGENTS.md` as instructions
for every workspace. None of this was recorded in this repository before
(see `research.md`).

## Introduction

This specification adds ZCode to `mmhmem setup` as a sixth tool with two
features: shared memory (the server entry in ZCode's settings file) and
agent instructions (mmhmem's delimited section in ZCode's user instruction
file). It covers detection, the install, the update and re-run, the
functional check, removal, the user-facing text and the documentation.

## Boundary Context

- **In scope:** the ZCode entry on the tools screen and its two features;
  the two files setup changes for ZCode; detection of ZCode; the functional
  check for ZCode; the defaults switched on when the user ticks ZCode;
  removal; the setup text and the documentation about ZCode; tests that
  prove all of this.
- **Out of scope:** a read-routing hook for ZCode (its hook contract is not
  researched); the memory guide skill and the recap command for ZCode (not
  asked for); servers shared with other tools through `~/.agents/mcp.json`
  or a workspace's own ZCode settings; moving ZCode's home with
  `storage.dir`; the plugin bundle under `plugins/`; any other tool's
  integration.
- **Adjacent expectations:** the safe-write foundation, install record,
  review screen, update and removal flows of `reliable-installers` keep
  working unchanged and are reused; the server entry and the instruction
  section are the same ones the other tools get; the project's release
  pipeline publishes the resulting binary.

## Requirements

### Requirement 1: ZCode is registered where it loads servers

**Objective:** As a user who selects ZCode in setup, I want mmhmem to appear
among ZCode's servers after setup finishes, so that I add nothing by hand.

#### Acceptance Criteria

1. When the user selects ZCode with shared memory, setup shall register mmhmem in the settings file ZCode loads its servers from, without any manual step.
2. When setup changes that file, it shall change only the mmhmem entry and keep every other server, key and the file's formatting unchanged, with the same backup, validation and atomic-write guarantees as for the other tools.
3. If the settings file does not exist yet, then setup shall create it with only the mmhmem entry.
4. The mmhmem entry shall use only settings ZCode accepts, so that ZCode does not skip the server.
5. The setup review shall not show the contents of that settings file, because it can hold other servers' secrets.
6. While an existing settings file is changed, setup shall keep its permissions as they are.

### Requirement 2: Global instructions for ZCode

**Objective:** As a user who selects ZCode, I want ZCode to be told how to
use the shared memory in every workspace, so that it actually uses mmhmem.

#### Acceptance Criteria

1. When the user selects ZCode with agent instructions, setup shall add mmhmem's marked section to the instruction file ZCode loads for every workspace.
2. If that file does not exist yet, then setup shall create it with only mmhmem's section; otherwise it shall keep everything else in the file unchanged.
3. When setup runs again and the section is already the one it would write, setup shall leave the file as it is.
4. If the user ticks ZCode on the tools screen, then setup shall switch on shared memory and agent instructions by default.
5. If the section's markers in that file are repeated or not closed, then setup shall skip ZCode and name the file, rather than guess.

### Requirement 3: Detection reflects the installed ZCode

**Objective:** As a user, I want the tools screen to tick ZCode exactly when
ZCode is installed, so that I am neither offered it by mistake nor without it.

#### Acceptance Criteria

1. When ZCode's own folders or settings files exist in the user's home folder, setup shall report ZCode as installed.
2. If none of them exists, then setup shall report ZCode as not installed and say so in the same words as for the other tools.
3. While it detects ZCode, setup shall never start the ZCode program, because starting it opens the desktop application.

### Requirement 4: Other servers keep working

**Objective:** As a user whose ZCode takes its servers from a shared file for
several tools, I want setup not to break them, so that adding mmhmem costs me
nothing else.

#### Acceptance Criteria

1. If ZCode takes its servers from that shared file because its own settings file lists none, and that shared file holds at least one server, then setup shall skip ZCode, write nothing for it and give a reason that names both files and the number of servers.
2. When ZCode's own settings file already lists a server, or the shared file holds none, setup shall register mmhmem without regard to the shared file.
3. If the shared file cannot be read or is not valid, then setup shall register mmhmem as usual.

### Requirement 5: The functional check reads what ZCode reads

**Objective:** As a user, I want "pass" for ZCode to mean ZCode can start and
use mmhmem, so that the result list is trustworthy.

#### Acceptance Criteria

1. When checking ZCode, setup shall read the mmhmem registration back from the file ZCode loads, not from setup's own plan, and shall start exactly that command for the handshake.
2. If mmhmem is switched off in ZCode's settings, either its entry alone or all servers together, then the check shall fail and say that mmhmem is switched off.
3. When the check for ZCode has started mmhmem, the result shall also say that ZCode itself was not asked because it has no command for it, and that only the settings file was checked.
4. If the check fails for ZCode after its files were changed, then setup shall restore the original files and say that it did, as for the other tools.

### Requirement 6: Change and removal

**Objective:** As a user, I want to switch one ZCode feature off or remove
mmhmem completely without losing anything of my own, so that I stay in
control.

#### Acceptance Criteria

1. When the user switches one ZCode feature off, setup shall take out only that feature's entry and keep the other.
2. When the user removes mmhmem, setup shall take mmhmem's keys out of ZCode's settings file and its section out of the instruction file, leaving the rest of both files unchanged.
3. If a removal leaves a file empty that setup created, then setup shall delete that file.
4. Keys the user added inside mmhmem's server entry shall survive a removal, and so shall the entry while it still holds such a key.
5. When setup runs again on an unchanged install, then it shall plan no change for ZCode.

### Requirement 7: Guidance tells the truth

**Objective:** As a user reading the README, the installation guide or the
setup screens, I want the ZCode text to match what setup does.

#### Acceptance Criteria

1. The README and the installation guide shall name ZCode among the tools, say which files setup changes for it and that only a new session is left.
2. When setup finishes for ZCode, the only step left for the user shall be to start a new ZCode session.
3. The project's recorded agent facts shall state the confirmed ZCode settings locations and server-entry rules with their sources and the version they were confirmed against.
4. The manual example the installation guide points to for ZCode shall be a valid settings file content for that file.

### Requirement 8: Existing installs are offered ZCode by the update

**Objective:** As a user with mmhmem already set up from an earlier release,
I want the update to a release that supports ZCode to offer ZCode to me, so
that I do not have to know to look for it.

#### Acceptance Criteria

1. When the run an update starts finds a tool that is installed on this
   computer, is not in the install record and is first offered by a release
   later than the one updated from, then it shall plan that tool with its
   default features and show the changes in the review.
2. The recorded tools shall keep their recorded choices; nothing else shall
   change.
3. A tool that is recorded, not installed, or already known by the release
   updated from shall not be offered.
4. The README and the installation guide shall say that the update offers a
   tool the new version supports for the first time.

_Added on 2026-12-08 after the owner updated an existing install to v1.2.0:
the update kept the recorded tools only, so ZCode, installed and detected,
was never offered._
