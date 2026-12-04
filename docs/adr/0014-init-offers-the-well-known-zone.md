# 0014 — Init offers the well-known zone

## Context

D15 reserves well-known ports through an optional registry zone. A registry
can already have permanent claims or leases on those ports when init runs.

## Decision

When the label `well-known` is absent, init offers to add an enabled zone
for ports 0–1023 with the reason `system ports`. The prompt lists existing
claims and leases in that range. The default is yes when the list is empty
and no when it contains entries. An existing zone with the same label,
including a disabled one, suppresses the offer.

Init adds an accepted zone in the locked update that creates or reuses its
service claim. It checks for changes to the listed conflicts under that
lock. With `--yes`, an overlap that appeared after the initial check causes
init to skip the zone. In an interactive run, a changed list requires a
fresh confirmation.

## Alternatives rejected

- **Always default to yes.** An unattended init could make existing claims
  or leases newly report as conflicts.
- **Always default to no.** An empty registry would miss the protection
  during the common unattended first run.
- **Never offer a zone.** Users would have to discover zone management and
  recreate the well-known range manually.

## Consequences

Clean setups reserve system ports by default. An interactive user can
accept the offer with existing allocations present. Those allocations stay
in the registry and appear in drift reporting.

## Status

Accepted 2026-12-04 (task 4.8, refinement of D15).
