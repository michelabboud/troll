# 0007 — A new entry takes a port number nobody holds

## Context

Bind overlap (ADR 0005) decides whether two listeners can coexist. Until
batch A the allocator and `claim` used only that rule, so `lease` handed the
same number to a lease on `127.0.0.1` and another on `::1`, and `claim`
accepted `8123` on `127.0.0.1` and on `127.0.0.2`. Every mutation addresses an
entry by number alone (`troll renew <port>`, `troll release <port>`,
`DELETE /api/v1/leases/{port}`), refuses an ambiguous number, and so could
retire neither entry. Task 1.4 requires every returned lease port to be unique.
D12 already treats a port as one namespace.

## Decision

`claim` and `lease` refuse, inside the locked update, a port number that any
entry in the registry already holds, whatever its bind. Bind overlap still
governs registry validation, `check` and drift. Loading a registry does not
reject an existing file that holds a number twice (it can only arise from a
hand edit); renew and release keep refusing that ambiguity, and `troll doctor`
reports it so the user can fix the file.

## Alternatives rejected

- **A `--bind` selector on renew and release, and in the lease routes.** It
  keeps two entries per number legal and fixes addressing, but widens the
  public command line and the HTTP API for a case almost nobody has, and
  the lease routes would still hand out numbers a client cannot tell apart.
- **Reject duplicates when loading.** A registry that loaded yesterday would
  stop every command today; the write-time rule prevents new duplicates
  without punishing existing files.

## Consequences

- A rare legitimate setup, one number served on two specific loopback
  addresses by different apps, needs one claim covering a wildcard bind or
  two different numbers.
- Port-addressed mutations stay unambiguous for every entry troll writes.

## Status

Accepted 2026-11-30 (coordinator ruling on batch A findings core B1/B2 and
CLI B2).
