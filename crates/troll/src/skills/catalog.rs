//! Only fixed, documented user roots are eligible for automatic installation.
use super::*;
use clap::builder::{PossibleValue, PossibleValuesParser};

#[derive(Serialize)]
pub(super) struct Host {
    pub host: &'static str,
    pub name: &'static str,
    pub launchers: &'static [&'static str],
    pub aliases: &'static [&'static str],
    pub root: Option<&'static str>,
    pub override_var: Option<&'static str>,
}

const fn shared(
    host: &'static str,
    name: &'static str,
    launchers: &'static [&'static str],
) -> Host {
    Host {
        host,
        name,
        launchers,
        aliases: &[],
        root: Some(".agents"),
        override_var: None,
    }
}

const fn export(host: &'static str, name: &'static str) -> Host {
    Host {
        root: None,
        ..shared(host, name, &[])
    }
}

impl Host {
    const fn alias(mut self, aliases: &'static [&'static str]) -> Self {
        self.aliases = aliases;
        self
    }

    const fn private(mut self, root: &'static str, variable: Option<&'static str>) -> Self {
        self.root = Some(root);
        self.override_var = variable;
        self
    }

    pub fn matches(&self, value: &str) -> bool {
        self.host == value || self.aliases.contains(&value)
    }

    pub fn marker(&self) -> &'static str {
        // Keep pre-catalog installations upgradeable through every shared client.
        if self.root == Some(".agents") {
            "codex"
        } else {
            self.host
        }
    }

    pub fn directory(&self) -> Option<PathBuf> {
        let root = self.root?;
        let base = self
            .override_var
            .and_then(env::var_os)
            .map(PathBuf::from)
            .or_else(|| {
                let home = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
                let user = if self.host == "openclaw" {
                    env::var_os("OPENCLAW_HOME")
                } else {
                    None
                };
                let user = PathBuf::from(user.or_else(|| env::var_os(home))?);
                valid_root(&user).then(|| user.join(root))
            })?;
        valid_root(&base).then(|| base.join("skills"))
    }
}

pub(super) const HOSTS: &[Host] = &[
    shared("codex", "OpenAI Codex", &["codex"]),
    shared("claude", "Claude Code", &["claude"])
        .alias(&["claude-code"])
        .private(".claude", Some("CLAUDE_CONFIG_DIR")),
    shared("agy", "Antigravity", &["agy", "antigravity"])
        .alias(&["antigravity", "antigravity-cli"]),
    shared("muse", "Meta Muse Code", &["muse"]),
    shared("grok", "Grok CLI", &["grok"]),
    shared("grok-build", "Grok Build", &["grok-build"]).alias(&["grokbuild", "grok build"]),
    shared("pi", "Pi", &["pi"]),
    shared("openhands", "OpenHands", &["openhands"]),
    shared("opencode", "OpenCode", &["opencode"]),
    shared("kiro", "Kiro CLI and IDE", &["kiro-cli", "kiro"])
        .alias(&["kiro-cli"])
        .private(".kiro", Some("KIRO_HOME")),
    shared("hermes", "Hermes Agent", &["hermes", "hermes-agent"])
        .alias(&["hermes-agent"])
        .private(".hermes", Some("HERMES_HOME")),
    shared("openclaw", "OpenClaw", &["openclaw"]).private(".openclaw", Some("OPENCLAW_STATE_DIR")),
    shared("picoclaw", "PicoClaw", &["picoclaw"]).private(".picoclaw", None),
    shared("zeroclaw", "ZeroClaw", &["zeroclaw"]).private(".zeroclaw/workspace", None),
    shared("gemini", "Gemini CLI", &["gemini"]).alias(&["gemini-cli"]),
    shared("copilot", "GitHub Copilot", &["copilot"]).alias(&["github-copilot"]),
    shared("vscode", "VS Code Copilot", &["code", "code-insiders"]).alias(&["vs-code"]),
    shared("cursor", "Cursor", &["cursor", "cursor-agent"])
        .alias(&["cursor-agent"])
        .private(".cursor", None),
    shared("cline", "Cline", &["cline"]),
    shared("vibe", "Mistral Vibe", &["vibe"]).alias(&["mistral-vibe"]),
    shared("qwen", "Qwen Code", &["qwen"]).alias(&["qwen-code"]),
    shared("amp", "Amp", &["amp"]),
    shared("goose", "Goose", &["goose"]),
    shared("droid", "Factory Droid", &["droid"]),
    shared("kimi", "Kimi Code", &["kimi"]),
    shared("kilo", "Kilo Code", &["kilo"]),
    shared("crush", "Crush", &["crush"]),
    shared("auggie", "Augment", &["auggie"]).alias(&["augment"]),
    shared("windsurf", "Windsurf", &["windsurf"]),
    shared("zed", "Zed", &["zed"]),
    shared("junie", "JetBrains Junie", &["junie"]),
    shared("devin", "Devin", &["devin"]),
    shared("continue", "Continue", &["cn"]).private(".continue", None),
    export("crewclaw", "CrewClaw runtime"),
    export("nanoclaw", "NanoClaw container"),
    export("ironclaw", "IronClaw profile"),
    export("custom", "Other SKILL.md runtime"),
];

pub(super) fn targets() -> PossibleValuesParser {
    PossibleValuesParser::new(
        [PossibleValue::new("auto"), PossibleValue::new("all")]
            .into_iter()
            .chain(
                HOSTS
                    .iter()
                    .map(|h| PossibleValue::new(h.host).aliases(h.aliases.iter().copied())),
            ),
    )
}
