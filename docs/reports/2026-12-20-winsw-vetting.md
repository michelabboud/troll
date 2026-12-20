# Optional Windows service host vetting

Date: 2026-12-20. Scope: generated operator instructions only. No executable is
downloaded, installed, bundled or invoked by Troll, and no Cargo dependency is
added. The supported Windows default remains its per-user scheduled task.

The official [WinSW latest stable release](https://github.com/winsw/winsw/releases/latest)
resolved live through the GitHub API to **v2.15.0**, published 2026-12-12. The
project is MIT licensed. The repository API reported 14,523 stars, 1,723 forks
and a push on the release date; current issues and reviews include .NET 10
support and log-write failure handling. These are maintenance/adoption signals,
not runtime qualification. The official
[security advisories](https://github.com/winsw/winsw/security/advisories) page
reported no published advisories. This is not proof that no vulnerability exists.

The [v2.15.0 XML specification](https://github.com/winsw/winsw/blob/v2.15.0/doc/xmlConfigFile.md)
was checked for environment handling, service accounts, append logging,
Manual startup and shutdown timeout. The v3 documentation describes a different
configuration dialect and is not the source for this integration.

Official v2.15.0 release asset SHA-256 digests, read from GitHub release metadata:

| Asset | SHA-256 |
|---|---|
| WinSW-x64.exe | `224bc2a25e9a7897cd465fa77e1e042d8fe317e48ab45c6f8ae1f15452f8f99a` |
| WinSW-arm64.exe | `3e8c02dade7bdc4d03eae5d67424a13ec81b4d4cd15d8824f7fa96caf8014a5d` |
| WinSW-x86.exe | `6212539892e277c0290ce8a88e8b54f05428eb780070659ddfe7e592d59b264a` |

Alternatives considered: the existing Task Scheduler integration requires no
service wrapper and remains the default; direct `sc.exe create` around the
console binary does not supply the Windows Service Control Manager dispatcher
and is not supported; embedding a new Windows service crate increases the
binary's platform-specific dependency and shutdown surface; NSSM is another
external wrapper, but the maintained WinSW release and documented XML provide
an auditable optional host without a binary dependency. Operator use remains
optional and must be qualified on the target Windows machine.

The generated XML never selects LocalSystem, never includes credentials, pins
the exact config/state bases and appends rather than resets logs. Installation
is Manual and initially LocalService. The operator must change Log On to the
registry-owning account before first start; this avoids silently reading a new
service-account registry. Percent characters are refused because WinSW expands
environment references in XML paths. The configuration is created with
CreateNew to preserve existing files. All lifecycle commands are displayed for
operator review; the web server cannot run a privileged shell or signal itself.
