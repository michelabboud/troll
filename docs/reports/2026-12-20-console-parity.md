# Troll 0.4.5 console review

Compared with the approved v10 preview at 1440 and 390 pixels. The built
console uses an isolated registry. Example names and port counts differ.
The [earlier comparison](2026-12-20-console-comparison.md) describes 0.4.4.

| Screen | 0.4.5 behavior |
|---|---|
| About | Retains the GitHub art, installation picker, service link, version copying, upgrade instructions and feedback actions. |
| Web interfaces | Retains grouped ports, collapsible application sections and actions. HTTP checks remain explicit for owned local listeners. |
| Applications | Cards show up to four port chips, an overflow action, a chooser for multiple interfaces and zone conflicts. Manage opens a dialog. List sections fold and the attention panel groups issues. |
| Claims & services | Filter by protocol, state, role and process kind. Context rows keep other components visible. Bulk actions include the app’s permanent claims and exclude leases. |
| Leases & stacks | Each lease or stack has a panel with timing, component actions, group renewal and release where applicable. Sweep opens a preview. |
| Unclaimed | Inspect a listener or see a plain-language explanation before claiming it. Bind-specific explanations retain the selected address. |
| Red zones | Review affected ranges, protocol, reason and conflicts. Open port details directly or manage the zone. |
| History | Review project, ports, removal details and days remaining before opening a restore plan. |
| Tools & setup | Twelve SVG cards expose their actions. Doctor reads the real snapshot. Commands that require a local shell or project files include terminal guidance. |
| Service manager | Search and copy filtered logs. Switch between host status and Linux, macOS and Windows installation guidance. Startup changes remain reviewable commands. |
| System ports | Read-only listener rows offer inspection and explanation. No claim action appears here. |
| API docs | Search and expand operations in the dashboard with the current API policy visible. Open the bundled Swagger UI at /docs for interactive requests. |
| OpenAPI | Read or download the current JSON in the workspace. The /openapi.json route continues to return the machine-readable contract. |

The shared header offers independent appearance and accent controls, a
refresh interval menu and access policies. Small screens use a navigation
drawer. The workspace refreshes every 30 seconds by default. The detailed
registry keeps its existing five-second interval.
