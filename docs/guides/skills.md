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

By default, list, status, install and upgrade show clients detected on PATH.
The **Installed** section means the launcher was found. The Skill column
reports whether the skill itself is current, missing or needs attention.
Use `--all` to see other clients in **Supported**. The list command includes
manual exports with `--all`. Status checks all default destinations with
`--all`, including shared files an absent client could read.

**`install --all` and `upgrade --all` still target detected clients only.**
Absent clients appear as skipped. Use `--host NAME` for a specific offline
client. The separate write selector `--host all` targets every default
destination, even when there is no launcher.

Terminals use aligned columns, with a stacked layout for narrow terminals.
Use `--no-color` for a monochrome table. Pipes, recognized agent shells and
`TROLL_OUTPUT=plain` keep plain records. JSON stays unstyled even with
`--color always`. Scripts that previously expected the full catalog or every
status row should now pass `--all`. Use `detected` to group results.

Run `troll skills list` for host names and default directories. Add `--json`
to see aliases, launchers, home-relative roots and override variables.
A null root marks an export target. Use `status` to see the actual paths.

```sh
troll skills list --all
troll skills status --all --json
troll skills install --all
troll skills status --host agy
troll skills install --host kiro
troll skills install --host hermes-agent
troll skills install --host openclaw
```

Automatic install and upgrade
select launchers found in absolute directories on PATH (Unix execute bits
or Windows .exe, .cmd, .bat and .com). A launcher name can match an unrelated
program. Review status first. Bulk operations exclude manual exports. The installer never searches projects for agents.

### Shared clients

These selectors use one file at `~/.agents/skills/troll/SKILL.md`.
Installing or upgrading through any of them affects every reader. The
marker stays `codex` for compatibility with older installations. Each
selected row shows the result of the same operation. An undetected client
can still see that file. A higher-priority local skill can shadow it.

| Clients | Selectors |
| --- | --- |
| Codex, [Antigravity](https://antigravity.google/docs/customization-discovery/), [Muse Code](https://dev.meta.ai/docs/muse-code/extending), [Grok terminal and Build](https://docs.grok.com/build/agents-window/skills) | `codex`, `agy`, `muse`, `grok`, `grok-build` |
| [Pi](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/skills.md), [OpenHands](https://github.com/OpenHands/enterprise-cookbook/blob/main/upload-skills/README.md), [OpenCode](https://opencode.ai/docs/skills/) | `pi`, `openhands`, `opencode` |
| [Gemini CLI](https://geminicli.com/docs/cli/skills/), GitHub Copilot, [VS Code](https://code.visualstudio.com/docs/agents/reference/ai-settings), [Cline](https://docs.cline.bot/getting-started/config), [Mistral Vibe](https://docs.mistral.ai/vibe/code/cli/skills) | `gemini`, `copilot`, `vscode`, `cline`, `vibe` |
| Additional [shared directory clients](https://github.com/vercel-labs/skills/blob/main/docs/agents.md) | `amp`, `auggie`, `crush`, `devin`, `droid`, `goose`, `junie`, `kilo`, `kimi`, `qwen`, `windsurf`, `zed` |

### Separate destinations

Append `/troll/SKILL.md` to each directory below. A variable in the last
column replaces the base before `/skills`. Here `~` is HOME or Windows
USERPROFILE. CODEX_HOME has no effect on the shared folder.

| Host | Default directory | Optional base |
| --- | --- | --- |
| `claude` | `~/.claude/skills` | CLAUDE_CONFIG_DIR |
| [`kiro` or `kiro-cli`](https://kiro.dev/docs/cli/skills/) | `~/.kiro/skills` | KIRO_HOME |
| [`hermes` or `hermes-agent`](https://github.com/NousResearch/hermes-agent/blob/main/tools/skills_tool.py) | `~/.hermes/skills` | HERMES_HOME |
| [`openclaw`](https://docs.openclaw.ai/skills) | `~/.openclaw/skills` | OPENCLAW_STATE_DIR, otherwise .openclaw under OPENCLAW_HOME if set |
| [`picoclaw`](https://github.com/sipeed/picoclaw/blob/main/docs/guides/configuration.md) | `~/.picoclaw/skills` | |
| [`zeroclaw`](https://github.com/zeroclaw-labs/zeroclaw/discussions/2149) | `~/.zeroclaw/workspace/skills` | |
| `cursor` | `~/.cursor/skills` | |
| `continue` | `~/.continue/skills` | |

### Desktop, sandbox and hosted agents

Run Troll under the same user and OS as the agent. For example, use
`--host kiro` for the [Kiro IDE](https://kiro.dev/docs/skills/) and
`--host grok-build` for local Grok Build. Restart the agent and check its
skills menu. Custom agents may need skills enabled. A Windows launcher on
a Linux PATH can be detected even though the desktop reads a different home.
For remote work, install the skill and the Troll binary inside the agent
environment. Its ports belong to that environment.

Use `--skills-dir` with **one** host to target a nondefault profile, a
workspace you control or a staging directory. Use the same arguments
for status and upgrade. Supply an absolute path without `..`, symlinks
or Windows reparse points. Troll appends `troll/SKILL.md`.

```sh
troll skills install --host crewclaw --skills-dir "$HOME/exports/skills"
troll skills install --host nanoclaw --skills-dir "$PWD/container/skills"
troll skills install --host custom --skills-dir "$HOME/my-agent/skills"
```

The export selectors `crewclaw`, `nanoclaw`, `ironclaw` and `custom`
only write local files. For [CrewClaw](https://crewclaw.com/), check
whether your deployment accepts custom skills before transferring the
folder. For a self-managed OpenClaw runtime, prefer `--host openclaw`
on that runtime. Use [NanoClaw's container skills](https://github.com/nanocoai/nanoclaw/blob/main/CONTRIBUTING.md)
from the project root. For IronClaw, confirm the profile's file import
support first. Other compatible agents such as [nanobot](https://github.com/HKUDS/nanobot/blob/main/nanobot/skills/skill-creator/SKILL.md)
can use `custom` with the active workspace skills folder. Troll never
uploads a file or enables shell permissions.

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

For status, install and upgrade with `--json`, stdout contains `schema` (1), the running `version`, and a
`hosts` array. Each row reports `host`, `detected`, `path` (null if
unresolvable), `status`, and an optional error `detail`. Status values are
`missing`, `current`, `outdated`, `installed`, `upgraded`, `not_detected`
or `error`. A host skipped by automatic selection gets `not_detected`.
Distinct destinations can succeed or fail separately. Exit 1 means a host failed or an
automatic write found no clients. Inspect all rows since another host may
have succeeded.
