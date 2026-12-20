# 0015 — Keep console display preferences in the browser

## Context

The shipped console follows the operating system's colour scheme. The approved Console and Apps screens add six palettes and a Cards / List switch. Someone opening a hundred-port registry repeatedly has a reason to remember List. Two browsers showing the same registry may have different viewport sizes, users or accessibility settings. D14 places registry operations behind one core shared by the CLI, MCP and HTTP.

## Decision

Keep two independent, origin-scoped preferences in browser `localStorage`. Use the same choices on both screens. The only accepted theme values are `slate`, `graphite`, `harbor`, `daylight`, `meridian` and `parchment`. The only density values are `cards` and `list`. Namespace the two keys to the troll console. Store the selected identifier alone.

- **Theme.** An absent choice means **System**. Daylight is the light default and Slate the dark default. CSS follows live changes to `prefers-color-scheme` in System mode. An explicit selection sets a root `data-theme` from the allowlist and fixes the corresponding native `color-scheme`. Selecting System removes the override and its key.
- **Density.** Default to **Cards**. An explicit **List** remains selected on reload, on both screens and across changes in row count. Switching density changes one container class around the existing entries. It requires neither another read nor another set of controls.
- **Failure.** Read each key independently and validate it before use. An absent or unrecognised value selects that setting's default. Catch failures obtaining, reading or writing storage. In a storage-disabled tab both controls still work in memory throughout navigation in the open console. A later reload may return to defaults. Registry access and polling start even if both reads fail.

## Alternatives rejected

- **Machine-wide configuration.** This would make browsers agree, including browsers using different loopback hostnames. A writable setting would need a defined owner, write path, concurrent update semantics and a decision about CLI/MCP parity. Registry backups and service credentials have no role in remembering a reader's preferred colours or row spacing. Revisit machine defaults only if a separate product requirement emerges.
- **Keep either setting only for the open page.** This avoids browser storage and works as the failure fallback. It also makes a reader reselect a needed colour scheme or compact layout at every visit.
- **Pick density from viewport or registry size on every refresh.** A changing count could move the control under the operator's pointer. Responsive CSS can fit either choice to a narrow screen.

## Consequences

A different browser profile, hostname, scheme or service port can have different choices on the same machine. Clearing site data resets both. Another service subsequently served from the same origin could read or alter these two cosmetic values. The page must never put the token, registry data, search, drafts, identifiers or URLs in this storage. The API, registry format, configuration, CLI and MCP acquire no display-preference surface.

## Workspace extension · 2026-12-20

To keep appearance mode and accent independent, the workspace also accepts
a theme identifier combining `system`, `daylight` or `graphite` with one
of Mint, Harbor, Iris, Amber, Rose and Graphite. Both parts are allowlisted.
Default Mint uses the original identifier, so Auto with Mint clears the key.
The original six values remain readable. The same two keys and storage
boundaries apply. Refresh timing stays in memory for this tab.

## Status

Accepted 2026-12-05 with the [console redesign plan](../plans/2026-12-04-console-redesign-plan.md), which the maintainer approved that day.
