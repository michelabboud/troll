# Console browser test tooling

Task 8.1 adopts the Python Playwright and Chromium method used for the
interactive console check in task 4.12. The tooling lives under
`tests/browser/`, uses the standard library's `unittest`, and runs on demand.
The Rust build, shipped binary, and `just ci` have no Python dependency.
[Task 8.1](../plans/2026-12-04-console-redesign-plan.md#phase-8--protect-the-existing-console-and-introduce-the-palettes) · [Task 4.12 browser record](../reviews/2026-12-04-task-4.12-browser-check.md)

## Version and advisory checks

The coordinator gathered the following evidence on 2026-12-05. This lane
uses that dated evidence for the pins.

| Tool | Pin | Release, licence and advisory evidence |
| --- | --- | --- |
| Playwright for Python | `1.65.3` | Latest stable at the check, released 2026-12-01. Releases from `1.64.0` (2026-10-13) through `1.65.3` showed a steady cadence. Requires Python 3.10 or later. Apache-2.0 (Microsoft). PyPI listed no vulnerabilities for this version, OSV returned none for this version, and the GitHub Advisory Database returned zero entries for `playwright` in the pip ecosystem. [PyPI](https://pypi.org/project/playwright/1.65.3/) |
| greenlet | `3.5.6` | Playwright's sole runtime dependency is `greenlet>=3.1.1,<4.0.0`. The suite pins the installed version within that range. MIT and PSF licences. OSV returned none for this version, and the GitHub Advisory Database returned zero entries for `greenlet` in the pip ecosystem. [PyPI](https://pypi.org/project/greenlet/3.5.6/) |
| Chromium headless shell | `159.0.8154.6`, revision `1255` | The Chromium build pinned by Playwright `1.65.3`. Playwright installs it separately from the Python packages. |

## Alternatives

The Rust integration suite checks served assets and live HTTP responses.
Running the console's JavaScript and driving its dialog requires a browser.
Node Playwright provides the browser coverage with a Node toolchain. The
approved plan uses Python Playwright to repeat the method already used in
task 4.12. [Plan](../plans/2026-12-04-console-redesign-plan.md) · [Task 4.12 browser record](../reviews/2026-12-04-task-4.12-browser-check.md)
