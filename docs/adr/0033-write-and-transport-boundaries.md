# 0033 · Registry publication and transport boundaries

## Context

A client can disappear while waiting for a lock or after the registry changes.
Init must also publish configuration before another cooperating writer can
remove its service claim. A supervisor needs the exact lease even if syncing
the containing directory fails.

## Decision

Extend the store with a cancellation check at admission and a post-publication
callback under the same lock. Run the latter only after durable success.
Capture the proposed allocation before publication for supervised leases and
attempt identity-checked cleanup only on a committed durability warning.
Keep platform-specific file creation and identity checks in the host.

Check MCP frames before typed decoding loses duplicate or explicit null
fields. Bound work and output. Keep request IDs for lost allocation responses.
Treat cancellation after admission as a potentially completed write.
At shutdown, close admission to publication and wait for writes already
publishing. A blocked configuration read cannot delay this barrier.
A stalled disk during publication can still delay shutdown.

## Alternatives rejected

A second lookup after unlocking permits a replacement to intervene. Retrying
a mutation with a new identity can duplicate it. Holding the registry lock
for a transport reply lets a stalled reader block other writers.

## Consequences

Callbacks must avoid reentering the store. Configuration and registry are
still two files. Report partial publication so operators can inspect both.
A program running as the same OS account remains inside the trust boundary.

## Status

Accepted for implementation, 2027-01-01. Extends ADRs 0001 and 0008.
