# Console redesign — browser check of the integrated binary (task 9.5)

**Date:** 2026-12-05 · **Ran on:** `bb2c427` (tasks 9.1–9.4 merged) plus this
task's tests, in the commit that adds this record; run again by task R2cd-F
(the batch R2c and R2d review fixes) on `be7ee05` with that task's changes,
which gave the dense layouts below, and again by task R2-F2 (the minor rows of
the re-review) on `82811e5` with that task's test changes, which gave the
palette table and the results below; task R2-F2 changed no product code ·
**Dev mode:** mvp ·
**Plan:** the [console redesign plan](../plans/2026-12-04-console-redesign-plan.md),
row 9.5 and the table "Acceptance evidence on the integrated binary".

The [task 4.12 browser check](2026-12-04-task-4.12-browser-check.md) and the
[batch E record](2026-12-04-batch-E-review.md) are earlier evidence and are
unchanged.

## How it ran

| | |
|---|---|
| Binary | `cargo build -p troll` (debug profile), `target/debug/troll` |
| Browser | Playwright's Chromium headless shell 159.0.8154.6; Playwright pinned in `tests/browser/requirements.txt` |
| Suite | `python -B -m unittest discover -s tests/browser -p 'test_*.py'` from the repository root, as `tests/browser/README.md` gives it |
| Fixture | `tests/browser/fixture.py`: a temporary home, XDG directories and registry per test, seeded through the CLI, and `troll serve --port 0` on 127.0.0.1 |
| Dense fixture | `tests/browser/scale_fixture.py`, case `dense`: 120 port entries |

**Live** below means the browser's reads and writes reach the fixture service
and the result is read back from that registry. **Controlled** means the test
answers some or all reads through Playwright: synthetic responses, or the
dense fixture's listener overlay on the live `/api/v1/ports` and
`/api/v1/drift` replies (`scale_fixture.apply_listener_view`), whose registry
rows come from the service. A test that holds a request at the browser
boundary and then lets it continue is live. **Rust** means a test run by
`just ci`.

New tests from this task are marked **new**.

## Row 1 — Installation and CSP

| Requirement | Test | Reads |
|---|---|---|
| Both screens served by the binary | **new** `test_console.py` `LiveInstallationTests.test_both_screens_load_once_with_production_headers_and_no_violations` (loads `/` and `/?screen=apps`) | Live |
| Three external assets, MIME types and production headers | same test: `style.css`, `app.js`, `actions.js` as received by the browser, with `Content-Security-Policy`, `X-Content-Type-Options`, `Referrer-Policy` and `X-Frame-Options`, and no token in an asset; `crates/troll/tests/serve.rs` `live_serve_delivers_the_host_guarded_page_and_assets`; `crates/troll/src/serve/api.rs` `page_routes_are_host_guarded_and_send_browser_headers` | Live; Rust |
| Escaped meta token | `crates/troll/src/serve/web.rs` `page_inserts_and_escapes_the_meta_token`; the page token equals the service token in `LiveConsoleTests.test_live_page_guards_and_claim_release` and the new installation test | Rust; Live |
| No-store HTML | `LiveConsoleTests.test_live_page_guards_and_claim_release`; **new** installation test | Live |
| Host guard | `LiveConsoleTests.test_live_page_guards_and_claim_release` (`403` for an unlisted Host); `api.rs` `host_is_exact_and_required_on_all_requests` | Live; Rust |
| Asset-safety tests | `web.rs` `embedded_page_uses_only_local_assets_and_safe_dom_apis` | Rust |
| No CSP violation, remote request or font request | **new** installation test: a `securitypolicyviolation` listener installed before the page's scripts, every request on the service's origin, no request of resource type `font`, no console error | Live |
| No duplicate listener registration | **new** installation test (every registration on a DOM node or the window, keyed by node identity, so the eight static controls without an `id` are counted: no node has one event type registered twice); `test_views.py` `PresentationTests.test_new_controls_work_after_two_polls_and_register_once` (the same check, and the registrations on the page's own markup unchanged after two polls) | Live; Controlled |
| No duplicate startup refresh | **new** installation test: with the poll clock paused, and again after the clock runs to one millisecond before the first poll, each of `/api/v1/ports`, `/drift`, `/apps` and `/zones` has been read once; at the poll each is read a second time | Live |
| Hostile fixture text literal and direction-isolated | **new** installation test (a claim with markup, one with Arabic text, an override and an isolate: each in a `bdi dir="auto"` with no child elements, no `img`, `script`, `iframe`, `object` or `embed` in the registry, no browser dialog, on both screens); `test_scale_fixture.py` `DenseCaseTests.test_zones_overlap_and_text_renders_as_text`; **new** `test_views.py` `DenseTests.test_bidirectional_text_stays_isolated_at_scale` | Live; Controlled |
| Runtime DOM without inline style or event attributes | **new** installation test (every element of the document, with the release dialog open and closed, both screens); `SyntheticViewTests.test_density_toggle_keeps_nodes_and_makes_no_requests` and `test_apps_screen_deep_link_back_forward_and_keyboard` (the registry rows) | Live; Controlled |

## Row 2 — Mutations and concurrency

A write test below that uses `assert_write` compares the request Chromium
sent (method, path, query, `If-Match`, token, Origin, `Content-Type` and JSON
body) with the request the test expects; each `LiveWriteTests` test also
counts the writes the page sent. The `LiveGuardTests` HTTP test sends its
requests from Python and checks each status, error message and the registry
file's bytes.

| Requirement | Test | Reads |
|---|---|---|
| Claim create, edit, release | **new** `test_mutations.py` `LiveWriteTests.test_claim_create_edit_and_release` (`POST /api/v1/claims`; `PATCH /api/v1/claims/{port}` with the read tag and only the changed fields; `DELETE` with the current tag) | Live |
| App reserve, add, remove, release | **new** `LiveWriteTests.test_app_reserve_add_remove_and_release` (`POST /api/v1/apps`; `POST …/components`; `DELETE …/components/{component}` with the entry tag; `DELETE /api/v1/apps/{app}?confirm=…` with the app tag) | Live |
| Lease take, edit, renew, release | **new** `LiveWriteTests.test_lease_take_edit_renew_and_release_use_the_created_identity` (renew sends the created `leased_at` in the body, release sends it in the query with the current tag) | Live |
| Stack take, renew, release | **new** `LiveWriteTests.test_stack_take_renew_and_release` (`group` in the take body; renew with `{}`; release with the `group_tag`) | Live |
| Zone add, edit, enable, disable, remove | **new** `LiveWriteTests.test_zone_add_edit_disable_enable_and_remove` (edit sends `reason: null` when the reason is cleared; each toggle sends `{"enabled": …}` with the current tag) | Live |
| Sweep | **new** `LiveSweepTests.test_preview_cancel_confirm_removes_only_the_reviewed_identities` and `test_a_changed_preview_requires_review_before_the_sweep` | Live |
| MCP/HTTP cases under `just ci` | `crates/troll/tests/mcp.rs`, `crates/troll/tests/serve.rs` and the `api.rs` test module; no test in the repository is named for parity | Rust |
| Valid token and Origin | every `LiveWriteTests` request carries the service token and the page's Origin; **new** `LiveGuardTests.test_refused_writes_leave_the_registry_unchanged_and_valid_ones_succeed` sends each route's valid request last and checks its success status | Live |
| Missing or rejected token | **new** `LiveGuardTests` HTTP test (`401` on all 19 write requests); **new** `LiveGuardTests.test_a_rejected_page_token_sends_one_refused_write` (page served with a wrong token: one `DELETE`, `401`, registry unchanged); `LiveConsoleTests.test_live_page_guards_and_claim_release` | Live |
| Absent or foreign Origin | **new** `LiveGuardTests` HTTP test (`403` on all 19); `LiveConsoleTests.test_live_page_guards_and_claim_release` | Live |
| Missing `If-Match` (428) | **new** `LiveGuardTests` HTTP test on the four `PATCH` requests (claim, lease, zone edit, zone toggle) | Live |
| Stale `If-Match` (412) | **new** `LiveGuardTests` HTTP test on the ten requests that carry a tag | Live |
| Rejected writes leave the fixture unchanged | **new** `LiveGuardTests` HTTP test (registry file bytes before and after each refusal); `LiveConcurrencyTests` (bytes after a refused held write equal the bytes the command line left) | Live |
| Shared-service dependents | `test_console.py` `LiveReleaseTests.test_shared_service_added_dependent_requires_review`; **new** `LiveConcurrencyTests.test_shared_service_release_refuses_a_dependent_added_after_review` (held `DELETE …?force_shared=true` gets `412`, review, release with the current tag) | Live |
| Typed app confirmation | `LiveReleaseTests.test_app_release_requires_exact_name_and_confirmation`; **new** `LiveWriteTests.test_app_reserve_add_remove_and_release` | Live |
| Changed member-set tag | **new** `LiveConcurrencyTests.test_app_release_refuses_a_changed_member_set` (a component added under a held release: `412`, three members shown, release with the new tag removes three) | Live |
| Lease creation identity | **new** `LiveWriteTests.test_lease_take_edit_renew_and_release_use_the_created_identity`; **new** `LiveConcurrencyTests.test_a_replaced_lease_is_not_released_by_the_reviewed_identity` (the port released and leased again under a held release, which carries the reviewed tag and start time: `412`, the new lease kept); **new** (task R2cd-F) `LiveConcurrencyTests.test_a_replaced_lease_is_not_renewed_by_the_reviewed_start_time` (the same under a held renew, which carries the reviewed start time and no tag: `409` with "the lease on port N has changed", the dialog shows that error and "The target is gone. Your draft is still in the form.", **Renew lease** disabled, one write sent, the new lease and its expiry kept) | Live |
| Changed sweep preview | **new** `LiveSweepTests.test_a_changed_preview_requires_review_before_the_sweep` (a change found by the registry read, then one found by the second dry run; **Run sweep** disabled until review each time) | Live |
| Preview, cancel, confirm | **new** `LiveSweepTests.test_preview_cancel_confirm_removes_only_the_reviewed_identities` (cancel sends one dry run and leaves the file unchanged) | Live |
| Only reviewed lease identities removed | same test: the sweep is held after it is sent, one reviewed lease is released and a new reclaimable lease is added; the reply removes the one reviewed lease still present, reports the other in `kept`, and the new lease stays | Live |
| A listener can be claimed (row 4, from the page) | **new** `LiveWriteTests.test_claim_from_a_listener_keeps_it_listening` | Live |

## Row 3 — Polling and recovery

| Requirement | Test | Reads |
|---|---|---|
| Over two polls an open form keeps draft, original tag, input node, focus and selection | **new** `test_console.py` `LivePollingTests.test_an_open_edit_keeps_its_draft_over_two_polls_and_reviews_a_concurrent_edit` (page clock advances two five-second polls; the save sends the original tag) | Live |
| A concurrent edit offers current values and explicit review | same test: `412`, **Changes since last review** with the new value, save disabled until **Review draft on current version**, then a `PATCH` with the new tag and only the draft's field | Live |
| A replaced component cannot receive the old edit | **new** `LivePollingTests.test_a_replaced_component_cannot_receive_the_old_edit` (`412` for the old tag, registry unchanged) | Live |
| Genuine failed fetch, retained stale rows, Retry | **new** `LivePollingTests.test_a_network_failure_keeps_stale_rows_until_retry` (the ports read aborted as a refused connection); `RouteControlledConsoleTests.test_stale_action_open_shares_pending_read_across_refresh_clicks`; `SearchTests.test_search_keeps_the_loading_scan_stale_and_retry_states` | Live with one aborted read; Controlled |
| Incomplete scan | `SearchTests.test_search_keeps_the_loading_scan_stale_and_retry_states`; `PaletteTests.test_shipped_palettes` (incomplete-scan warning) | Controlled |
| Paused manual refresh | `PresentationTests.test_search_works_in_a_paused_tab`; `ThemeTests` (`check_controls`) | Controlled; Live |
| Token rejection | `ThemeTests` (`check_controls`, a `401` answered by the route); **new** `LiveGuardTests.test_a_rejected_page_token_sends_one_refused_write` | Controlled; Live |
| Supersession at action open and submit (ruled E) | `RouteControlledConsoleTests`: `test_stale_action_open_shares_pending_read_across_refresh_clicks` (1, 3, 4 and 12 clicks, success and failure), `test_pause_during_action_open_leaves_joined_poll_pending`, `test_held_submit_preflight_allows_one_live_write_after_success`, `test_failed_submit_preflight_requires_retry_and_another_confirmation`, `test_changed_scope_during_submit_preflight_requires_review_before_any_write` | Controlled (held reads reach the service; the write in the held-submit test is live) |

## Row 4 — Links and identities

| Requirement | Test | Reads |
|---|---|---|
| IPv4/IPv6 loopback and wildcard claims: scheme, path, port | `SyntheticViewTests.test_entries_cover_tiers_details_and_links`; **new** `test_console.py` `LiveLinkTests.test_rendering_both_screens_and_layouts_contacts_no_displayed_port` (`http://127.0.0.1:{port}/ui` and `http://[::1]:{port}/ui` for claims of real sockets; when `::1` cannot be bound the IPv6 case is reported as a skipped subtest, and in the task R2cd-F run it ran: the suite reported no skipped test) | Controlled; Live |
| New tab and opener isolation | `test_entries_cover_tiers_details_and_links` (`target="_blank"`, `rel="noopener noreferrer"`) | Controlled |
| A path beginning with two slashes stays on the constructed origin | `test_entries_cover_tiers_details_and_links` (port 41025) | Controlled |
| Absent or malformed fields, other binds, a lease, an unregistered socket | `test_entries_cover_tiers_details_and_links` (no Open link) | Controlled |
| A listener can be claimed without releasing it | **new** `test_mutations.py` `LiveWriteTests.test_claim_from_a_listener_keeps_it_listening` (form prefilled with port and bind, `POST`, the socket accepts a connection afterwards) | Live |
| Rendering either screen never contacts a displayed port | **new** `LiveLinkTests.test_rendering_both_screens_and_layouts_contacts_no_displayed_port` (two claimed sockets with a web path and one unclaimed socket; both screens, both layouts, a poll after each layout that changes the refresh time; non-blocking `accept()` on each socket finds no connection; no request leaves the service's origin) | Live |

## Row 5 — Density and access

| Requirement | Test | Reads |
|---|---|---|
| Same fixture, font size and viewport; List at least the table's full entries within one row | **new** `test_views.py` `DenseTests.test_list_fits_the_table_baseline_in_the_same_area` | Controlled listener view over the live registry |
| All entries and actions reachable | **new** `DenseTests.test_narrow_and_zoomed_layouts_keep_every_action_reachable`; `DenseCaseTests.test_console_renders_expected_sections_states_and_drift` | Controlled listener view |
| Search for and operate the last entry and a middle stack by keyboard | **new** `DenseTests.test_keyboard_operates_the_last_entry_and_a_middle_stack`, at 1280 × 900, at 360 × 780 and at 640 × 450 with device scale 2: the last lease's release, the middle stack's renew and the last unregistered socket's claim, each found by its accessible name before the search; Tab from the search box, Enter, a dialog named with the lease's port, the stack, or **Claim port**, Escape, focus back on the control. The claim dialog's port and bind fields hold the socket's port and bind. The red zones after the last socket are not matched by the search | Controlled listener view |
| Scroll and focus survive a refresh | **new** `DenseTests.test_scroll_and_focus_survive_a_refresh` (Cards and List at the same three sizes; the focused control's focus key is present before the refresh and equal after it); `SyntheticViewTests.test_entry_focus_survives_a_poll` | Controlled |
| Narrow viewport and 200% zoom | **new** `DenseTests.test_narrow_and_zoomed_layouts_keep_every_action_reachable` (360 × 780; 640 × 450 at device scale 2) | Controlled listener view |
| Narrow-screen List rule (R2b row RH4) | same test, List on both screens: rows in a list do not overlap, no row's `scrollHeight` exceeds its `clientHeight` by more than 1 px, name, notes, facts, bind and zone ranges are not cut or ellipsized, rows differ in height, a focused row draws no focus panel | Controlled listener view |
| Keyboard-only dialog open, cancel and return | same test at both sizes on both screens; `SyntheticViewTests.test_keyboard_focus_after_poll_modal_close_and_target_removal` | Controlled |
| Skip link | same test at both sizes on both screens (reached by Shift+Tab, moves focus to the main region); `PresentationTests.test_every_tab_stop_shows_focus` | Controlled |
| Accessible names | same test (every control named, the registry's and the page's own); `DenseTests.test_no_two_write_buttons_share_a_name_on_the_dense_registry`; `test_entries_cover_tiers_details_and_links` | Controlled |
| Visible focus | `PresentationTests.test_every_tab_stop_shows_focus`; the narrow and zoom test (`:focus-visible` and a 2 px outline on the returned control) | Controlled |
| Reduced motion | `PresentationTests.test_reduced_motion_is_flat_and_stationary`; the narrow and zoom test (no running animation, both screens) | Controlled |
| Forced colours | `PresentationTests.test_forced_colours_keep_controls_legible`; `PaletteTests.test_pressed_filter_label_is_underlined_in_forced_colours`; the narrow and zoom test (layout checks repeated on both screens) | Controlled |
| No clipped action, hidden duplicate focus target or page-wide horizontal scroll | the narrow and zoom test (both screens, both layouts; the registry's controls and the page's own: search, process kind, listener, Cards, List, theme, Refresh now, Pause refresh, the four drift filters, and **Preview sweep** on the Console); `PresentationTests.test_list_rows_are_compact_and_aligned` (overflow at three widths, and the edges of every List row's actions on the Console inside its actions column) | Controlled |
| Isolation at scale (R2a ruling, row m4) | **new** `DenseTests.test_bidirectional_text_stays_isolated_at_scale`: every bidirectional text the dense fixture puts in a field the page renders (service or purpose, claim owner, lease holder, and the process owner of a registered or an unclaimed socket), with its own isolates and override, equals the text of a `bdi dir="auto"` in its entry on both screens, and each bidirectional zone reason equals one in its zone entry on the Console | Controlled listener view |

### Both dense layouts

Measured by `DenseTests.test_list_fits_the_table_baseline_in_the_same_area`
and by `python -B tests/browser/scale_fixture.py Cards` and `… List`, with the
method of the [density baseline](2026-12-05-console-density-baseline.md):
viewport 1280 × 900, device scale 1, root font 14 px, area 600 px, dense case
(120 port entries). Heights are CSS pixels.

| Section | Entries | Layout | Fit from section top | Fit, rows only | Fit at median height | Entries per visual row | Entry height min / median / max | Median in lines | Section height |
|---|---|---|---|---|---|---|---|---|---|
| Apps | 28 | Table baseline | 5 | 7 | 8 | 1 | 70.4 / 71.7 / 89.6 | 3.5 | 2860 |
| | | Cards | 5 | 5 | – | 3 | 160.9 / 203.2 / 224.6 | 10 | 3013 |
| | | List | 7 | 10 | 10 | 1 | 55.7 / 55.7 / 55.7 | 2.7 | 2159 |
| Services and single claims | 33 | Table baseline | 3 | 4 | 4 | 1 | 105.2 / 143.4 / 352.0 | 7.1 | 5966 |
| | | Cards | 6 | 6 | – | 3 | 229.8 / 267.9 / 351.1 | 13.2 | 3139 |
| | | List | 10 | 10 | 10 | 1 | 55.7 / 55.7 / 55.7 | 2.7 | 1878 |
| Leases and temporary stacks | 31 | Table baseline | 4 | 7 | 6 | 1 | 70.4 / 88.3 / 105.7 | 4.3 | 3329 |
| | | Cards | 3 | 6 | – | 3 | 215.6 / 267.3 / 309.5 | 13.2 | 3964 |
| | | List | 6 | 10 | 10 | 1 | 55.7 / 55.7 / 55.7 | 2.7 | 2266 |
| Unregistered listeners | 28 | Table baseline | 10 | 11 | 11 | 1 | 51.8 / 52.3 / 52.3 | 2.6 | 1527 |
| | | Cards | 6 | 9 | – | 3 | 158.7 / 178.3 / 226.0 | 8.8 | 2020 |
| | | List | 10 | 10 | 10 | 1 | 55.7 / 55.7 / 55.7 | 2.7 | 1592 |
| Red zones | 4 | Table baseline | 0 | 1 | 1 | 1 | 120.0 / 529.4 / 830.0 | 26.1 | 1781 |
| | | Cards | 0 | 3 | – | 3 | 257.9 / 591.8 / 591.8 | 29.2 | 930 |
| | | List | 4 | 4 | 10 | 1 | 55.7 / 55.7 / 55.7 | 2.7 | 286 |

The table baseline rows are copied from the density baseline record. `scale_fixture.measure_entry_density` reports fit at median height only for a one-column layout; Cards puts three entries in a visual row, so the field is empty (–) there.

The table baseline is the earlier one-table-per-section layout. In List,
each section fits at least as many whole entries as that table, except
unregistered listeners, where `fit_rows_only` and `fit_at_median_height` are
each 10 against the table's 11, one entry fewer, which the plan's rule allows.

## Row 6 — Themes, motion and meter

| Requirement | Test | Reads |
|---|---|---|
| All six themes on both screens, rendered text ≥ 4.5:1, boundaries and focus ≥ 3:1 | `test_palettes.py` `PaletteTests.test_shipped_palettes` (includes the Apps screen links and project headings); `PaletteTests.test_wrong_component_token_fails_rendered_measurement` | Controlled |
| Automatic light and dark | `PaletteTests.test_shipped_palettes` (System light equals Daylight, System dark equals Slate); `ThemeTests.test_choices_reload_system_and_context_isolation` | Controlled; Live |
| Reload, denied storage, independent profiles | `test_theme.py` `ThemeTests`: all five tests | Live |
| List switch keeps node identity and focus | `SyntheticViewTests.test_density_toggle_keeps_nodes_and_makes_no_requests`, `test_density_and_focus_on_the_apps_screen` | Controlled |
| Above, at and below five minutes, expiry, unknown state; overdue apart from reclaimable | `SyntheticViewTests.test_lease_expiry_and_meter_edges`; `SummaryTests.test_five_minute_urgency_is_apart_from_the_two_hour_drift_window`; `LiveSummaryTests.test_all_four_drift_counts_equal_the_command_line_json` | Controlled; Live |
| Renewal | **new** `LiveWriteTests.test_lease_take_edit_renew_and_release_use_the_created_identity`: after a renew from the page the meter's maximum equals the renewed expiry minus the start time, its value is within a minute of the time remaining, and no urgency pill shows | Live |
| Text for urgency | `test_lease_expiry_and_meter_edges` (pills **Expires within 5 minutes**, **Expiring soon**, **Overdue**, **Reclaimable**, **Lease state unknown**) | Controlled |

### The six palettes and both System defaults

From the `PaletteTests.test_shipped_palettes` table printed in this run.
Text pairs use the 4.5:1 threshold, boundary and focus pairs 3:1.

| Palette | Pairs measured | Text pairs | Lowest text ratio | Boundary and focus pairs | Lowest boundary ratio | Failures |
|---|---|---|---|---|---|---|
| Slate | 134 | 83 | 4.81 (Pressed layout text / hover fill) | 51 | 4.58 (Primary edge / resting fill) | 0 |
| Graphite | 134 | 83 | 5.20 (Pressed layout text / hover fill) | 51 | 4.70 (Primary edge / resting fill) | 0 |
| Harbor | 134 | 83 | 4.96 (Pressed layout text / hover fill) | 51 | 5.05 (Refresh edge / resting fill) | 0 |
| Daylight | 134 | 83 | 4.77 (Listening pill) | 51 | 3.18 (Primary edge / resting fill) | 0 |
| Meridian | 134 | 83 | 4.86 (Pressed layout text / hover fill) | 51 | 3.29 (Primary edge / resting fill) | 0 |
| Parchment | 134 | 83 | 4.58 (Pressed layout text / hover fill) | 51 | 3.22 (Primary edge / resting fill) | 0 |
| System light | 134 | 83 | 4.77 (Listening pill) | 51 | 3.18 (Primary edge / resting fill) | 0 |
| System dark | 134 | 83 | 4.81 (Pressed layout text / hover fill) | 51 | 4.58 (Primary edge / resting fill) | 0 |

The test measures the same pairs for every palette and asserts that System
light's measured colours equal Daylight's and System dark's equal Slate's,
pair for pair. The task 9.5 version of this table gave System dark 133 pairs
and 50 boundary pairs. Task R2cd-F removed one text pair, the **Listening now**
tile's note, with the note itself; task R2-F2 added one, the lease note in its
ordinary state (no lease within five minutes: `Lease calm note / tile`, from
6.42:1 on Slate to 7.53:1 on Parchment).

The test also prints a wrong-token regression pair (Daylight page heading with
the wrong canvas ink, 1.00:1, FAIL), which the test expects to fail; it is not
in the table above.

## Results

| Command | Result |
|---|---|
| `CARGO_NET_OFFLINE=true just ci` | exit 0; `test result` lines summed: 26 suites, 562 passed, 0 failed |
| `cargo build -p troll` | exit 0, the dev profile finished |
| full browser suite, as given under "How it ran" | `Ran 107 tests in 222.137s`, `OK` (79 tests before task 9.5, 23 added by task 9.5, 3 by task R2b-F and 2 by task R2cd-F; task R2-F2 added none) |

New tests from task 9.5 by file: `test_mutations.py` 13, `test_console.py` 5,
`test_views.py` 5. Task R2cd-F added
`LiveConcurrencyTests.test_a_replaced_lease_is_not_renewed_by_the_reviewed_start_time`
in `test_mutations.py` and
`PresentationTests.test_zone_conflict_links_name_the_bind_on_a_shared_port`
in `test_views.py`.

## Product failures

None of the matrix requirements above failed in the runs this record reports: task R2cd-F's, for the dense layouts, and task R2-F2's, for the palette table and the results.

## The narrowed-column run

Task R2-F2 also ran the List actions check once against a narrowed column, as
the batch R2c ruling asked: with the List actions column narrowed,
`PresentationTests.test_list_rows_are_compact_and_aligned` failed with
`AssertionError: Lists differ`, naming entries whose actions lay outside their
column; with the column restored, it passed.
