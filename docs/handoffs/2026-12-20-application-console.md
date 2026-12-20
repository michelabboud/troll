# Application console · 0.4.2

The dashboard is embedded in the binary. Open the address printed by
`troll serve`. The [console walkthrough](../guides/console.md) links to
[parking](../guides/parking.md), [HTTP and MCP settings](../guides/json-output.md)
and [service management](../guides/service-management.md).

Before rollout, upgrade every writer sharing the registry. The first park
writes schema 4. Retain the original backup. A rollback to a schema 3 binary
cannot read a schema 4 registry. Restoring an old backup would discard newer
changes. Parking can free reservations while the original programs continue
listening. Review the port mapping and apply any replacements to the apps.

## Qualification

Run `just ci`, then build with `cargo build --release --locked` and run
`TROLL_BIN=target/release/troll node tests/browser/workspace.cjs`. Use the
dashboard browser test for the new routes. The older Python suite targets
the earlier landing page. Native service installation, login, shutdown and
recovery require separate platform testing. Cross-compilation cannot
establish those results. No service installation or public release is part
of this source checkpoint.
