# 0028. Standalone skills alongside existing plugin setup

Accepted for 0.9.0.

Detect Codex and Claude Code on PATH without launching either client. Install
the bundled skill for the selected user hosts. Record managed contents so
upgrades can distinguish an unchanged installation from user edits. Never
replace unrecognized files or redirect writes through a symlinked skill
directory. Report per-host status. Leave the existing plugin setup commands
available for installations that also need MCP. Do not register marketplaces
or edit agent configuration as a side effect of installing a skill.
