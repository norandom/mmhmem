# Research & Design Decisions

## Summary
- **Feature**: `zcode-native-setup`
- **Discovery Scope**: Extension (one more agent inside the existing `mmhmem setup` architecture)
- **Key Findings**:
  - ZCode (the Z.ai coding agent, desktop app 4.2.0) loads its user settings
    from `~/.zcode/cli/config.json`, MCP servers from `mcp.servers.<name>` in
    that file, and its user instructions from `~/.zcode/AGENTS.md`.
  - A server entry is validated against a **strict schema**: one unknown key
    and ZCode skips that server with only a warning in its log. The entry
    mmhmem writes (`type`, `command`, `args`) is entirely inside the schema.
  - The `zcode` program is the desktop app itself. `zcode --version`,
    `zcode --help` and `zcode mcp --help` each opened the app window instead
    of printing anything. Setup must never start it, so detection works from
    ZCode's own folders and the check cannot ask ZCode itself.
  - ZCode reads the shared `~/.agents/mcp.json` **only while**
    `~/.zcode/cli/config.json` lists no server. The first server mmhmem adds
    to ZCode's own settings would make ZCode stop loading that file.

## Research Log

### Where ZCode reads its settings, servers and instructions
- **Context**: the requester asked for ZCode support (its server entry and
  its global instructions) on 2026-12-08. Nothing in this repository recorded
  ZCode's file layout.
- **Sources Consulted** (all on 2026-12-08):
  - The bundled configuration guide of the installed ZCode:
    `~/.zcode/cli/plugins/cache/zcode-plugins-official/zcode-guide/0.3.0/skills/zcode-configuration-guide/SKILL.md`
    and `.../diagnosing-mcp/SKILL.md`.
  - The installed app's own runtime, read as text and never started:
    `resources/glm/zcode.cjs` inside the AppImage
    (`/tmp/.mount_ZCode-*/resources/glm/zcode.cjs`; 16 MB; its
    `.node-bundle-meta.json` says `apps/zcode-cli/packages/cli/dist/zcode.cjs`,
    runtime `electron-node`). App version 4.2.0 (log line
    `[arms] electron initialized env=prod version=4.2.0`; the AppImage is
    `ZCode-4.2.0-linux-x64.AppImage`); the agent runtime's own version string
    is `0.13.3` (`m6r.version`).
  - A listing of `~/.zcode` on the research machine.
- **Findings** (function names are the runtime's own, as minified):
  - **Home**: `~/.zcode` (default `storage.dir: "~/.zcode"`; `aZs` takes the
    home from `HOME`, then `USERPROFILE`). The folder can be moved with
    `storage.dir` in the settings file; that case is not handled here.
  - **User settings file**: `~/.zcode/cli/config.json`
    (`nativeConfigDir: ".zcode/cli"`, `nativeConfigFileName: "config.json"`;
    `xAo = "~/.zcode/cli"`, `kAo = "config.json"`; `Gke` "loadFileConfig"
    joins them). It is read with a plain `JSON.parse` of the UTF-8 text:
    no comments, no trailing comma, no byte-order mark. A file that does not
    parse is reported as an invalid config file and its settings are not used.
  - **MCP servers**: `mcp.servers.<name>` in that file (default
    `mcp: {servers: {}}`). Same-named servers: a user entry overrides a
    workspace entry.
  - **User instructions**: `~/.zcode/AGENTS.md` (`sZs`
    "findDefaultUserInstructionFile" joins the home, `.zcode` and
    `AGENTS.md`, and requires a file). It must exist to be read; nothing is
    created for the user. Only its first 100 KiB are loaded (`QKs = 100*1024`).
    ZCode loads it first, then the workspace's own `AGENTS.md` (searched from
    the working folder up to the project root), so a workspace can narrow it.
  - **Other places, not used by this spec**: skills in `~/.zcode/skills/` and
    `~/.agents/skills/`; commands in `~/.zcode/commands/` and
    `~/.agents/commands/`; hooks under `hooks` in the settings file (they run
    only with `hooks.enabled: true`); plugins.
- **Implications**: Setup edits `~/.zcode/cli/config.json` as a managed JSON
  entry and `~/.zcode/AGENTS.md` as the delimited section it already writes
  for OpenCode and Claude Code.

### The server entry schema is strict
- **Context**: Req 1 needs an entry ZCode accepts.
- **Sources Consulted**: `yAo` (the entry validator), `ODa`/`DDa`/`MDa` (the
  stdio, http and sse shapes), `PPn` (the keys every shape shares), `JDa`
  (the preprocessing of older key names) and `YDa` (what happens to an entry
  that fails) in `zcode.cjs`; the configuration guide, section 2.
- **Findings**:
  - A `stdio` entry may hold exactly: `type` (`"stdio"`), `command` (a
    non-empty string), `args` (an array of strings), `cwd`, `env` (strings),
    and the shared keys `enabled`, `timeoutMs`, `alwaysLoad`, `isolation`,
    `protocolVersion`. The shape is `.strict()`.
  - An entry with any other key fails validation and **is dropped**: `YDa`
    keeps only the entries whose `safeParse` succeeds and adds a
    `config_mcp_server_invalid` warning naming the key. The server then does
    not exist for ZCode, and nothing on screen says why.
  - Older key names are translated when the runtime reads the file itself
    (`JDa`): `environment` becomes `env`, `enable` becomes `enabled`,
    `remote` becomes `http`, `http_headers` becomes `headers`; `timeout` and
    `startup_timeout_sec` are discarded. The guide warns that the desktop
    app's own session creation may skip part of that translation, so files
    should use the current names only.
  - When `type` is missing it is inferred: a `command` means `stdio`, a `url`
    means `http`.
  - `command` is one string and `args` an array. The OpenCode form
    (`command: ["npx", "-y", ...]`) is wrong here and makes the Settings
    page fail with `command.trim is not a function`.
  - mmhmem's entry, `{"type": "stdio", "command": <program>, "args":
    ["stdio"]}`, uses three keys that are all in the schema. mmhmem never
    writes any other.
- **Implications**: The managed keys are `type`, `command` and `args`. Keys
  the user adds inside mmhmem's entry are left alone, as for every agent. The
  check does not try to validate the entry against ZCode's schema: the list
  of accepted keys belongs to ZCode and will change; a stale list in mmhmem
  could report a working entry as broken and undo a good install.

### ZCode's own writes to the settings file
- **Context**: should a file setup creates look and be protected like the ones
  ZCode writes?
- **Sources Consulted**: `oMa` "persistPluginConfigMigration" in `zcode.cjs`.
- **Findings**: ZCode rewrites the settings file through a temporary file
  in the same folder, with `JSON.stringify(config, null, 2)` and a final
  newline, mode `384` (= `0600`, owner only), then a rename. The file can
  hold other servers' `env` and `headers`, OAuth client secrets and plugin
  options.
- **Implications**: The diff of that file is hidden on the review screen, as
  for `~/.claude.json`. An existing file keeps its permissions. A new file is
  written by mmhmem's usual atomic write, which already gives a new file mode
  `0600` on Linux and macOS (`fsx.rs`).

### `zcode` is the desktop app, not a command-line tool
- **Context**: every other agent's check asks the agent's own command
  (`claude mcp get`, `codex mcp list`, `opencode mcp list`, `agy mcp list`).
- **Sources Consulted**: `zcode --version`, `zcode --help` and
  `zcode mcp --help` on the research machine (each wrapped in a 20-second
  timeout); the AppImage's `AppRun` script; the runtime's command list in
  `zcode.cjs` (`help`, `version`, `app-server`, `agent-server`, `doctor`,
  `login`, `logout`, `commands`, `plugin`, `skills`, `tui`, and `--prompt`);
  `q5s`, which lets only `--prompt`, `--target`, `tui`, `app-server`,
  `agent-server`, `login` and `logout` through to the runtime.
- **Findings**:
  - All three calls started the desktop app (new `main` processes that
    registered the `zcode://` protocol, checked for updates and printed log
    lines to stderr). None printed a version or a help text. They were ended
    by their timeouts; the user's own ZCode session was not touched.
  - The runtime has no `mcp` subcommand at all (`mcp list` and `mcp add` do
    not occur in `zcode.cjs`).
  - The `zcode` program is on `PATH` only inside a session ZCode started
    (the AppImage's own mount folder). In an ordinary terminal it is not.
- **Implications**: Detection never starts a program. The check reads the
  settings file, starts the command it names and says that ZCode itself was
  not asked.

### The shared fallback file
- **Context**: the guide says `.agents/mcp.json` is a compatibility fallback
  for MCP servers. What happens to it when mmhmem writes ZCode's own file?
- **Sources Consulted**: `pjo` (the "MCP configuration" source) and `lyi`
  (`fallbackPaths`) in `zcode.cjs`; the guide's MCP section.
- **Findings**:
  - For each settings file, when its `mcp.servers` has **no key at all**
    (missing, or an empty object), ZCode reads the fallback file of that
    scope instead: `~/.agents/mcp.json` for the user scope, and
    `<project>/.agents/mcp.json` for `<project>/.zcode/config.json`.
    The fallback uses a top-level `mcpServers` key and the same strict entry
    schema.
  - So the moment ZCode's own settings file lists one server, the fallback
    file stops being read. Other servers defined only there vanish from
    ZCode. ZCode's own Settings page has the same effect when it adds a
    server.
  - The research machine has no `~/.agents/mcp.json`.
- **Implications**: Adding mmhmem is safe unless ZCode is reading that
  fallback file right now with servers in it. In that case setup skips ZCode
  and names both files and the number of servers, instead of silently hiding
  them. Moving another tool's servers into ZCode's settings file is not
  mmhmem's to do.

### The global MCP switch
- **Context**: can ZCode hold mmhmem's entry and still not load it?
- **Sources Consulted**: `pjo` and `tyi` in `zcode.cjs`; the diagnosing guide,
  pitfalls 5 and 10.
- **Findings**: `features.mcp` (default `true`) in the merged settings
  decides `mcp.enabled`; when it is `false` no configured server is used and
  the Settings page shows each as `disabled`. An entry can also be switched
  off alone with `enabled: false`.
- **Implications**: The registration reader honours `enabled`. The check
  reads `features.mcp` from the settings file and fails when it is `false`,
  so "pass" keeps meaning that ZCode can use mmhmem.

### What the research machine shows
- **Context**: detection needs ZCode's own folders.
- **Sources Consulted**: `find ~/.zcode -maxdepth 2` on 2026-12-08.
- **Findings**: `~/.zcode/` holds `backup/`, `cli/` (`db/`, `exec/`, `log/`,
  `memory-diagnostics/`, `node-fallback/`, `plugins/`, `rollout/`),
  `plugin-workspace/`, `preinstalled-tools/`, `v2/` (the desktop app's own
  files, among them its credentials), and `workspace/`. There was no
  `~/.zcode/cli/config.json` and no `~/.zcode/AGENTS.md` until the first
  settings change. The app also registers
  `~/.local/share/applications/zcode.desktop` on Linux.
- **Implications**: Detection accepts the `cli` folder, the `v2` folder, or
  either of the two files setup writes. The `v2` folder holds ZCode's
  credentials and is only listed as a path, never opened.

## Architecture Pattern Evaluation

| Option | Description | Strengths | Risks / Limitations | Notes |
|--------|-------------|-----------|---------------------|-------|
| A. One more agent module (chosen) | `zcode.rs` implements the existing `Agent` trait: detect, plan, remove, check | Same record, review, backup, rollback and check as the other five tools; no new mechanism | Only the features ZCode's files can carry | Mirrors `antigravity.rs` |
| B. A ZCode plugin | Ship a `.zcode-plugin` with the server and the instructions | Distributed through ZCode's marketplace | Needs a marketplace, signing and a release route this project does not have; the plugin cache format is not documented | Not attempted; the marketplace manifests under `plugins/` stay as they are |
| C. Write through a ZCode command | `zcode mcp add` as for `claude mcp add` | ZCode's own formatting | No such command exists, and starting `zcode` opens the app | Rejected |

## Design Decisions

### Decision: `mcp.servers.mmhmem` with `type`, `command` and `args`
- **Context**: Req 1.
- **Alternatives Considered**:
  1. `command` and `args` only, letting ZCode infer the type.
  2. `command` and `args` with `type: "stdio"`.
- **Selected Approach**: Option 2. All three keys are managed.
- **Rationale**: The current name of every field is what the guide
  recommends for files the desktop app reads. An explicit type cannot be
  misread.
- **Trade-offs**: One more managed key than Antigravity's entry; nothing else.
- **Follow-up**: None.

### Decision: Agent instructions are on by default for ZCode
- **Context**: the requester asked for the server entry *and* the global
  instructions. ZCode has no read-routing hook in this spec.
- **Alternatives Considered**:
  1. Shared memory only, as for the other tools (their instructions are
     opt-in because the hook already routes reads).
  2. Shared memory and agent instructions.
- **Selected Approach**: Option 2, through a new `Agent::default_features`
  with the old rule as its default (shared memory, plus the hook where the
  agent has one).
- **Rationale**: For ZCode the instructions are the only thing that tells the
  agent to use `smart_read`, so ticking ZCode should install both. Each agent
  now states its own defaults instead of the menu guessing from its feature
  list.
- **Trade-offs**: One small trait method. The other tools keep exactly their
  present defaults.
- **Follow-up**: None.

### Decision: Skip ZCode rather than hide the fallback servers
- **Context**: Req 4.
- **Alternatives Considered**:
  1. Write the entry and put a warning in the review line.
  2. Write mmhmem into `~/.agents/mcp.json` instead.
  3. Copy the fallback servers into ZCode's settings file.
  4. Skip ZCode with an `AgentProblem` naming both files.
- **Selected Approach**: Option 4.
- **Rationale**: Option 1 lets a click hide a user's servers. Option 2 writes
  a file other tools share, and the entry would stop loading as soon as
  ZCode's own file gains a server. Option 3 moves other tools' secrets
  between files. Option 4 writes nothing and says exactly what to do, as the
  duplicate-entry and several-profiles problems already do.
- **Trade-offs**: A user whose ZCode reads the fallback file must move those
  servers first (ZCode's Settings → MCP page writes the settings file).
- **Follow-up**: None.

### Decision: No command step, one extra settings step
- **Context**: Req 5.
- **Alternatives Considered**:
  1. Only the file and the handshake.
  2. Also read `features.mcp` from the settings file and fail when it is
     `false`.
- **Selected Approach**: Option 2, as the config-load step.
- **Rationale**: ZCode cannot be asked, but one thing in its settings file
  decides whether it uses any server. Checking it keeps "pass" true to its
  meaning.
- **Trade-offs**: A false `features.mcp` fails the check after the files were
  written, so they are restored and the user switches it on first. The same
  happens for an entry switched off with `enabled: false`.
- **Follow-up**: None.

## Risks & Mitigations
- ZCode changes its file layout in a later version — the research names the
  functions and paths to re-check; a missing or renamed file fails the
  registration step with the usual reason, never with file text.
- ZCode widens its entry schema — no effect: mmhmem's three keys are the
  documented ones, and mmhmem does not validate the schema.
- A user's settings file holds comments or a byte-order mark — ZCode itself
  cannot read such a file; mmhmem's editor keeps the file's dialect and never
  reformats it, so the situation is neither caused nor hidden by setup.
- The user instruction file grows past 100 KiB — ZCode reads only its first
  100 KiB. mmhmem's section is 17 lines and is appended at the end; a very
  long file could cut it off. Not handled; the guide does not say the limit is
  surfaced.
- Windows and macOS were not available for this research — the paths follow
  the runtime's own `HOME`/`USERPROFILE` rule and the tests run on all three
  OS rules; the live validation covers Linux only.

## References
- Installed ZCode 4.2.0 (Linux AppImage), `resources/glm/zcode.cjs` — read as
  text on 2026-12-08; every finding above names the function it comes from.
- ZCode configuration guide, plugin `zcode-guide` 0.3.0:
  `~/.zcode/cli/plugins/cache/zcode-plugins-official/zcode-guide/0.3.0/skills/zcode-configuration-guide/SKILL.md`.
- ZCode MCP diagnosis guide, same plugin: `.../skills/diagnosing-mcp/SKILL.md`.
- This repository: `.kiro/specs/antigravity-native-setup/` (the pattern for a
  new agent), `src/setup/agents/mod.rs` (the `Agent` trait),
  `src/setup/edit/markdown.rs` (the delimited section).
