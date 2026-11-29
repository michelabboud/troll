# 0002 — Three tiers for port allocation

## Context

Applications and shared backends need stable ports. A preview link or
callback may need a port before its process starts. Most tests only
need a free port for the lifetime of a socket.

## Decision

- **Permanent.** A claim stays until released. Apps and shared backend
  services are permanent entries in the same registry, with a role that
  lets callers display them in separate sections. A service can record
  its container name as a label and list projects that depend on it.
  Releasing a service with listed dependents requires `--force-shared`.
- **Leased.** A caller gets a port from a configured reserved range for a
  limited time. Use a lease when the number must be known before the
  process starts. An expired lease whose port still listens is overdue
  and stays in the registry.
- **Ephemeral.** The caller binds port zero and lets the operating system
  choose a free port. Tests use this tier and never register, free a
  claim, or stop a process to get a port.

## Alternatives rejected

- **A single expiring pool or a lease for every test.** This makes routine
  tests add registry entries and gives a forgotten cleanup the chance to
  accumulate claims.
- **Separate registries for apps and shared services.** Both use the same
  port namespace, so either list alone could report a taken port as free.
- **Permanent entries with no role or dependents.** A shared backend would
  appear to belong to one project and could be released while other
  projects still rely on it.

## Consequences

The registry validates permanent claims and leases together. Tests can
run without writing to the registry. The binary can display shared
services separately and enforce explicit consent for their release.

## Status

accepted 2026-11-29 (plan approval)
