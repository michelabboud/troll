# Security backlog

Every security finding gets one entry and leaves only by a fix commit or by
Michel's recorded word. Open entries that are realistic at a mode this
project has reached are kept out of this tracked file once the repository is
public (`docs/security/backlog.local.md`, git-ignored).

| ID | Date | Found by | Attack story | Severity | Likelihood | Due | Status |
|---|---|---|---|---|---|---|---|
| S-001 | 2026-11-29 | plan threat sketch | Another local user on the same machine loads the web page from 127.0.0.1, reads the embedded token, and releases or takes leases. Missing step at mvp: the machine has one user. | low | low | hardening | open, unverified |
| S-002 | 2026-11-29 | plan threat sketch | An attacker who already runs code as the user edits the registry file or reads the token file. Missing step: they already have everything troll protects. | low | low | hardening | open, unverified |
