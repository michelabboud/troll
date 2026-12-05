# troll plugin for Claude Code

Install `troll` on the host's PATH, then run `troll setup claude`. It writes this package under its own data directory and prints a marketplace command and a plugin command.

Before running either printed command, read the `setup claude` section of `troll --llm-guide --full`, which names the five destination entries and the directory resolution. Establish that the directory setup reported is the one you intend, following any symlinked parent directories, and that the marketplace `troll-local` and the plugin `troll@troll-local` would name this package rather than a registration already held under those names on this account. Setup writes only those five package files. The Codex package, every other marketplace and plugin, the rest of the host's configuration, and all running services stay as they are.

Then start a fresh session and select the troll skill. The plugin starts `troll mcp` over stdio and has no hooks.

The skill text is identical in both plugin packages. Update both copies together.
