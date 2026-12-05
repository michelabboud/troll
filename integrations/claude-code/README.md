# troll plugin for Claude Code

Install `troll` on the host's PATH, then run `troll setup claude`. It writes this package under its own data directory and prints a marketplace command and a plugin command.

Before running either printed command, establish what it would act on. Setup writes exactly these five entries, relative to the directory it reports:

- `.claude-plugin/marketplace.json`
- `integrations/claude-code/.claude-plugin/plugin.json`
- `integrations/claude-code/.mcp.json`
- `integrations/claude-code/skills/troll/SKILL.md`
- `integrations/claude-code/README.md` (this file)

Resolve all five fully, following every symlinked parent directory, and confirm each one lands inside the package you intend: setup renames each file into the *resolved* parent of its destination, so a symlinked parent writes those five names into whichever installation the link leads to. Then confirm that the marketplace `troll-local` and the plugin `troll@troll-local` would name this package rather than a registration already held under those names on this account. Once that holds, the Codex package, every other marketplace and plugin, the rest of the host's configuration, and all running services stay as they are. The `setup claude` section of `troll --llm-guide --full` has the directory resolution rules in full.

Then start a fresh session and select the troll skill. The plugin starts `troll mcp` over stdio and has no hooks.

The skill text is identical in both plugin packages. Update both copies together.
