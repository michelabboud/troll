# troll plugin for Codex

Before running `troll setup codex`, use the directory rules in
`troll --llm-guide --full` to locate the marketplace for your account.
Review the following five paths relative to that directory and preserve
local edits. Setup rejects symlinks in the package tree and requires
regular files at existing destinations.

- `.agents/plugins/marketplace.json`
- `integrations/codex/.codex-plugin/plugin.json`
- `integrations/codex/.mcp.json`
- `integrations/codex/skills/troll/SKILL.md`
- `integrations/codex/README.md` (this file)

Once the paths are confirmed, `troll setup codex` writes this package
under Troll's data directory. It can create missing directories and staging
files. Matching files stay unchanged. Only use `--force` for differing
regular files that you intend to replace.

Setup itself leaves host registrations alone. Check the reported directory
and all five files again before using the printed commands. Confirm the
host account and configuration scope. Inspect existing registrations for
`troll-local` and `troll@troll-local`. If either points elsewhere, stop and
resolve the name conflict without replacing someone else's registration.

The first host command adds the local marketplace to the host's sources.
Confirm it points to the reviewed directory before the second command,
which installs the plugin and makes its skill and MCP configuration available
to that host. Preserve other registrations and running services. Verify that
the host's PATH resolves `troll` to the intended binary and that it selects
your registry. Start a fresh host session to use the plugin.

The plugin starts `troll mcp` over standard input and output and has no hooks.

The skill text is identical in both plugin packages. Update both copies together.
