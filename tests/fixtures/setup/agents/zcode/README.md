# ZCode 4.2.0 settings shapes

Hand-written golden inputs for the setup plan tests of
`src/setup/agents/zcode_tests.rs`, in the shape ZCode 4.2.0 reads and writes
(`zcode-native-setup/research.md`, confirmed 2026-12-08). They are not
captures: ZCode's settings file did not exist on the research machine until
the first settings change, and it can hold secrets.

- `config-other-servers.json`: `~/.zcode/cli/config.json` as ZCode writes it
  (two-space indent, sorted keys, a final newline) with two other servers —
  one `http` with an `Authorization` header, one `stdio` with an `env` value,
  both `<redacted>` — and unrelated settings (`features`, `permission`,
  `plugins`, `storage`). mmhmem must add only `mcp.servers.mmhmem`.
- `agents-md-other-notes.md`: `~/.zcode/AGENTS.md` with the user's own notes
  and no final newline, so the plan tests cover the newline mmhmem adds
  before its section.

ZCode checks each server against a strict list of keys and skips the server
on any other key. A `stdio` entry may hold `type`, `command`, `args`, `cwd`,
`env`, `enabled`, `timeoutMs`, `alwaysLoad`, `isolation` and
`protocolVersion`; the fixture uses only these.
