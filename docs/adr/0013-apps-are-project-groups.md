# 0013 — Apps are project groups

## Context

A project can need several stable ports for an app and its supporting
services. A temporary stack needs the same coordination for expiring
leases. Separate port requests can race and leave a partial allocation.

## Decision

An app is the set of permanent entries with the same project name.
Component labels identify entries within the project, and their roles
distinguish apps from services. Older entries without a component still
belong to the app.

Reserve an app or add its components in one locked registry update. Check
all pinned ports first. For the remaining components, prefer the lowest
contiguous block in the configurable app range (default 10000–19999). If
no block fits, take the lowest free ports and report the fallback. Skip
registered numbers, listening ports and enabled zones. Pinned ports can
sit outside the app range and can register an already listening service.
They must be unregistered and outside enabled zones.

Temporary stacks use the same allocation rule in the lease range. Each
lease carries a component label and the shared group identifier. Groups
are allocated, renewed and released under one lock. Cleanup can also
identify the exact leases the caller created by port and start time.

## Alternatives rejected

- **Leave apps implicit in project names.** Separate claim calls can race
  and leave a partially reserved app.
- **Add a separate app table.** It would duplicate membership already
  expressed by project names and could fall out of sync with the claims.
- **Allocate app ports from the lease range.** Permanent entries would
  consume capacity intended for short-lived leases.

## Consequences

Port numbers remain unique across app claims, standalone claims and
leases. Releasing a whole app requires its name as confirmation and
refuses while another project depends on any of its entries. Labeled
components have stable environment variable names. Unlabeled entries
stay visible to callers of the environment helper.

## Status

Accepted 2026-12-01 (D17).
