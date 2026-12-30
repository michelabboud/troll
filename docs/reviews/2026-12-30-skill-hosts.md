# Skill host catalog · 2026-12-30

Confirmed for source checkpoint 0.9.2. Independent mechanical (GPT-6 Luna
max) and deep (GPT-6.1 Sol xhigh) readers reviewed Git objects from
`4a98a74b3428bcb1c0586bfc832d71b1fa8f9cc0` to
`9a3ec11a1456eac3e8113154e7c784c5ec56b5d5`. Both used OpenAI models.
Token counts unavailable. Neither reported a blocker.

The mechanical review confirmed version consistency, launcher and alias
coverage, edit protection and the documented expansion of all-host installs.
The deep review checked shared marker compatibility, the single operation
per shared file, explicit export boundaries, path handling and preservation
of the existing publication safeguards. Neither review ran client software.

The coordinator corrected a missing list match arm during compilation and
synchronized the plugin versions after the first gate caught stale manifests.
Linux `just ci` then passed with 753 Rust tests, formatting, Clippy, the
installer test and documentation link checks. In a temporary home the 0.9.1
binary installed both skills. The candidate upgraded them through Muse and
Claude, retained two backups and reported all 33 default targets current
across nine files after installing missing targets.

Gemini CLI listed the skill as enabled in an isolated home. Pi 1.12.0's
resource loader found it after the harness supplied its required agent
directory. The installed OpenCode lacked the attempted debug skill command.
Other clients, native desktop sessions and hosted imports remain unverified.
Export success establishes local file creation only.

## Windows correction

[Windows CI](https://github.com/michelabboud/troll/actions/runs/52721287532)
showed that building the test input with a verbatim path join simplified
the parent segment before the command saw it. The same normalization was
possible for environment roots. Both readers separately reviewed the delta
from `086e099` through `95a59c7df0793e6639119e85f55e22261cf61e6d`.
They confirmed raw input validation before joining and literal parent path
coverage for both arguments and environment overrides. Neither identified a
blocker. Native test results are a separate release check.
