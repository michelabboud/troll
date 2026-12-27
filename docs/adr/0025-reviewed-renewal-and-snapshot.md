# 0025 — Reviewed renewals and filtered snapshots

Accepted 2026-12-27.

A stack can gain a restored member after review. A client that reviewed
a stack can send its existing full group tag on renewal. Check that tag
under the registry lock before changing any expiry. A mismatch, including
a disappeared group, is stale. Keep holder checks. The console always
sends the reviewed tag. Existing clients can still explicitly target the
current group by ID alone. The CLI uses `--if-tag`, MCP uses `if_tag` and HTTP uses `If-Match`.
The tag covers edits as well as membership. A concurrent renewal can
therefore require a fresh review.

Restore takes exactly an empty JSON object. Reject unknown fields and
other JSON shapes before attempting recovery. This tightens enforcement
for clients that previously relied on ignored input.

The snapshot's ports and drift sections follow the corresponding list
and drift queries. Apps and zones remain complete inventories, preserving
the context required for app and zone actions. Read the registry and
listeners once. A filtered view never changes the group identity.
