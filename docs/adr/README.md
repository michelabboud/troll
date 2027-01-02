# Architecture decision records

| # | Decision | Status |
|---|---|---|
| [0001](0001-file-under-lock-is-the-source-of-truth.md) | The registry file under a lock is the source of truth | accepted 2026-11-29 (plan approval). Recovery procedure superseded 2026-12-05 by the [runbook](../../RUNBOOK.md#recover-the-registry). |
| [0002](0002-three-tiers.md) | Three tiers for port allocation | accepted 2026-11-29 (plan approval) |
| [0003](0003-vendor-the-setup-wizard.md) | The setup wizard is vendored into this repository under MIT, not a dependency | accepted 2026-11-29 |
| [0004](0004-one-signal-exception-for-troll-with.md) | One strict signal exception: `troll with` passes stop signals to its own child | accepted 2026-11-29 |
| [0005](0005-ipv6-wildcard-covers-ipv4.md) | The IPv6 wildcard covers IPv4 | accepted 2026-11-29 (coordinator ruling on review finding I1) |
| [0006](0006-signal-forwarding-and-the-terminal.md) | Prevent duplicate foreground terminal signals in `troll with` | accepted 2026-11-30 (coordinator ruling under ADR 0004) |
| [0007](0007-one-entry-per-port-number.md) | A new entry takes a port number nobody holds | accepted 2026-11-30 (coordinator ruling on batch A) |
| [0008](0008-mcp-protocol-versions.md) | Serve MCP 2026-07-28 and 2025-11-25 | accepted 2026-11-30 |
| [0009](0009-default-service-port-7201.md) | Suggest 7201 for the local service port | accepted 2026-11-30 |
| [0010](0010-in-place-edits-use-entry-tags.md) | Edit registry entries in place with an entry tag | accepted 2026-12-01 |
| [0011](0011-red-zones-and-registry-schema-two.md) | Store red zones in registry schema 2 | accepted 2026-12-01 |
| [0012](0012-build-web-links-from-claim-fields.md) | Build web links from permanent claim fields | accepted 2026-12-01; partially superseded by 0023 |
| [0013](0013-apps-are-project-groups.md) | Apps are project groups | accepted 2026-12-01 |
| [0014](0014-init-offers-the-well-known-zone.md) | Init offers the well-known zone with a default based on existing allocations | accepted 2026-12-04 |
| [0015](0015-console-display-preferences.md) | Keep theme and Cards / List preferences in the browser | accepted 2026-12-05 |
| [0016](0016-verify-the-shipped-console-palettes.md) | Check six shipped palettes and their rendered states | accepted 2026-12-05 |
| [0017](0017-console-redesign-release-order.md) | Choose the first release with the redesigned console | accepted 2026-12-05 (v0.1.0 ships the current console first); partly superseded by 0018 |
| [0018](0018-land-the-first-redesign-tasks-before-the-release.md) | Land the first two redesign tasks before the v0.1.0 release | accepted 2026-12-05 |
| [0019](0019-resolve-the-registry-home-once-per-transaction.md) | Resolve the registry home once per store transaction | accepted 2026-12-05; supersedes one sentence of 0001 |
| [0020](0020-udp-protocol-support.md) | UDP protocol support | accepted 2026-12-06 |
| [0021](0021-application-console.md) | Application console and integration boundaries | accepted 2026-12-20 |
| [0022](0022-managed-upgrade.md) | Managed upgrade and service identity | accepted 2026-12-20 |
| [0023](0023-likely-web-links.md) | Label inferred local web links as Likely | accepted 2026-12-26; partially supersedes 0012 |
| [0024](0024-console-marks.md) | Keep the shipped console marks | accepted 2026-12-26 |
| [0025](0025-reviewed-renewal-and-snapshot.md) | Reviewed renewals, Restore input and snapshot filters | accepted 2026-12-27 |
| [0026](0026-reviewed-entry-selection.md) | Select reviewed allocations across binds | accepted 2026-12-28 |
| [0032](0032-skill-hosts.md) | Shared and runtime-specific skill installations | accepted 2026-12-30 |
| [0033](0033-write-and-transport-boundaries.md) | Registry publication and transport boundaries | accepted 2027-01-01 |
| [0034](0034-private-loopback.md) | Optional private loopback access | accepted 2027-01-01 |
