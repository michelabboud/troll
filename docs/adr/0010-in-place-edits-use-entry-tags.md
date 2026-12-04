# 0010 — Edit registry entries in place with an entry tag

## Context

The console lets users edit a claim or lease they read earlier. Another
caller can change that entry before the edit arrives. Releasing a port and
then claiming it again also allows another caller to take it in between.

## Decision

Find the entry by port number under the registry lock. Refuse an ambiguous
number. Compare the supplied tag with the current entry's tag before
changing any fields. A tag is computed from a canonical representation of
the entry and detects changes to its contents. It is never stored and
provides no authentication.

Validate and publish the edited entry through the existing locked store
update. A service must have an empty dependency list before it can become
an app. A lease expiry edit uses the same duration cap as renew.

## Alternatives rejected

- **Release and claim again.** The port would be available to other callers
  between the two operations.
- **Accept the last write unconditionally.** An older view could overwrite
  a newer edit.
- **Tag the entire registry.** An edit to an unrelated port would invalidate
  the user's tag.

## Consequences

Readers see a complete entry before or after the edit. A stale tag leaves
the registry and its backup intact. Content returned to an earlier state has
the same tag, so callers use the tag to compare contents.

## Status

Accepted 2026-12-01 (D14).
