# 0029. Bound large sweep confirmations

Accepted for 0.9.0.

Keep the existing identity list for small requests. Return a deterministic
review tag over the entire removal set in a dry run. Large requests may
submit that tag instead of the identities. Recompute the set with liveness
checks inside the registry lock. On mismatch, discard all proposed changes
and require a new review. The tag is a consistency check, never a credential.
Keep the 64 KiB request limit and the existing explicit empty-list behavior.
