# Vibe 3.2.3 settings shapes

Hand-written golden inputs for the setup plan tests of
`src/setup/agents/vibe_tests.rs`, in the shape Vibe 3.2.3 reads and writes
(`vibe-native-setup/research.md`, confirmed 2026-12-08). They are not
captures: the research machine's own `config.toml` can hold secrets, and
Vibe writes the file itself (through its config orchestrator) rather than
in one fixed layout, so this file sticks to the shapes its sources
accept.

- `config-other-servers.toml`: `~/.vibe/config.toml` with a top-level
  setting (`active_model`), two other servers — one `streamable-http`
  with an OAuth auth block, one `stdio` with a string `command`, an `env`
  value, both `<redacted>` — and comments. mmhmem must add only its own
  `[[mcp_servers]]` element, named `mmhmem`.
- `agents-md-other-notes.md`: `~/.vibe/AGENTS.md` with the user's own
  notes and no final newline, so the plan tests cover the newline mmhmem
  adds before its section.

Vibe takes its servers from the `[[mcp_servers]]` array of tables, each
element an object with a required `name` and a `transport` discriminator;
unknown keys inside an element are ignored (`core/config/models.py`,
`MCPStdio`), which is why the fixture's elements also carry keys mmhmem
never writes.
