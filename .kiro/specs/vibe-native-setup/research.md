# Research: Vibe (the Vibe CLI and Vibe Desktop)

Confirmed against Vibe 3.2.3, the version installed on the research
machine, on 2026-12-08: the runtime's own Python sources under
`…/site-packages/vibe/` (read as text), its printed help
(`vibe --version`, `vibe mcp --help`) and the product's own user-facing
skill text shipped inside that runtime. Nothing here is from a forum or a
blog. Where a fact is Desktop-specific the source could not be read (the
Desktop app is not installed here); those facts are marked and rest on the
runtime's own user-facing text, which describes both apps.

## 1. One home for two apps

- The Vibe home is `~/.vibe`, overridable with the `VIBE_HOME` environment
  variable
  (`vibe/core/paths/_vibe_home.py`: `VIBE_HOME = GlobalPath(get_vibe_home)`).
- All user-level configuration lives there: `config.toml`,
  `hooks.toml`, `.env`, `vibehistory`, `trusted_folders.toml`, `cache.toml`,
  `agents/`, `prompts/`, `skills/`, `logs/vibe.log` (the main log file).
- The same agent and app server run behind the Vibe CLI, Vibe Desktop and
  editors through ACP; the runtime's user-facing text describes `VIBE_HOME`
  as "the user's Vibe home directory" without splitting it per app, and
  Desktop's sessions read the same `config.toml` (Desktop's own settings
  take precedence per key). One integration over `~/.vibe` therefore
  serves the CLI and the Desktop; no second config surface was found.
- At startup Vibe creates the home owner-only and seeds
  `~/.vibe/vibehistory` ("Both entrypoints (CLI and ACP) call this before
  anything else writes under the home", `bootstrap_vibe_home`), and writes
  `~/.vibe/logs/vibe.log`. `~/.vibe/config.toml` is created on the first
  saved setting ("Optional user configuration, created on first saved
  setting"). These are the marks detection can use: `logs`, `vibehistory`,
  `config.toml`, `trusted_folders.toml`, and `~/.vibe/AGENTS.md`.

## 2. The program and its safe commands

- The CLI is `vibe` on `PATH`. `vibe --version` prints `vibe 3.2.3` and
  exits: safe to run, unlike a bare `vibe`, which opens the terminal app.
- `vibe mcp` manages MCP servers "without starting a session":
  subcommands `add` and `remove` only. **There is no `vibe mcp list`**
  (`unrecognized subcommand 'list'`, confirmed by running it), and the
  in-session `/mcp` browser cannot be driven headlessly. So the functional
  check can read Vibe's config file but cannot ask Vibe for its servers —
  the same shape as ZCode, whose check says so in a note.
- `vibe mcp remove <name>` removes a server's whole entry by its `name`
  key from the user configuration (`core/config/mcp_servers.py`
  `remove_mcp_server`: keep every element whose name differs).

## 3. Where servers live: `[[mcp_servers]]` in `~/.vibe/config.toml`

- The config file is TOML. MCP servers are the array of tables
  `[[mcp_servers]]`, each element an object with `name` (required) and a
  `transport` discriminator (`core/config/models.py`, `MCPServer =
  Annotated[MCPHttp | MCPStreamableHttp | MCPStdio,
  Field(discriminator="transport")]`).
- A stdio element (`MCPStdio`, `_MCPBase`): `name` (required string,
  normalised to `[A-Za-z0-9_-]`), `transport` (required,
  `Literal["stdio"]`), `command` (`str | list[str]`, required), `args`
  (`list[str]`, default `[]`), `env` (`dict[str, str]`, default `{}`),
  `cwd` (`str | None`), `prompt`, `startup_timeout_sec` (default 10.0),
  `tool_timeout_sec` (default 60.0), `sampling_enabled` (default false),
  `disabled` (default false) and `disabled_tools` (default `[]`).
- **Unknown keys inside an element are ignored**, not fatal
  (`_MCPBase` is a plain pydantic model, extras ignored; only the nested
  `MCPStaticAuth` forbids extras). This is the opposite of ZCode's strict
  per-entry schema.
- A **string** `command` is split like a shell line at runtime —
  `shlex.split` on POSIX, with backslashes kept literal on Windows
  (`MCPStdio::argv`, `_split_command`). A **list** `command` is used
  verbatim. So a path with spaces cannot be written as one string; the
  list form is the only form that always starts the right program.
- `vibe mcp add NAME --transport stdio --command COMMAND` builds
  `MCPStdio` with the command as given and serialises with
  `model_dump(mode="json", exclude_none=True, exclude_defaults=True)`;
  the element is appended to the `mcp_servers` list.
- Two switches matter for the check:
  - per element: `disabled = true` hides all of that server's tools
    (`_MCPBase.disabled`: "Disable all tools from this MCP server.");
  - global: `enable_mcp = false` stops every server from loading
    (`vibe_schema.py` `enable_mcp: bool = True`; `mcp_servers.py`
    refuses adds/removes while it is off, and the tools manager loads no
    server "if not self._config.enable_mcp").
- A bad element breaks the whole config: `mcp_servers` is one validated
  list in `VibeConfigSchema`, so an element missing `transport` or
  `command` fails the schema and Vibe refuses the entire file. A removal
  must not leave such a shell behind (see design.md).

## 4. Where instructions live: `~/.vibe/AGENTS.md`

- Vibe loads `~/.vibe/AGENTS.md` as the user-level instructions at startup
  ("At startup, Vibe loads `~/.vibe/AGENTS.md` and every `AGENTS.md` from
  the project root up through the trust chain";
  `core/system_prompt.py`: the user doc is "the user-level doc from
  `$VIBE_HOME/AGENTS.md`", rendered under "## User instructions").
- The file is Markdown with no schema; the other agents' delimited
  `routing` section fits unchanged.

## 5. What Vibe does not have (for this spec)

- No read-routing hook is installed: Vibe has a hook system
  (`~/.vibe/hooks.toml`, `session_start`, `pre_tool`, `post_tool`, ...),
  but the mmhmem read hook's contract (answer a file read in the agent's
  place) is not researched against it, so Vibe gets the two ZCode features
  only: the server entry and the instructions. The instructions are what
  tell it to use mmhmem.
- The memory guide skill and the recap command are not asked for and not
  installed (Vibe would take a skill from `~/.vibe/skills/`; out of
  scope here, as for ZCode).
- No shared fallback server file: Vibe reads servers only from its own
  config (plus plugin `mcp.json` files, which are additive), so there is
  no ZCode-style fallback guard to respect.

## 6. Re-check on these changes

- A Vibe release that moves `config.toml` or `AGENTS.md` out of
  `VIBE_HOME`, renames `mcp_servers`, changes the `MCPStdio` schema, or
  adds a `vibe mcp list`-style command (`core/config/mcp_servers.py`,
  `core/config/models.py`, `core/system_prompt.py`).
- A request for a Vibe read-routing hook, skill or recap command.
