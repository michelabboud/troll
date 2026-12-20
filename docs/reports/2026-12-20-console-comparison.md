# Troll console comparison · v10 and 0.4.4

The reference is the approved standalone v10 mockup. The implementation uses
the local registry, so example application names and counts vary. The two
restorations in this checkpoint are About and Web interfaces. The other
entries describe differences for review.

| Page | Comparison |
|---|---|
| About | Restored the art and introduction, installation method picker, service shortcut, verification, feedback and footer. Version comes from the binary. Upgrade instructions have their own disclosure. |
| Web interfaces | Restored collapsible app groups, counters, management, per-port switches and app actions. Shows the other components of each matching app. Configured, likely and verified links are distinguished. Unclaimed interfaces stay separate. |
| Applications | Cards show all port chips and the first link. The mockup limits visible chips and offers a multi-interface chooser. Manage expands inline. The list lacks folding and a consolidated attention view. |
| Claims & services | Groups permanent reservations correctly. It shares application filters and shortcuts. The mockup has dedicated protocol, state, role and kind filters and context rows. |
| Leases & stacks | Renewal, editing, release and sweeping use the existing registry rows. The detail layout differs from the mockup. |
| Unclaimed | Listener rows use Info and Claim. Check port returns structured data where v10 explains the result and offers contextual actions. |
| Red zones | Toggle, edit and remove actions remain. Registry rows and conflict links differ visually. |
| History | Restore actions use the real retention data and the existing row layout. |
| Tools & setup | Ten SVG cards plus links for API docs and service management. The mockup has twelve cards. Doctor, sync and import provide terminal commands where the preview simulates results. |
| Service manager | Shows the host manager, status, logs and command plans. The preview switches platforms and simulates lifecycle actions. Log search is absent. |
| System ports | The mockup is read-only. The shared listener row exposes Claim in the build. This is the highest-priority action difference. |
| API docs | Bundled Swagger UI runs at /docs separately from the workspace. The preview keeps navigation and API status visible. |
| OpenAPI | /openapi.json serves the real schema as JSON. The mockup wraps the draft in a viewer with a download button. |

## Shared controls

The workspace has a single appearance picker, Pause and Resume for automatic
refresh, and a scrolling navigation bar on mobile. The mockup separates
palette and mode, offers a refresh interval menu, and uses a mobile drawer.
MCP and API policies are separate controls. Listener refresh and the explicit
HTTP check remain separate actions.

## Recommended order

1. Make System ports read-only and explain check results in plain language.
2. Restore dedicated Claims filters and make the scope of bulk actions visible.
3. Improve application summaries, multi-interface selection and mobile navigation.
