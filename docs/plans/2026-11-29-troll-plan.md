# Troll — the port manager: design and executable plan

- **Status:** approved 2026-11-29 by Michel Abboud ("OK agree, go ahead"). Public from its first commit at his word of the same day. Written with Claude (Anthropic) at his request.
- **Revision 2026-12-01 — the web console (phase 4W, tasks 4.6–4.13): approved 2026-12-01 by Michel ("approve 4W").** Michel asked the same day: "redesign the webui"; "add feature where we remove/update type/modify leases/add ports/add red zones/add apps"; "our apps that have a webui, should have links we can click and a new webpage would open". Michel added app groups the same day: "treat apps, not just ports, like reserve ports for app X, ports for frontend, backend, PGDB and Redis, so i should recieve 4 ports from troll, and i could run actions on apps which will affect that app/group ports at once". This revision supersedes D10 with D14 and adds D15, D16 and D17. He approved the whole revision, app groups included, on 2026-12-01.
- **Revision 2026-12-05 — corrections after release gate G2** (`docs/reviews/2026-12-05-gate-G2-release-review.md`). The gate found the plan wrong about the code in D4, D8, D12, D14, D15 and D17, the threat sketch and several task rows; this revision makes them describe what the code does, each checked against source. It adds no decision and changes no scope. D6 is unchanged: the gate found the code departing from it, and the fix is its own task. Section 12 step 5 follows ADR 0019, and row 4.1 records the timing check awaiting Michel's decision. Row 4.1 updated the same day once the check was built (0.0.89).
- **Dev mode:** mvp (the default for a new project; only the maintainer changes it).
- **Name:** `troll`, the bridge troll: nothing crosses without paying the toll. Repository `michelabboud/troll`, binary `troll`. `troll` is free on crates.io and Homebrew; it is taken on npm and PyPI by abandoned packages, which do not matter for a Rust binary.
- **Licence:** MIT, from the first commit.
- **Tasks run back to back.** A task close-out starts the next approved task in the same turn. The only stops are the gates named in section 9.
- **Scope of this file:** the design and the build of the tool. The maintainer's own rollout on his machines (migrating his existing claim folder, his agents' rules, who runs which task) is kept in his private notes; tasks 4.3–4.5 are listed by number only so the numbering stays stable.

## 1. Objective

Build `troll`: one Rust binary that owns the machine's port registry. It gives out permanent ports and expiring leases, shows what is listening and who owns it, and takes back what is dead. It is a command-line tool, an MCP server (Model Context Protocol, how Claude and Codex sessions call tools), a local HTTP API and a web page, all over one core.

**Done means:**

1. `troll list` shows every listening TCP port on the machine with its process, project, kind (ours, system, third-party) and tier (permanent, leased, unregistered).
2. `troll lease` returns a port from the reserved range, and the port is released automatically after expiry once nothing listens on it.
3. Two sessions asking at the same moment never get the same port (proved by a concurrency test).
4. `troll import-legacy` turns a folder of hand-written per-project claim files into a report, and the permanent claims into registry entries, without deleting anything.
5. Claude and Codex skills teach agents to use `troll`: tests bind port 0, leases expire, nobody hand-writes a claim.

## 2. Threat sketch (rule 14.8)

- **Mode:** mvp. **Worth breaking:** the registry (a wrong release makes two apps collide) and the machine's process list (the API shows the process ID and name behind a listener).
- **Entry points:** the command line (same user), the MCP server over standard input and output (same user's agents), the HTTP API and web page on 127.0.0.1.
- **Trust boundary:** the local user is trusted. A web page open in the user's browser is not.
- **Attacker:** a hostile web page in the browser, reaching 127.0.0.1 by cross-site request or by DNS rebinding. What it gets if unguarded: releasing or leasing ports, and reading the process IDs and names behind local listeners.
- **Floor items touched and how they are met:**
  - *Nothing reachable beyond localhost without login:* the service binds 127.0.0.1 only. A bind address other than exactly `127.0.0.1` is refused at start, whatever token state the state directory is in, and before this invocation generates its session token; binding anywhere else is out of scope for version one.
  - *No endpoint skips its peers' check:* every request is checked against a `Host` allowlist (`127.0.0.1:<port>`, `localhost:<port>`, and on port 80 also the bare `127.0.0.1` and `localhost`), which defeats DNS rebinding. Every mutating request needs the session token in an `X-Troll-Token` header. The token is random, generated at `serve` start, stored in the state directory at mode 0600, and embedded in the served page.
  - *No data-loss path:* every registry write takes the lock and stages its new bytes in a temporary file. The first write, when no registry exists yet, publishes the staged file by hard link, which fails rather than replace a file that appeared meanwhile, and creates no backup. Every later write stages the previous registry's bytes as `registry.toml.bak`, replaces the backup, then renames the new registry into place. A write whose serialized body is unchanged leaves both files untouched.
  - *No injection:* identifiers (project, component, group, zone label, container, `used_by` names) are checked against an ASCII allowlist and a length limit at the boundary; descriptive text (service, purpose, `claimed_by`, holder, zone reason) has a character limit and rejects control characters. Nothing is passed to a shell.
  - *No secret in logs:* the token header is never logged, and the request log replaces literal token text in the method and path with `[redacted]`; a percent-encoded copy of the token in a path is not matched (security backlog S-010). Command lines of other processes are shown as executable name only, never with arguments, because arguments can carry credentials.
- **Revision 2026-12-01, the console (D14):** the page can now create, edit and release permanent claims and red zones, so a hostile page that got past the checks could squat ports, retarget a claim, or release a shared service under its users. Met by: the same `Host` allowlist and token on every mutating route, **plus an `Origin` check** (a mutating request whose `Origin` is not the served origin gets 403), a request body limit, the core's boundary validation on every field, and an `If-Match` entry tag on every edit so a stale page cannot overwrite a newer entry. Releasing a service with `used_by`, disabling a red zone, or releasing a whole app (D17) needs an in-page confirmation that names the port, zone or app; an app release is refused while another project depends on one of its ports. Every registry string is rendered with `textContent`, never as HTML, because claims are written by agents. The page is served with a `Content-Security-Policy` that starts `default-src 'none'` and then grants each source on its own — `'self'` for scripts, styles and connections, `'self' data:` for images, and `'none'` for the base URI, form actions and framing — so it loads nothing from outside. A web link (D16) is built by the page from the port, bind and a validated path, never from a stored URL, so a claim cannot carry a `javascript:` or off-host link.
- **Hardening, not blocking (recorded in the security backlog at task 1.1):** another local user reading the page to learn the token; an attacker who already has a shell as the user.

## 3. Context and rationale

### 3.1 The problem

On a development machine shared by many coding agents, each project kept its port claims as a hand-written file in a shared folder, and every test run wrote one more. The shape of the problem, in illustrative figures: on the order of a thousand claim files, claiming roughly twice as many distinct ports, of which only a couple of dozen are actually listening; most of the rest sit inside the range the operating system hands out by itself, which on Linux defaults to 32768–60999. A few dozen further ports listen with no claim at all. The files use several extensions and more than one schema. A registry in that state cannot answer "is this port free?".

### 3.2 Decisions

| # | Decision | Rejected alternative, and why |
|---|---|---|
| D1 | **Three tiers.** Permanent (claimed, never expires), leased (reserved range, expires), ephemeral (bind port 0, never registered). | One pool with expiry for everything: tests would still register, and unregistered throwaway ports cannot leak. |
| D2 | **Tests bind port 0 and never register.** Confirmed by Michel 2026-11-29: "yes test bind ports in none destructive way". Port 0 can never take a port someone else holds, which is what makes it non-destructive. A test never binds a fixed port, never frees a port, and never stops a process to get one. | Leasing every test port: bookkeeping an agent can forget is how the claim folder filled. |
| D3 | **A lease exists only when the port number must be known before the process starts** (a preview link, a callback address, two processes that must find each other). | — |
| D4 | **The registry file under a lock is the source of truth.** The command-line tool and the MCP server call the core directly. The HTTP service is optional: without it the HTTP API, the page and the automatic sweep are lost, and the command line and MCP keep their direct access. | A service every claim must go through: when it is down nobody can get a port and agents go back to guessing. |
| D5 | **One file, `registry.toml`, in the registry home**: `$XDG_CONFIG_HOME/troll/` (`~/.config/troll/` by default), configurable with `registry_home` in `config.toml`, so a machine with an existing claim folder can keep the registry there. | One file per project: no tool-enforced format, and it is how the folder filled. SQLite: not human-readable, and the data is tiny. |
| D6 | **Leased range 20000–24999**, configurable. It is outside the operating system's range (32768–60999, read from `/proc/sys/net/ipv4/ip_local_port_range` at start; overlap is a startup error). The importer (task 4.1) reports any old claim inside the range that is still live. | Shrinking the operating system's range: a system configuration change. |
| D7 | **`troll` never stops or kills a process.** An expired lease whose port still listens is marked *overdue* and shown, never reclaimed. **One strict exception (ADR 0004, Michel 2026-11-29):** `troll with` may pass a stop signal it received itself (SIGINT, SIGTERM, SIGHUP) on to the child it spawned, through the child handle, and never escalate it; no other code path sends a signal. | Killing overdue holders: destructive, and the process may be someone's live work. |
| D8 | **`troll with -- <command>`** leases a port, exports `PORT` and `TROLL_PORT`, runs the command, and attempts an identity-checked release at exit (the lease it took, matched by port, bind, holder, holder process and lease time). A failed release is reported: it turns a successful child exit into exit 1 and keeps a nonzero child exit as it was. Release tied to process lifetime is the real fix for forgotten cleanup. | — |
| D9 | **One binary, subcommands** (`troll serve`, `troll mcp`). Web page files are embedded in the binary: plain HTML, CSS and JavaScript, no framework, no separate build. | A separate front-end app: a second thing to install and keep running. |
| D10 | ~~**The web page has two actions only:** release a lease, run the sweep. A permanent claim is made from the command line or MCP, because it is a project decision.~~ **Superseded by D14 (Michel, 2026-12-01).** | — |
| D14 | **The page is a full console** (Michel, 2026-12-01, superseding D10): create, edit and release permanent claims (apps and services), take, edit, renew and release leases, and add, enable, disable and remove red zones. **Every page action calls the same core function the command line and MCP call;** the page holds no rule of its own. Every new action is also added to the command line, and to MCP wherever the tool surface carries it. That last clause is the limit, and it is not yet full parity. Four gaps, each a place where the HTTP API (and so the page) checks something the command line or MCP cannot: a tagged zone toggle, a tagged zone edit on the command line, a tagged lease or stack release, and a bounded sweep. `troll_zone`'s `enable` and `disable` actions take a label alone, and so do `troll zone enable` and `troll zone disable` — the command line is not the fallback, because the tagged toggle exists only where the page sends it, as a `PATCH` with `If-Match` on the HTTP API. An agent that needs the tag checked on a toggle has to use that route; by label alone it is safe only in a registry where the agent controls changes to that label. `troll zone edit` likewise takes no caller tag, so an edit made from a stale view on the command line can overwrite a later edit to the same field; the MCP zone edit and the HTTP `PATCH` carry the tag. Since 0.0.86 the HTTP API and the page bind a lease release to the lease's tag and a stack release to its `group_tag` (`If-Match` on `DELETE /api/v1/leases/{port}` and `DELETE /api/v1/lease-groups/{group}`); `troll release` and MCP `troll_release` take no tag, so a caller holding the original `leased_at` can still release a lease retasked since its read, and a release by group ID removes every current member the holder check permits, including one added since (`BACKLOG.md`, task R1-B12). There is no MCP sweep tool at all, so an agent sweeps from the command line, and that sweep reevaluates the whole selected registry; only the HTTP sweep can be limited to the lease identities the caller saw (section 3.5). Closing any of these gaps changes the command-line or MCP surface and belongs to a task of its own. "Update type" is the `role` field (app or service). An edit is an in-place update under the lock, checked against the entry tag the client read (`If-Match`), not a release followed by a claim, so the port is never free in between. Changing a service to an app is refused while its `used_by` is not empty. ADR 0010. | Release-then-claim for an edit: the port is briefly free and another process can take it. Page-only rules: the page and the command line would drift. Keeping D10: Michel asked for the console. |
| D15 | **Red zones are troll's own deny list, stored in `registry.toml`** as `[[zone]]` entries (label, optional reason, ports and ranges, enabled). A claim, a pinned app port or `troll init`'s service port inside an enabled zone is refused, and the refusal names the zone. Automatic allocation (leases, unpinned app components) skips zoned ports without naming a zone, counting them as taken, so it can report the range as exhausted. Enabling or disabling a zone never releases, moves or hides anything: an existing claim or lease inside a newly enabled zone is reported as a conflict for the user to resolve. A zone is troll policy only; it changes no system, firewall or other program. `troll init` offers a "well-known ports" zone (0–1023) when no zone labelled `well-known` exists, enabled or not; the offer lists existing claims and leases in that range and defaults to yes when there are none and to no when there are (ADR 0014). Storing zones in the registry raises the schema to 2; a schema-1 file is read as before and written as 2 on its next write (the `.bak` keeps the schema-1 copy). ADR 0011. Source: `docs/ideas/port-management-improvements.md` section 5. | Zones in `config.toml`: hand-edited, never written by the service, and invisible to the other surfaces' locking. A firewall rule: system configuration, outside troll's job. |
| D16 | **A web link is a field, never a URL.** A permanent claim may carry `web = { scheme = "http", path = "/" }` (scheme `http` or `https`, default `http`; path starts with `/`, characters `[A-Za-z0-9._~/-]`, 128 at most). The page builds the link itself: `127.0.0.1` for a bind of `127.0.0.1` or `0.0.0.0`, `[::1]` for `::1` or `::`, and no link for any other bind. It opens with `target="_blank" rel="noopener noreferrer"`. The command line shows the same link in `troll list` and `troll check`. ADR 0012. The console also labels passive guesses Likely under [ADR 0023](../adr/0023-likely-web-links.md). | A stored free-form URL: claims are written by agents and harnesses, and a stored URL is a `javascript:` or phishing vector on the dashboard. Probing ports over HTTP to guess which serve a page: it sends requests to other people's servers. |
| D17 | **An app is a named group of ports, reserved and acted on together** (Michel, 2026-12-01). An app is every permanent entry with the same `project`; each entry may carry a `component` label (`[a-z0-9-]{1,32}`, unique inside the app: `frontend`, `backend`, `pgdb`, `redis`), which names it and its environment variable (`PORT_FRONTEND`). `troll app reserve <app> --components frontend,backend,pgdb:service,redis:service` picks one free port per component **under one lock, all or nothing** (not claimed, not listening, not in an enabled zone) from the **app range, 10000–19999 by default** (configurable; an explicit app range that overlaps the lease range or the operating system's range is a startup error; when no app range is set and the default overlaps an explicitly set lease range, troll derives the largest span from 1024 upward that overlaps neither the lease range nor the operating system's range, keeping the lower span on a tie, uses it only if it holds at least 1000 ports, and says so), preferring the lowest contiguous block and otherwise taking the lowest free ports and saying so; `--port backend=8100` pins one component. A pinned port must be unregistered and outside every enabled zone, but it may lie outside the app range and may register a port that is already listening. A `:service` suffix sets `role = "service"` on that entry (D12). App actions are single locked updates: show, add or remove a component, edit a component (any D14 field, its web link included), and release the whole app, which needs the app's name typed back as confirmation and is refused while another project lists one of its ports in `used_by`, as a single release is. `troll env <app>` prints the `PORT_<COMPONENT>` lines for a shell or a `.env`. **Temporary stacks** use the same idea on leases: `troll lease --group frontend,backend,…` leases one port per component under one lock with a shared `group` id; renew and release take `--group <id>`; `troll with --group frontend,backend,… -- <command>` exports `PORT_<COMPONENT>` and, when the command exits, attempts to release the whole group, checked against the group's holder and each lease's port and lease time, with the same exit-code rule as D8. The `component` and `group` fields land in schema 2 with D15. ADR 0013. Source: `docs/ideas/port-management-improvements.md` section 7. | Leaving apps implicit in `project`: no way to ask for four ports at once, and four separate claims race with each other. A separate `[[app]]` table: a second place to keep in step with the claims; the entries already carry their project. Allocating apps from the lease range: app ports are permanent and would crowd out leases. |
| D13 | **Linux first, then macOS, then Windows** (Michel, 2026-11-29). Version 0.1.0 is Linux only. macOS and Windows are phases 6 and 7 of this plan, each with its own release. From task 1.1 on, everything that differs by platform sits behind a trait in `troll-probe` or a `platform` module (listener probe, config and state paths, service install, terminal colour), so the core never assumes Linux. | Building all three at once: three untested platforms delay the fix for the machine that has the problem. Linux-only code paths in the core: the later ports would become rewrites. |
| D11 | **The maintainer's house layout** for the three surfaces and the agent plugins: `integrations/claude-code/`, `integrations/codex/`, `.claude-plugin/marketplace.json`, `.agents/plugins/marketplace.json`, `AGENTS.md`. | Inventing a new layout per tool. |
| D12 | **Apps and backend services get the same mechanism and separate sections.** Both are permanent entries in the same registry, so one check answers "is this port free?". Each entry carries `role = "app"` or `role = "service"` (Redis, PostgreSQL, a message broker, anything in a container that apps depend on). A service entry may also carry `container` (the Docker container that publishes the port) and `used_by` (the projects that depend on it). `troll list` shows Services and Apps as two sections. The web page, as approved at gate G3, shows an Apps section for every project with several permanent entries or a component label, with its services among its members, and then a "Services and single claims" section where a project's one unlabelled claim of either role appears; the grouping is presentation only. `troll release` on a service that lists `used_by` is refused without `--force-shared`. Michel asked 2026-11-29 whether they should differ; this is the planner's answer. | Two registries or two tools: a port is one namespace, and splitting it brings back the collision the tool exists to prevent. Identical treatment with no field: a shared database port would look like one project's property, and its owner could release it under everyone else. |

### 3.3 House conventions the executor must match

- **Shape:** pinned `axum = "=0.8.9"` and `rmcp` with features `server`, `macros`, `transport-io`; the house layout used `rmcp = "=3.9.0"`, and task 1.2's vetting pinned `=3.12.0`; the Codex plugin's `.mcp.json` runs `"command": "troll", "args": ["mcp"]`.
- **Help and the agent guide:**
  - a banner and identity line, then gold-titled sections of aligned rows, the first section titled `IF YOU ARE AN LLM:` and pointing to `--llm-guide`;
  - colour only when standard output is a terminal and `NO_COLOR` is unset or empty (no-color.org: a present, non-empty `NO_COLOR` of any value disables colour; an empty one does not); plain text otherwise, so agents and pipes get no escape codes;
  - `--llm-guide` prints a short guide embedded at compile time with `include_str!`; `--llm-guide --full` prints the complete manual;
  - a global `--color <auto|always|never>` flag;
  - subcommand `--help` stays clap's own.
- **Setup wizard:** a vendored copy of the parts of the maintainer's `setup-wizard-core` (tag `v0.1.4`) that `troll init` needs, under `crates/troll/vendor/setup-wizard/`, released here under MIT by his grant of 2026-11-29 (ADR 0003). No git or registry dependency on it. It renders only: no prompting, no input, no colour policy. Drive it behind a `Prompter` trait so the flow is tested without a terminal.
- **Toolchain:** Rust 1.98.1, edition 2024, `rust-toolchain.toml` with `rustfmt` and `clippy`. Dependencies pinned with `=`. File locking uses the standard library's `File::lock`, so no locking crate.
- **Repository:** public, solo maintainer, pushes to `main`. `LICENSE` is MIT, Copyright (c) 2026 Michel Abboud.
- **Gate:** a local `just ci`. A hosted CI workflow is a later task (backlog).
- **Every new direct dependency is vetted on the web and recorded** under `docs/reports/` before it is added.

### 3.4 Data model (this is the spec)

```toml
# registry.toml — managed by troll. Do not edit by hand; use `troll`.
schema = 2                      # this example uses schema-2 fields

[[permanent]]
port = 8123
bind = "127.0.0.1"
project = "notes-app"           # [a-z0-9._-]{1,64}
service = "web UI"               # free text, 120 chars max, no control chars
claimed = "2026-06-13"
claimed_by = "agent@notes-app"   # free text, 80 chars max
role = "app"                    # "app" | "service"; default "app"
web = { scheme = "http", path = "/" }   # optional (D16); the page builds the link
component = "frontend"           # optional (D17); [a-z0-9-]{1,32}, unique inside the project

[[permanent]]
port = 6379
bind = "127.0.0.1"
project = "shared-cache"
service = "Redis"
role = "service"
container = "shared-redis"      # optional; a name, never used to touch the container
used_by = ["notes-app", "blog"] # optional; projects that depend on it
claimed = "2026-06-13"
claimed_by = "admin"

[[lease]]
port = 20017
bind = "127.0.0.1"
project = "blog"
purpose = "preview for review"
holder = "agent@blog"
holder_pid = 12345              # optional
group = "g-7f3a"                 # optional (D17); [a-z0-9-]{1,64}, shared by the leases of one temporary stack
component = "api"                # optional (D17); set with group
leased_at = "2026-11-29T10:00:00Z"
expires_at = "2026-11-30T10:00:00Z"

[[zone]]                         # schema 2 (D15)
label = "well-known"             # [a-z0-9._-]{1,64}, unique
reason = "system ports"          # optional, 120 chars max
ports = ["0-1023"]               # single ports or inclusive ranges
enabled = true
```

Any schema-2 field (`[[zone]]`, `web`, `component`, `group`) means the file says `schema = 2`; a schema-1 file carries none of them, and a file that mixes `schema = 1` with a schema-2 field is refused as mixed-schema. Every entry's tag for `If-Match` is computed (a hash of the entry's canonical form), never stored.

Lease states, computed and never stored: **active** (not expired), **overdue** (expired, port still listening), **reclaimable** (expired and silent, or, before expiry, `holder_pid` set, confirmed dead and the port silent), **unknown** (the holder's liveness or the listener could not be determined). The sweep deletes only reclaimable leases; an unknown lease survives.

Defaults, all named constants and all in `config.toml`: lease duration 24 h, maximum 7 days, lease range 20000–24999, sweep interval 1 h, service port (claimed as the first permanent entry at `troll init`; the wizard proposes one after checking it is free).

### 3.5 Command surface

```
troll                         banner and short help
troll --help | --llm-guide [--full] | --version | --color <auto|always|never>
troll init                    setup wizard: shows the resolved registry home and asks to use it (choose another with `registry_home` in config.toml before init), ranges, service port; agent plugins come from `troll setup`
troll setup <claude|codex|service>   one integration (non-interactive); claude and codex write a local plugin package and print the host's install commands
troll doctor                  registry readable, ranges sane, service state, drift counts
troll claim <port> --project P --service S [--bind A] [--role app|service] [--container C] [--used-by P,...] [--web PATH] [--web-scheme http|https]   permanent
troll lease --project P --purpose S [--for 24h] [--pid N] [--group a,b,...] prints the port (or PORT_<COMPONENT> lines for a group)
troll renew <port> [--for 24h]
troll release <port> [--if-tag T]
troll edit <port> [--service S] [--role app|service] [--bind A] [--used-by P,...] [--container C | --clear-container] [--web PATH | --no-web] [--web-scheme http|https]   (D14)
troll lease-edit <port> [--purpose S] [--expires-in 24h]   (D14; within the maximum lease)
troll app <reserve|list|show|add|remove|edit|release> <app> [--components a,b:service,...] [--port a=N] [--if-tag T]   (D17; --if-tag on release: the app member-set tag)
troll env <app>               PORT_<COMPONENT>=N lines for a shell or .env   (D17)
troll zone <add|list|enable|disable|edit|remove> [<label>] [--ports 0-1023,5432] [--reason S | --no-reason] [--if-tag T]   (D15; --if-tag on remove; edit takes no tag)
troll with [--project P] [--purpose S] [--group a,b,...] -- <command...>
troll check <port>            registry entry, listener, verdict: free | claimed | in use
troll list [--json] [--kind ours|system|third-party] [--role app|service] [--drift]
troll sweep [--dry-run]
troll import-legacy <dir> [--dry-run]
troll serve [--port N]        HTTP API and web page, plus the hourly sweep
troll mcp                     MCP server over standard input and output
```

Every command takes `--json`. Exit codes: 0 success, 1 failure, 2 usage error, 3 refused (port taken, range exhausted, not the holder), 4 registry locked past the timeout.

HTTP API: `GET /api/v1/ports`, `GET /api/v1/ports/{port}`, `GET /api/v1/drift`, `POST /api/v1/leases`, `POST /api/v1/leases/{port}/renew`, `DELETE /api/v1/leases/{port}`, `POST /api/v1/sweep`, `GET /healthz`. Added by D14 (phase 4W): `POST /api/v1/claims`, `PATCH /api/v1/claims/{port}`, `DELETE /api/v1/claims/{port}` (a service with `used_by` needs `?force_shared=true`), `PATCH /api/v1/leases/{port}`, `GET /api/v1/zones`, `POST /api/v1/zones`, `PATCH /api/v1/zones/{label}`, `DELETE /api/v1/zones/{label}`; added by D17: `GET /api/v1/apps`, `GET /api/v1/apps/{app}`, `POST /api/v1/apps` (reserve), `POST /api/v1/apps/{app}/components`, `DELETE /api/v1/apps/{app}/components/{component}`, `DELETE /api/v1/apps/{app}?confirm={app}`; a component edit is the claim `PATCH`. Added by the batch D fixes (D14, the G3 rulings): `POST /api/v1/lease-groups/{group}/renew` and `DELETE /api/v1/lease-groups/{group}`. Every `PATCH` needs `If-Match` with the entry tag from the last `GET` (412 when stale). `If-Match` is optional on `DELETE /api/v1/claims/{port}`, `DELETE /api/v1/apps/{app}/components/{component}` and `DELETE /api/v1/zones/{label}`, and on `DELETE /api/v1/apps/{app}`, where it carries the app member-set tag that `GET /api/v1/apps` and `GET /api/v1/apps/{app}` return. It is also optional on `DELETE /api/v1/leases/{port}`, where it carries the lease's entry tag and is checked under the store lock beside the existing `leased_at` check, and on `DELETE /api/v1/lease-groups/{group}`, where it carries the group tag, computed over the stack's complete member set, that stack rows in `GET /api/v1/ports` and the stack create and renew replies return. When sent, a stale tag gets 412 and changes nothing. `POST /api/v1/sweep` with `dry_run` false may carry `leases: [{port, protocol, bind, leased_at}]` (the rows the user saw) and then removes only those still reclaimable. Every mutating route needs the token, an allowed `Host` and the served `Origin`; a request with no `Origin` header is refused like a wrong one.

MCP tools: `troll_check`, `troll_list`, `troll_lease`, `troll_renew`, `troll_release`, `troll_claim`; added by D14 and D15: `troll_edit`, `troll_lease_edit`, `troll_zone` (add, list, enable, disable, edit, remove; edit takes label, tag, reason and ports); added by D17: `troll_app` (reserve, show, add, remove, edit, release) and a `group` argument on `troll_lease`; added by the batch D fixes: `troll_renew` and `troll_release` accept a group target (a whole temporary stack by group id, the server as holder), and `troll_release` accepts a claim target that releases one permanent claim (optional `force_shared` and `tag`).

### 3.6 How kind and project are decided

For each listening socket: find the owning process; if its working directory or executable is under a configured project root (default `~/projects`), kind is *ours* and project is the git top-level folder name below that root, or, when no Git marker is found there, the first folder under the root. If the executable matches the configured third-party list (default: `docker-proxy`, `com.docker.*`, `wslrelay`, `qemu-system-*`, `adb`), kind is *third-party*. If the owner is another user or cannot be read, kind is *system*. Unknown is shown as *unknown*, never guessed.

## 4. Crate layout

One workspace, edition 2024:

- `crates/troll-core` — registry model, locked store, lease logic, sweep, drift, validation. No network, no terminal.
- `crates/troll-probe` — `ListenerProbe` trait and the Linux implementation (parses `/proc/net/tcp` and `/proc/net/tcp6`, maps socket inodes to processes through `/proc/<pid>/fd`). Other platforms compile to a probe that returns a clear "not supported on this platform yet" error until their phase lands.
- `crates/troll` — the binary: clap, help, wizard, `serve` (axum), `mcp` (rmcp), embedded page under `crates/troll/web/`.

## 5. Tasks

Each task ends with the full close-out chain (tests shown, docs, `VERSION`, one commit, `checkpoint/<VERSION>` tag, push). Risk markers: `[FLOOR]` touches the security floor and gets a deep review of its own; `[JUDGMENT-HEAVY]` means re-read section 3 first.

### Phase 1 — core (batch A)

| # | Task | Files | Acceptance |
|---|---|---|---|
| 1.1 | **Done 2026-11-29 (`checkpoint/0.0.1`).** Create the repository `michelabboud/troll`, public from its first commit; workspace skeleton; every file rule 5.1 requires; `CLAUDE.md` with `Dev mode: mvp`; `docs/security/backlog.md` with the two hardening entries from section 2; `justfile` with `ci` (fmt check, clippy `-D warnings`, tests); this plan. | repo root | `just ci` green on an empty workspace. |
| 1.2 | Dependency vetting report for clap, serde, toml, tokio, axum, rmcp, time handling. The setup wizard is vendored (ADR 0003), so the report records its source tag and commit instead of vetting it as a dependency. Prefer the standard library; add nothing not listed in the report. | `docs/reports/2026-..-dependency-vetting.md` | Report lists version, advisories checked, alternative considered, for each. |
| 1.3 | Registry model, validation, and the locked store (lock, temp file, fsync; the first write publishes by hard link and makes no backup, later writes keep the previous bytes as `.bak` and then rename). ADR 0001: file under lock as source of truth. ADR 0002: three tiers. `[FLOOR]` | `troll-core/src/{model,store,validate}.rs` | Unit tests for round trip, every validation failure, a corrupt file (refused with a clear error, never overwritten), and a crash between temp write and rename. |
| 1.4 | Claim, lease, renew, release, lease states, sweep. Range allocation picks the lowest free port in range that is also not listening. `[JUDGMENT-HEAVY]` | `troll-core/src/{lease,sweep}.rs` | Tests: a `used_by` service refuses release without `--force-shared`; expiry, overdue is never reclaimed, dead `holder_pid` reclaims early, range exhausted returns exit-3 error. **Concurrency test: 32 threads and 4 processes lease at once; every returned port is unique.** |
| 1.5 | Linux listener probe and the kind and project classifier. | `troll-probe/src/{lib,linux,classify}.rs` | Test binds a real socket on port 0 and finds itself with the right process id; fixture tests for `/proc/net/tcp` parsing, IPv6, and an unreadable process. |

### Phase 2 — command line (batch A continues)

| # | Task | Files | Acceptance |
|---|---|---|---|
| 2.1 | clap command tree for every command in 3.5, `--json`, exit codes. | `troll/src/{main,cli,commands/*}.rs` | Integration tests run the binary against a temporary registry home for each command, including each refusal. |
| 2.2 | House help: banner, sectioned help, colour detection, `--color`, `--llm-guide` and `--full`. | `troll/src/help.rs`, `docs/llm-guide.md`, `docs/llm-guide-full.md` | Test: piped output contains no escape byte; `NO_COLOR=1` on a terminal contains none, an empty `NO_COLOR` still colours; `--color always` contains some. Guide is embedded (binary run from an empty directory prints it). |
| 2.3 | `troll with`: lease, export `PORT` and `TROLL_PORT`, run the child, pass on a received stop signal to that child only (ADR 0004, never escalated), release on exit, return the child's exit code. | `troll/src/commands/with.rs` | Tests: release after normal exit, after a failing child, and after SIGTERM to `troll`. Needs a vetted signal-sending crate first (a vetting note under `docs/reports/`, per task 1.2's rule). |
| 2.4 | `troll doctor` and `troll list --drift` (listening but unclaimed; claimed but silent; leases expiring within 2 h). | `troll/src/commands/{doctor,list}.rs` | Integration test with a seeded registry and one real listener. |

**Batch A review** (mechanical and deep, side by side) runs against the 2.4 commit.

### Phase 3 — service, page, MCP (batch B)

| # | Task | Files | Acceptance |
|---|---|---|---|
| 3.1 | `troll serve`: axum on 127.0.0.1, the API in 3.5, `Host` allowlist, token on mutating routes, refusal of a non-loopback bind, hourly sweep task, graceful shutdown. `[FLOOR]` | `troll/src/serve/*.rs` | Tests: wrong `Host` gets 403; mutating call without token gets 401; with token succeeds; bind to `0.0.0.0` refused at start; token absent from logs. |
| 3.2 | Web page: Apps, then "Services and single claims" (D12), then Leases and Unregistered; each a table (port, status, owner, kind, tier, lease expiry), three drift counters, filter by kind, release and sweep buttons with an in-page confirmation, refresh every 5 s. Light and dark. | `troll/web/{index.html,app.js,style.css}` | Playwright or equivalent check: table renders from a seeded registry; release removes the row; page works with JavaScript fetch failing (shows the error, no blank page). |
| 3.3 | `troll mcp` with the six tools; tool descriptions say when to lease and when to bind port 0. | `troll/src/mcp.rs` | Test drives the server over standard input and output: list tools, lease, check, release. |
| 3.4 | Vendor the needed modules of setup-wizard-core `v0.1.4` into `crates/troll/vendor/setup-wizard/` per ADR 0003 (only what `init` uses; a `PROVENANCE.md` with source URL, tag, commit and the list of files; the MIT notice Michel granted; no edits in place beyond removing unused modules), then build the `troll init` wizard on it behind a `Prompter` trait; `troll setup service` writes a `systemd --user` unit (not enabled without a yes in the wizard); non-interactive `--yes` path. | `troll/vendor/setup-wizard/*`, `troll/src/{wizard,setup}/*.rs` | `PROVENANCE.md` present and `Cargo.toml` names no wizard dependency; wizard flow unit-tested with a scripted prompter; off a terminal `init` exits 2 with the `--yes` hint. |

### Phase 4 — skills, migration, rules (batch B continues)

| # | Task | Files | Acceptance |
|---|---|---|---|
| 4.1 | `troll import-legacy`: read the old folder (both schemas, `.toml`, `.md`, `.json`), and write a report with three lists: permanent candidates (port below 32768, not marked released), dead claims, and unparseable files. `--dry-run` is the default; it prints the report and writes no registry entry, though reading an existing registry home can create its lock file. `--apply` writes the permanent candidates to the registry as one locked, all-or-nothing batch and deletes nothing (section 1 item 4). `[JUDGMENT-HEAVY]` | `troll-core/src/legacy.rs` | Fixture test with anonymised samples of each legacy shape; `--apply` test: a batch with one invalid entry writes nothing, a valid batch writes every candidate under the registry lock, and the old folder is unchanged either way. Timing check (Michel's approval 2026-11-29, recorded in `BACKLOG.md`; gate G2 finding 4; built at 0.0.89): `crates/troll-core/tests/scale.rs`, `times_load_and_locked_update_at_1_000_entries`, builds a 1,000-entry registry of generated sample data, never real claim files (800 claims, 120 app components, 78 leases of which 48 sit in 16 stacks, 2 zones) through the store's writer, then takes the median of 5 samples of `Store::load` and of one locked `Store::update` that adds a lease, checked by reloading. It fails only past 650 ms for the load and 1,650 ms for the update, about 15× the debug medians measured 2026-12-05 (40.7 ms and 107.6 ms), so a busy host does not flake; it runs in `just ci`, and the README states that troll is tested at 1,000 entries. A failure that would force these limits up is the trigger to reopen SQLite. |
| 4.2 | Claude and Codex plugins and skills, in the layout of D11. The skill text: the three tiers, "tests bind port 0", apps versus shared services, when to lease, `troll with`, never hand-write a claim file. `troll setup claude` and `troll setup codex` write each as a local plugin package and print the commands that install it on the host. | `integrations/claude-code/**`, `integrations/codex/**`, `.agents/plugins/marketplace.json`, `.claude-plugin/marketplace.json`, `AGENTS.md` | Both plugin manifests validate; a fresh Claude session lists the skill and the six MCP tools. |
| 4.3–4.5 | The maintainer's rollout on his own machines (migration of his existing claim folder, his agents' rules, letters to the projects whose harnesses wrote claims). Tracked in his private notes. | — | — |

**Batch B review** runs against the 4.2 commit.

### Phase 4W — the web console (batch D; revision 2026-12-01, approved the same day)

Runs before phase 5, so the one `v0.1.0` release review covers the console once. Order: 4.6 → 4.7 → 4.8 → 4.9 and 4.10 (parallel lanes, separate files) → 4.12 → 4.13. Task 4.11 is design only and may start at once; 4.12 waits for gate G3.

| # | Task | Files | Acceptance |
|---|---|---|---|
| 4.6 | Core model and store for the console: schema 2 (`[[zone]]`, `web` on permanent entries), reading schema 1 unchanged and writing 2; the edit operation for permanent entries and the lease edit (purpose, expiry within the maximum) under the lock with an entry-tag check; the service-to-app refusal while `used_by` is not empty. The `component` and `group` fields of D17 land in the same schema. ADRs 0010, 0011, 0012. `[FLOOR]` `[JUDGMENT-HEAVY]` | `troll-core/src/{model,store,validate,edit}.rs`, `docs/adr/0010-*`–`0012-*` | Tests: schema-1 file round-trips and is written as 2 with its `.bak` still schema 1; a stale tag is refused and writes nothing; an edit never leaves the port unclaimed (concurrency test: an edit and 16 claimers on the same port, the claimers all refused); every new field's validation failure; a `web` path outside the character set is refused. |
| 4.7 | Apps and stacks (D17): `app reserve` under one lock, all or nothing, from the app range (contiguous block first, then lowest free, said in the result), pinned components, `:service` components; add, remove, edit and release of components and of the whole app as single locked updates, with the `used_by` refusal and the typed-name confirmation; lease groups with a shared id, renewed and released together; `troll with --group` and `troll env`. ADR 0013. `[JUDGMENT-HEAVY]` | `troll-core/src/{app,lease}.rs`, `troll/src/commands/with.rs`, `docs/adr/0013-*` | Tests: reserving four components returns four distinct free ports or writes nothing (one pinned port already taken refuses the whole reserve); **concurrency test: 8 processes each reserve a 4-component app at once, all 32 ports unique;** an app release refused while another project lists one of its ports; `troll with --group a,b` exports `PORT_A` and `PORT_B` and leaves no lease after exit, after a failing child and after SIGTERM. |
| 4.8 | Red-zone enforcement: a claim, a pinned app port and `init`'s service port inside an enabled zone are refused with the zone named; lease and app allocation skip zoned ports; overlaps with existing entries are reported by `troll doctor`, `troll list --drift` and the zone commands, and never released; the well-known zone offered by `init` as D15 describes. | `troll-core/src/{zone,lease}.rs`, `troll/src/wizard/*` | Tests: a lease never returns a port in an enabled zone (exhaustion inside the range counts zone ports as taken); enabling a zone over a live claim reports one conflict and changes nothing else; disabling allows the port again only after the normal listener check. |
| 4.9 | Command line and MCP parity: `troll edit`, `troll lease-edit`, `troll zone …`, `troll app …`, `troll env`, `--group` on `lease` and `with`, `--web` and `--web-scheme` on `claim` and `edit`; `troll list` and `troll check` show the link; MCP tools `troll_edit`, `troll_lease_edit`, `troll_zone`, `troll_app`, and `group` on `troll_lease`; help, `--llm-guide` and `--full` updated. | `troll/src/commands/{edit,zone}.rs`, `troll/src/mcp.rs`, `troll/src/help.rs`, `docs/llm-guide*.md` | Integration tests for each command and each refusal (exit 3 with the zone or tag named); MCP test drives an edit and a zone round trip. |
| 4.10 | HTTP routes of section 3.5 for D14, D15 and D17, with the `Origin` check on every mutating route, `If-Match` on every `PATCH`, a 64 KiB body limit, and the CSP header on the page. `[FLOOR]` | `troll/src/serve/*.rs` | Tests: wrong `Origin` 403; missing token 401; stale `If-Match` 412; oversized body 413; releasing a `used_by` service without `force_shared` refused; every route's success path; token absent from logs. |
| 4.11 | **Design pass for the redesign** (Michel: "redesign the webui"): a short design brief (who reads the page, what they do first, the layout of Services, Apps (shown as groups with their components, group actions and each component's link), Leases and stacks, Unregistered and Zones, the edit and confirmation flows, light and dark) and a static mockup of the main screens with realistic fake data. No code in the product. | `docs/design/2026-12-..-console-design.md` and the mockup | **Gate G3:** Michel approves the design (or marks it up) before task 4.12 starts. |
| 4.12 | Build the approved design: the tables with their actions (claim, edit, release; app reserve, add or remove a component, release the whole app; lease, edit a single lease (a stack's members are edited one at a time), renew and release, singly or by group; zone add, enable, disable, remove), forms that validate as the core does and show the core's refusal text, in-page confirmations, clickable web links per D16, refresh every 5 s that does not wipe a form being typed. Plain HTML, CSS and JavaScript embedded in the binary (D9); no external asset. | `troll/web/{index.html,app.js,style.css}` | Browser checks (Playwright or equivalent) against a seeded registry: each action round-trips; a registry string containing `<script>` renders as text; a link opens `http://127.0.0.1:<port><path>` in a new tab and a claim bound elsewhere shows no link; fetch failure shows the error, not a blank page; light and dark both readable. |
| 4.13 | Docs and skills for the console: README section with screenshots, `docs/guides/` page for the console, skill text (apps and `troll app reserve` for a new project, `troll with --group` for a temporary stack, zones, web links, "edit, never release and re-claim"), the CHANGELOG. Then the batch D reviews. | `README.md`, `docs/guides/*`, `integrations/**` | A new contributor can claim, edit, zone and open a link from the guide alone; skill text names the new MCP tools. |

### Phase 5 — release

| # | Task | Acceptance |
|---|---|---|
| 5.1 | Docs: `README.md`, `ARCHITECTURE.md`, `RUNBOOK.md` (start, stop, ports, after-reboot check), `docs/guides/` for the three surfaces. | A new contributor can install and lease from the README alone. |
| 5.2 | **Release gate G2:** the maintainer's high deep review, then `v0.1.0`, `cargo install --path crates/troll`, `troll init`. | Review ruled; `troll doctor` green. |

### Phase 6 — macOS (after v0.1.0, its own release)

| # | Task | Acceptance |
|---|---|---|
| 6.1 | macOS listener probe behind `ListenerProbe` (`lsof -nP -iTCP -sTCP:LISTEN -F` parsing, or `libproc` if vetting prefers it), paths under `~/Library/Application Support/troll` for state and the same registry-home setting, kind classification list for macOS (Docker Desktop, `mDNSResponder`, `rapportd`). | Fixture tests for the parser; on a real Mac, the self-bind test finds its own socket. |
| 6.2 | `troll setup service` writes a `launchd` user agent; the reserved-range check reads `sysctl net.inet.ip.portrange.first` and `.last`. | Unit tests with a scripted prompter; range overlap is a startup error. |
| 6.3 | Run the full suite and section 12 on a real Mac; record what could not be run. Release `v0.2.0`. | Suite green on macOS, or each gap listed as unverified. |

### Phase 7 — Windows (after phase 6, its own release)

| # | Task | Acceptance |
|---|---|---|
| 7.1 | Windows listener probe (`GetExtendedTcpTable` through the vetted `windows-sys` crate, or parsing `netstat -ano` if vetting refuses the dependency), process names through the same API, paths under `%APPDATA%\troll`. `[JUDGMENT-HEAVY]` | Self-bind test finds its own socket on Windows. |
| 7.2 | Excluded-range awareness: Windows reserves port blocks (`netsh int ipv4 show excludedportrange`); WinNAT is known to reserve ports such as 5432. `troll check` and the allocator treat an excluded port as not free and say why. | Fixture test for the parser; `troll doctor` lists the excluded ranges. |
| 7.3 | Terminal colour: enable virtual-terminal processing before any escape code is written (the wizard library does not do it; see its README), with plain text as the fallback. File locking verified on NTFS by `troll doctor`'s self-test. `troll setup service` registers a per-user scheduled task at logon. | No escape bytes when redirected; lock self-test passes; concurrency test from task 1.4 passes on Windows. |
| 7.4 | Run the full suite and section 12 on a real Windows machine; the WSL case is documented: a `troll` inside WSL sees only WSL's listeners. Release `v0.3.0`. | Suite green on Windows, or each gap listed as unverified. |

## 6. Coordination

- **Worktrees:** one per concurrent lane, beside the repository, each with its own cargo target directory. Never under `/tmp`, `/dev/shm` or `/mnt/wsl`.
- **Phases 1 and 2 are sequential** (shared core). In phase 4W, 4.7 follows 4.6 (both touch the core model); 4.9 and 4.10 may run as parallel lanes after 4.8; 4.11 runs beside everything (design only). In phase 3, tasks 3.1, 3.3 and 3.4 touch separate files and may run as parallel lanes; 3.2 follows 3.1.
- **The console redesign line (Michel, 2026-12-05).** He ordered that the console redesign (`docs/plans/2026-12-04-console-redesign-plan.md`) proceed now, on its own line `redesign/r1-2`, cut from `main`: tasks 8.1 and 8.4 are merged there and 8.5 runs in a lane. Nothing merges into the v0.1.0 candidate without his word.
- **Evidence** is the pushed commit and its test output, never a message saying it is done.
- Who runs which task, and the review seats, are the maintainer's and live in his private notes.

## 7. Agent guidance (for task 4.2's skill text)

> **Ports come in three tiers, and a shared backend service is marked as one.** *Permanent:* a long-lived app claims its port in the registry. *Leased:* work that must know its port before it starts takes a lease from the reserved range; a lease expires. *Ephemeral:* a test, a fixture or any throwaway server binds port 0, reads back the port the operating system gave it, and registers nothing. A test never binds a fixed port and never frees a port or stops a process to get one. A backend service that several projects use is claimed once, marked as a service, with the projects that depend on it; only its owner releases it. Use `troll` for every claim, lease and check, and never write a registry file by hand.

## 8. Contingencies

- **Docker Desktop's published ports do not appear in `/proc/net/tcp` inside WSL, or appear under `wslrelay`:** classify what is visible as third-party and record the gap in `RUNBOOK.md`. Do not call the Docker API in version one.
- **`File::lock` behaves differently on the registry's filesystem (network or Windows mount):** `troll doctor` detects it with a self-test and refuses to run on that path. Do not add a locking crate without a vetting report.
- **rmcp's API changes between versions:** the house layout was built on 3.9.0, and troll pins `=3.12.0` (task 1.2's vetting); follow rmcp's own examples for 3.12.0. If a newer rmcp is required, vet and record it first.
- **The importer finds a live listener inside the leased range:** list it in the report and exclude that port from allocation. Never move someone's port.
- **Anything not covered here: stop and report. Do not improvise around an undocumented obstacle.**

## 9. Gates (the only stops)

- **G3 — task 4.11 (revision 2026-12-01):** Michel approves the console design before task 4.12 builds it. The redesign is a matter of his taste, so the design is shown, not assumed.
- **G2 — task 5.2:** the release review for `v0.1.0`. The `v0.2.0` and `v0.3.0` releases each get the same gate.
- **A real Mac and a Windows machine are needed for 6.3 and 7.4.** If none is reachable, that task waits and says so; it is never marked done from fixtures alone.
- A blocking review finding; a real blocker escalated with `ESCALATE:`; the maintainer's word.

## 10. Out of scope

- macOS and Windows work before `v0.1.0` is released on Linux (D13).
- UDP ports, and ports inside containers or other network namespaces.
- Killing, restarting or signalling any process (D7), except the one `troll with` exception of ADR 0004.
- A non-loopback service, remote machines, or a multi-host registry.
- A dashboard panel in another tool. The API makes it a small later task.
- Web links on leases, and port pools beyond the one app range (`docs/ideas/port-management-improvements.md` section 4): not in phase 4W unless the maintainer adds them. (Port groups were added as D17 at his word, 2026-12-01.)
- A crates.io release before `v0.1.0` (a name placeholder is the maintainer's call).

## 11. Settled before the first commit

1. **Public from day one** (Michel, 2026-11-29). The repository's history starts with a clean first commit.
2. **The setup wizard is vendored** under this repository's MIT licence by the maintainer's grant (ADR 0003). Nothing private is needed to build troll.
3. **The crates.io name** `troll` is to be reserved with an empty placeholder crate by the maintainer.

## 12. End-to-end verification

Run the walkthrough in a dedicated shell with a private configuration and
state directory. Give every participating terminal and MCP client those same
two absolute paths. Keep the fixture registry separate from any live service.

```sh
verify_home=$(mktemp -d) &&
export XDG_CONFIG_HOME="$verify_home/config" XDG_STATE_HOME="$verify_home/state" &&
troll init --yes
```

1. `just ci` green on `main`.
2. `troll lease --project troll-plan-expiry --purpose verification --for 1m --json` returns a port in 20000–24999 and its `leased_at`. Check that port with `troll check <port>`. After the returned `expires_at`, verify the port is silent and check that `troll sweep --dry-run --json` lists the same port and start time. If the lease is kept, inspect the listener and preview again before proceeding. In this private registry, confirm the fixture is the only lease, then run `troll sweep` and verify it removed that lease. Permanent claims and all processes stay in place.
3. In a dedicated terminal, `demo=$(mktemp -d) && printf '<h1>troll</h1>\n' > "$demo/index.html" && troll with --project troll-plan-demo --purpose verification -- sh -c 'exec python3 -m http.server --bind 127.0.0.1 --directory "$1" "$PORT"' sh "$demo"` serves the demo directory on loopback. Check that the demo port shows as leased and listening in `troll list` from another terminal. Confirm your `troll with` command is the foreground job in the demo terminal, then press Ctrl-C there. It interrupts that job, leaves unrelated processes running, and triggers a lease release attempt. Check the command's result and the port to verify cleanup.
4. Sixteen shells sharing the fixture registry run `troll lease --project troll-plan-load --purpose verification --json` at once. Check that they return sixteen different ports and keep the replies for the HTTP checks.
5. Work through the [startup preflight](../../RUNBOOK.md#startup-preflight) with the two exported bases above, so the registry this launch opens is established as the fixture and not your real one, then start `troll serve --port 0` for the fixture registry in its own terminal. Each store operation resolves the configured registry path once, when the operation starts (ADR 0019), and each of the service's automatic sweeps is a new operation, so keep the exported bases stable for the fixture's lifetime. Use the printed address for the remaining HTTP checks. A GET to `/api/v1/ports` with `Host: evil.example` returns 403. For a lease you made in step 4, check its port and original timestamp. Send a `DELETE` to its lease route with that `leased_at`, the matching loopback `Origin` and no token. Expect 401 and verify the lease stays registered and processes keep running.
6. `troll --help | cat` contains no escape codes; `troll --llm-guide` prints the guide from any directory.
7. The web page shows the drift and zone conflict counts matching `troll list --drift --json`.
8. Point a fresh Claude session and a fresh Codex session at the fixture registry. In each, take a lease through MCP and release it using the port and `leased_at` from that session's own lease reply. Verify each release leaves the other leases and all processes in place.
9. (Phase 4W) Use the [console claim exercise](../guides/console.md#claim-a-port-open-its-link-and-edit-the-claim) in the fixture registry. Pick the port by the runbook's [fixed-port check](../../RUNBOOK.md#check-a-fixed-port) — a `free` verdict, outside every enabled zone, and outside both the configured lease range and the operating system's ephemeral range — then start the demo web server, claim that port with a web path, open its link, and edit its role. Add a new zone over the claim and verify the conflict. In the claim's release dialog, verify the port, project and description belong to your fixture before confirming. The demo server and the zone stay in place. Compare the page and `troll list --json` after each change.
10. (Phase 4W) Read the enabled fixture zone from step 9 in `GET /api/v1/zones` and record its tag, ranges and enabled state. Send `PATCH /api/v1/zones/{label}` with that zone's label (for example, `/api/v1/zones/console-demo-zone`). In both requests send the session token as `X-Troll-Token`, `Content-Type: application/json` and the body `{"enabled":false}`. First send the current tag in `If-Match` and a foreign `Origin` such as `https://foreign.invalid`. Require HTTP 403. Then send the exact loopback origin from step 5 and `If-Match: "0000000000000000"` after confirming this tag differs from the one just read. If it matches, use `If-Match: "1111111111111111"` instead. Require HTTP 412. Read the zone again and verify that its tag, ranges and enabled state are unchanged.
11. (Phase 4W) Choose an unused project name such as `troll-plan-app`. `troll app reserve troll-plan-app --components frontend,backend,pgdb:service,redis:service` prints four ports from 10000–19999. `troll env troll-plan-app` prints four `PORT_` lines. In the page's **Release app** dialog, verify that all members are the four you just reserved, then type the exact app name to confirm. The reviewed claims disappear. Other entries and all processes stay in place.
