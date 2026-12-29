# Install the standalone troll skill

Run these commands as the user who runs the agent. Start with the read-only
status check and review the paths it prints.

```sh
troll skills status
troll skills install
troll skills status --json
```

Start a fresh agent session and select the `troll` skill. The skill includes
command-line instructions. For the Model Context Protocol (MCP) tools as
well, see [plugin setup](json-output.md#setup-claude-and-setup-codex).
Standalone installation leaves settings, marketplace registrations and
plugin packages alone. It never runs an AI client.

## Choose a host

By default, status inspects both destinations. Install and upgrade select
clients found in absolute directories on `PATH`. Detection looks for
`codex` and `claude` with executable permission bits on Unix, or the usual
`.exe`, `.cmd`, `.bat` and `.com` launchers on Windows. A match does not
guarantee the client starts or discovers the skill.

Use `--host codex`, `--host claude` or `--host all` to select explicitly,
even before installing the client. Use `--host auto` for the default.

| Host | User skill file |
| --- | --- |
| Codex | `~/.agents/skills/troll/SKILL.md` |
| Claude Code | `~/.claude/skills/troll/SKILL.md` |

Here `~` means `HOME` on Unix and `USERPROFILE` on Windows. Codex uses the
shared user skills directory independently of `CODEX_HOME`. If set,
`CLAUDE_CONFIG_DIR` replaces the entire `~/.claude` directory. Use absolute
paths without `..` and avoid symlinks or Windows reparse points anywhere
along the path.

## Refresh the skill after updating troll

```sh
troll skills status --host codex
troll skills upgrade --host codex
```

The installed Markdown ends with a comment recording the host, troll
version and a checksum for detecting accidental edits. This marker provides
no authentication. Upgrade uses the skill bundled in the running binary and
requires an intact, older copy. Install only fills missing files. Repeating
either operation on a current skill leaves it untouched.

For an edited, unrecognized or newer file, inspect the reported path and
preserve your changes before moving the file aside and running install.
Each successful upgrade keeps the previous file beside the skill as
`.troll-<nonce>` on Linux and macOS or `.troll-<nonce>.previous` on Windows.
This preserves late saves through already open file handles.
Avoid concurrent edits. If a concurrent change interrupts publication,
inspect the reported directory, including hidden `.troll-*` files, before
retrying. On Windows a displaced copy may need to be restored from a
`.previous` file if publication fails.

## Read results in scripts

With `--json`, stdout contains `schema` (1), the running `version`, and a
`hosts` array. Each row reports `host`, `detected`, `path` (null if
unresolvable), `status`, and an optional error `detail`. Status values are
`missing`, `current`, `outdated`, `installed`, `upgraded`, `not_detected`
or `error`. A host skipped by automatic selection gets `not_detected`.
Each host is processed independently. Exit 1 means a host failed or an
automatic write found no clients. Inspect all rows since another host may
have succeeded.
