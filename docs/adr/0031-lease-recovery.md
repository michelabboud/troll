# 0031. Recover allocations after lost replies

Accepted for 0.9.0.

Lease creation is the operation where retrying an identical request can
silently allocate another free port. Supply a unique request ID for a single
lease or stack. Serialize identical attempts with the registry lock. Record
an opaque receipt before publishing the allocation, tied to the exact request
and original entry tags. On retry, return only the same unchanged allocation.
Refuse a conflicting ID, a missing or modified allocation, or an uncertain
outcome. An abandoned receipt can cause a conservative refusal, never an
extra allocation. Leave the registry format unchanged.

For tagged edits and removals, reread the target and history before any
retry. Preserve committed-but-not-durable diagnostics. A response failure is
not evidence of rollback. Receipts are local project state, never telemetry.
