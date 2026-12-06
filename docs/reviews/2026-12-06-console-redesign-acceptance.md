# Console redesign — acceptance on the built candidate (task 10.5)

**Date:** 2026-12-06 · **Candidate:** `6367316` (phases 8–9 with every review
ruled, and tasks 10.1–10.4 merged) · **Dev mode:** mvp ·
**Plan:** the [console redesign plan](../plans/2026-12-04-console-redesign-plan.md),
row 10.5, the table "What the operator gets" and the table "Acceptance
evidence on the integrated binary".

**Who did what.** The walkthrough reader was a fresh Claude Sonnet 5.5
session with no earlier context, told to use only
[`docs/guides/console.md`](../guides/console.md). The guide fixes, the trace
and this record are by Claude Opus 5.5, substituting for Ari's seats by
Michel's word, 2026-12-05.

**The candidate and the browser check.** The
[browser check record](2026-12-05-console-redesign-browser-check.md) last ran
the full browser suite on `82811e5` with task R2-F2's test changes (commit
`5aaad49`). `git diff 5aaad49 6367316 -- crates/ tests/` is empty, so the
candidate ships the web assets and the tests that run used. The suite was not
run again for this record.

## The reader walkthrough

**Setup, given to the reader and not from the guide:** an offline
`cargo build -p troll`, then a disposable service from
`tests/browser/fixture.py` (temporary home and registry, `troll serve` on
127.0.0.1, claims, an app and leases seeded through the command line), driven
with Playwright. The reader wrote driver scripts and screenshots in the
worktree's git-ignored `target/` directory, changed no tracked file, and read
each result back with `troll list --json` through the fixture.

| Task | Guide sections used | What was done | Result |
|---|---|---|---|
| 1. Find a port in List | "Cards, List and the theme"; "Search and filter" | Chose **List**; searched `47912`, then `shared service`, then a project name; set **Listener** to **Silent** and searched `47912` again | Finished. `1 matched` with only the 47912 row in compact rows with icon-only actions; a two-word term matched within one field; the project name matched only the row whose project it is, not the row that lists it as a dependent |
| 2. Edit a claim | "Claim a port, open its link and edit the claim", step 3; "Use the action buttons" | Clicked `Edit browser-sample on port 47911`, changed **Service description**, clicked **Save claim** | Finished. Status `Claim updated. …`; the command line showed the new description and a new tag |
| 3. Recover a stale edit | "Recover a stale edit or refresh" | Typed a draft; changed the claim from the command line; waited past a poll; clicked **Save claim**; clicked **Review draft on current version**; saved. In a second run, clicked **Use current values** instead | Finished. The alert read `entry tag for port 47911 is stale`, **Changes since last review** showed the command-line change, **Save claim** was disabled until a review button was chosen, and the status then read `Current version reviewed. Save to submit the draft.` The command line showed the draft saved with a new tag. **Use current values** replaced the draft with the command-line value |
| 2b. Open an eligible claim (task R3-F) | "Claim a port, open its link and edit the claim", the pre-checks and steps 1 and 2; "Use the action buttons" | Ran `troll check 8123` and `troll zone list`; found 8123 under **Listening with no claim** and clicked `Claim unregistered port 8123 on 127.0.0.1`; set **Project** `console-demo-web`, **Service description** `Demo web` and **Web path** `/index.html`; submitted **Claim port**; on the new claim's card under **Services and single claims**, followed **Open** | Finished. `Port 8123 is free.` and `No zones.`; **Claim port** opened with port 8123 and bind 127.0.0.1 filled in; the status read `Claim registered. Port 8123 (127.0.0.1) · console-demo-web · Demo web · app · Web http /index.html`; the card showed **Open**, **Add components**, **Edit** and **Release**; **Open**'s name `Open console-demo-web on port 8123 (opens in a new tab)` matched the guide, and it opened `http://127.0.0.1:8123/index.html` in a new tab; `troll list --json` showed the claim with `link` `http://127.0.0.1:8123/index.html`, `web` `{scheme: http, path: /index.html}` and `status` `listening` |
| 4. Confirm a release | "Use the action buttons"; "Finish the walkthrough" | Clicked `Release browser-sample on port 47911`, read the dialog, clicked **Confirm removal**; repeated on the shared service 47912 | Finished. The dialog text matched the guide's quoted sentence; the command line no longer listed the port. For 47912 the dialog said `Remove the shared service claim … Review its dependent projects below.`, listed `Used by browser-sample`, and **Confirm removal** released it |

The plan's wording for task 2 is "open an eligible claim". The first reader's
brief turned it into opening the claim's edit form, so task R3-F (batch R3b,
B1) ran row 2b: a second fresh Claude Sonnet 5.5 session, told to use only the
guide, registered a claim with web fields through the page and opened it with
**Open**, on a build of `b03c20c` (`git diff 6367316 b03c20c -- crates/` is
empty). Its setup was given and not from the guide: the browser tests'
`running_troll()` service with its startup claim left out, so the registry
started empty, and the guide's `python3 -m http.server` demo directory served
on 127.0.0.1:8123 by the driver. Its driver and screenshots
(`01-console-empty.png` to `06-after-open.png`) are in the worktree's
git-ignored `target/lane-r3-reader/` and are not part of the tree.

The reader reported that every quoted sentence they tested matched the page:
the search rules, the `N matched` line, the accessible names for **Edit** and
**Release**, the release confirmation text, **Confirm removal** and the stale
message.

### The four guide defects and their fixes

None stopped the reader. Each fix states what the page does, checked against
the source line given.

| # | Defect reported | Fix in `docs/guides/console.md` | Checked against |
|---|---|---|---|
| 1 | The guide implied a shared-service release needs a force step and did not say what the console does. | "Use the action buttons": a claim or component with dependent projects shows them after `Used by` and adds `Review its dependent projects below.`; **Confirm removal** sends the release with `force_shared=true`, the console's form of `--force-shared`. The app-section paragraph now says its `--force-shared` advice is the command line's and links to that section. | `crates/troll/web/actions.js:778` (`force_shared: "true"` when the reviewed row has `used_by`); `actions.js:682` (`Used by`); `actions.js:768` (the added sentence); `tests/browser/test_mutations.py` `test_shared_service_release_refuses_a_dependent_added_after_review` asserts the query |
| 2 | "Where **Use current values** is available, confirm the entry …" was unclear, and the guide did not say a save is still needed. | The paragraph now says what each button does: **Review draft on current version** keeps the draft and takes the entry just read, with its tag, as the version the save edits; **Use current values** replaces the draft with the entry's values. Either shows `Current version reviewed. Save to submit the draft.` and enables the save button. | `actions.js:1294–1295` (Use current values calls `acceptCurrentVersion(active, true)`); `actions.js:354–365` (`acceptCurrentVersion`: re-renders the fields only when discarding the draft, adopts the current tag, sets that status); `actions.js:372` (Review calls it with `false`) |
| 3 | The guide did not say the stale refusal appears on save, did not name **Changes since last review**, and did not say the save button stays disabled until a review button is chosen. | The paragraph now says the tag is compared when you click **Save claim**, **Save lease** or **Save zone**; on refusal the console reads the entry again and shows **Changes since last review** for a claim, or **Current values**; it quotes the status line; and it says the save button stays disabled until one of the two buttons is chosen, and stays disabled if the entry is gone, quoting that message. | `actions.js:280` (a 412 or 404 on an edit reloads the target); `actions.js:338–342` (candidate set, heading, status text); `actions.js:79–84` (save disabled while a candidate awaits review); `actions.js:332` (the gone message); `crates/troll-core/src/error.rs:113` (the stale message) |
| 4 | The open edit dialog kept its old title after a command-line change and a poll. | The polling paragraph now says an open form keeps its title as well as its draft and tag, and that a claim's title names the service description read when the form opened; the stale paragraph says the console updates the title when it reads the entry again. | `actions.js:732–733` (the claim title includes the service); `actions.js:156` (poll-time updates apply only to confirmations with a scope); `actions.js:336` (`renderActionTitle(session, current)` after the reload) |

The stale paragraph's terminal sentence now names the flag: re-read a claim or
lease with `troll check` and pass the fresh tag to `troll edit` or
`troll lease-edit` with `--tag` (`crates/troll/src/cli.rs`, `EditArgs.tag` and
`LeaseEdit.tag`; `crates/troll/src/commands/inspect.rs:88` and `:100` print
the tags).

### The Open-step reader's guide defects and their fixes

None stopped the reader of row 2b; no guide sentence they used was wrong. Each
fix states what the page does, checked against the source line given.

| # | Defect reported | Fix in `docs/guides/console.md` | Checked against |
|---|---|---|---|
| 1 | **Open** is a link, but "Use the action buttons" calls it a button and step 2 says "click **Open**". | "Use the action buttons" now says **Open** is a link styled as a button; step 2 says to follow the **Open** link. | `crates/troll/web/app.js:872–875` (`openLink` builds an `a` with `target="_blank"`) |
| 2 | Step 1 says to find 8123 in **Listening with no claim** without pointing to **Search**. | Step 1 says typing `8123` in **Search** narrows the list. | `app.js:384–393` (`searchFields`: a listener row's fields are its port and its process names) |
| 3 | Step 2 does not say why a single claim with the App role is under **Services and single claims**. | Step 2 says the claim is there because its project has one permanent claim and no component label. | `app.js:364–365` (`appGroups` takes projects with more than one claim or a component label; `singles` the rest) |
| 4 | Step 1 does not say what success looks like. | Step 1 now ends: the dialog closes and the status reads `Claim registered.` followed by the saved claim's details. | `actions.js:233–238` (`closeAction`, then a success result); `actions.js:722` and `:686–689` (`claimResult` with `Claim registered.`) |
| 5 | The read-back key for an App-role claim in `troll list --json` is not in the guide. | A sentence after the step table says `troll list --json` lists an App-role claim under `apps` and a Service-role claim under `services`, and links the `list` section of the JSON guide. | `crates/troll/src/commands/inspect.rs:180–181` (rows sorted into `services` and `apps` by role); `docs/guides/json-output.md`, section `list` |
| 6 | A field's accessible name includes its hint text, so "Project" also matches "Dependent projects". | Not a guide defect: product markup, outside this task's files. Recorded in `BACKLOG.md`. | `actions.js:409–430` (`textField` puts the hint inside the field's `label`) |

## Trace: the eleven design-system cards

Cards are in `docs/design/console-design-system/project/components/`. Test
files are under `tests/browser/` unless a Rust path is given.

| Card | Shipped file and function | Test evidence |
|---|---|---|
| Masthead | `index.html` `.masthead` (cube, `#listening-address`, `#theme-picker`, refresh controls); `app.js` `applyTheme`, `readTheme`, `saveTheme`, `refresh`; `actions.js` refresh and pause listeners; `style.css` `.cube` | `test_console.py` `LiveInstallationTests.test_both_screens_load_once_with_production_headers_and_no_violations`; `test_theme.py` `ThemeTests` (five tests); `test_views.py` `test_headline_counts_come_from_the_one_ports_read` (cube `aria-hidden`, three faces), `test_reduced_motion_is_flat_and_stationary`, `test_search_works_in_a_paused_tab` |
| MetricTile | `index.html` `.summary`; `app.js` `renderSummary`, the drift buttons in `renderRegistry`; `style.css` `.summary`, `.stat`, `.rack` | `test_views.py` `test_headline_counts_come_from_the_one_ports_read`, `test_five_minute_urgency_is_apart_from_the_two_hour_drift_window`, `test_zero_counts_are_neutral_and_positive_counts_warn`, `test_all_four_drift_counts_equal_the_command_line_json`; `test_palettes.py` `test_shipped_palettes` (tile states) |
| RegistryPanel | `app.js` `entry`, `groupPanel`, `appPanel`, `stackPanel`, `projectSection`, `applyDensity`; `style.css` `.list-view` | `test_views.py` `test_density_toggle_keeps_nodes_and_makes_no_requests`, `test_density_persists_and_survives_denied_storage`, `test_list_rows_are_compact_and_aligned`, `test_long_values_are_disclosed_in_both_layouts`, `test_list_disclosure_keeps_lower_controls_in_place`, `test_list_keeps_the_match_marker_visible`, `test_stale_page_outlines_panels_but_not_the_cards_grid`, `DenseTests.test_list_fits_the_table_baseline_in_the_same_area` |
| StateBadge | `app.js` `pill`, `listenerFacts`, `leaseTiming`, `expiryFacts` | `test_views.py` `test_lease_expiry_and_meter_edges`; `test_console.py` `test_listener_states_and_unregistered_drift_join`; `test_palettes.py` `test_shipped_palettes` (pills, meter) |
| Button | `app.js` `button`, `writeButton`, `icon`; `style.css` `.button` intents | `test_views.py` `test_entries_cover_tiers_details_and_links` (danger class, `aria-hidden` icon, label), `test_actions_and_dialogs_name_the_bind_on_a_shared_port`, `DenseTests.test_no_two_write_buttons_share_a_name_on_the_dense_registry`; `test_palettes.py` `test_shipped_palettes` |
| ActionsMenu | `app.js` `entry` (`.entry-actions`), `writeButton`; `style.css` `.list-view .entry-actions` | `test_views.py` `test_density_toggle_keeps_nodes_and_makes_no_requests`, `test_entry_focus_survives_a_poll`, `test_keyboard_focus_after_poll_modal_close_and_target_removal`, `test_list_rows_are_compact_and_aligned` (actions inside the column); `test_palettes.py` `test_shipped_palettes` (List label on hover and focus) |
| Banner | `index.html` banners; `app.js` `loadRegistry`, `showMessage`, `renderAccess`; `actions.js` `showActionResult` | `test_console.py` `test_a_network_failure_keeps_stale_rows_until_retry`, `test_durability_error_uses_error_banner`; `test_views.py` `test_search_keeps_the_loading_scan_stale_and_retry_states`; `test_mutations.py` `test_a_rejected_page_token_sends_one_refused_write` |
| Inset | `index.html` `#dialog-error-box`, `#dialog-access`, `#dialog-status`, `#dialog-current`; `actions.js` `showDialogError`, `showDialogStatus`, `showCurrent` | `test_console.py` `test_an_open_edit_keeps_its_draft_over_two_polls_and_reviews_a_concurrent_edit` (changes and status), `test_failed_submit_preflight_requires_retry_and_another_confirmation`; `test_mutations.py` `test_a_replaced_lease_is_not_renewed_by_the_reviewed_start_time` (error and status) |
| Field | `actions.js` `textField`, `selectField`, `checkField`; `style.css` `.field`, `.form-grid` | `test_palettes.py` `test_shipped_palettes` (hint weight and contrast, read-only input); `test_mutations.py` `test_claim_create_edit_and_release`, `test_claim_from_a_listener_keeps_it_listening` (prefilled fields). The disabled state (ticking **Clear container** or **Clear web link**, `actions.js:564–570`) has no test |
| ActionDialog | `index.html` `dialog#action-dialog`; `actions.js` `openAction`, `updateDialogControls`, `submitAction`, `openAppRelease` | `test_console.py` `test_release_dialogs_name_targets_and_cancel_without_writing`, `test_app_release_requires_exact_name_and_confirmation`; `test_mutations.py` `test_app_release_refuses_a_changed_member_set`; `test_views.py` `test_keyboard_focus_after_poll_modal_close_and_target_removal` |
| Cover | none: the design-system README calls it preview only, and `crates/troll/web/` has no cover | none |

Each card README's own test names were checked against the test files; all
exist.

## Trace: "What the operator gets"

| Surface | Shipped file and function | Test evidence |
|---|---|---|
| Navigation and layout | `index.html` (one toolbar, one `#action-dialog`); `app.js` `screenLink`, `navigate`, `applyLocation`, `renderRegistry` (only the active screen renders), `applyDensity`; `actions.js` `popstate` listener | `test_views.py` `test_apps_screen_deep_link_back_forward_and_keyboard` (only the active screen holds entries; one `popstate` listener), `test_back_under_an_open_dialog_waits_for_it_to_close`, `test_density_toggle_keeps_nodes_and_makes_no_requests`, `test_density_and_focus_on_the_apps_screen`; `test_console.py` installation test (both routes) |
| Console | `app.js` `renderConsole`, `appPanel`, `stackPanel`, `standaloneLeases`, `listenerEntry`, `zoneEntry`, `jumpLink`, `revealTarget` | `test_views.py` `test_entries_cover_tiers_details_and_links` (app group, single claims with **Add components**, a one-member stack), `test_standalone_leases_are_a_region_on_the_console_and_a_group_on_apps`, `test_apps_stack_component_and_zone_jumps_reach_their_identity`, `test_jump_to_a_hidden_entry_clears_search_and_a_missed_jump_keeps_it`; `test_mutations.py` zone and sweep tests |
| Apps and local ports | `app.js` `renderApps`, `projectSection`, `projectMembership` | `test_views.py` `test_apps_project_with_claims_and_leases_scopes_release_app` (a leases-only project has no app-wide action; the project named in another claim's `used_by` counts one claim), `test_release_app_removes_only_the_permanent_members`, `test_release_app_needs_the_project_to_be_in_apps`, `test_apps_group_filter_keeps_context_and_marks_matches`. No test names the process-name half of "never establishes app membership" |
| Search, counts and filters | `app.js` `searchFields`, `searchTerms`, `matchingRows`, `renderMatchSummary` | `test_views.py` `SearchTests` (six tests); `test_console.py` `test_listener_states_and_unregistered_drift_join` |
| Summary | `app.js` `renderSummary`, `renderRegistry` | `test_views.py` `SummaryTests` (three tests), `LiveSummaryTests.test_all_four_drift_counts_equal_the_command_line_json`. No test checks that each drift control fits beside its headline value; `BACKLOG.md` records the **Zone conflicts** count sitting far from its label and the two-hour button wrapping at 1280 px |
| Entries and actions | `app.js` `permanentEntry`, `leaseEntry`, `listenerEntry`, `zoneEntry`, `writeButton`, `claimLink`, `openLink`; `style.css` List action labels on hover and focus | `test_views.py` `test_entries_cover_tiers_details_and_links`, `test_every_tab_stop_shows_focus`; `test_palettes.py` `test_shipped_palettes` (List label on hover and focus); `test_mutations.py` `test_claim_from_a_listener_keeps_it_listening`; `test_console.py` `test_release_dialogs_name_targets_and_cancel_without_writing` |
| Lease timing | `app.js` `leaseTiming`, `expiryFacts`, `instant` | `test_views.py` `test_lease_expiry_and_meter_edges`, `test_five_minute_urgency_is_apart_from_the_two_hour_drift_window`; `test_mutations.py` `test_lease_take_edit_renew_and_release_use_the_created_identity` (meter after renew) |
| Visual treatment | `style.css` six palette blocks, `.summary` and `.entries` perspective, `.cube`, `.rack`, reduced-motion and forced-colours rules, `--mono` and the `system-ui` root font; `index.html` `aria-hidden` cube and rack | `test_palettes.py` `test_shipped_palettes`; `test_views.py` `test_a_card_does_not_move_under_the_pointer_on_hover`, `test_reduced_motion_is_flat_and_stationary`, `test_forced_colours_keep_controls_legible`, `test_headline_counts_come_from_the_one_ports_read` (`aria-hidden`), `test_list_rows_are_compact_and_aligned`, `DenseTests` (about 120 entries). The font stacks have no test beyond the installation test's "no font request" |

## Trace: "Acceptance evidence on the integrated binary"

Each row is traced requirement by requirement, with its tests, in the
[browser check record](2026-12-05-console-redesign-browser-check.md), rows
1–6. Every test it names exists in the candidate's test files.

| Check | Where the evidence is | What this trace adds |
|---|---|---|
| Installation and CSP | browser check, row 1 | — |
| Mutations and concurrency | browser check, row 2 | The record notes no test is named for MCP/HTTP parity; it cites `crates/troll/tests/mcp.rs`, `crates/troll/tests/serve.rs` and the `api.rs` tests |
| Polling and recovery | browser check, row 3 | "A concurrent edit offers current values and explicit review": the test asserts **Changes since last review** and drives **Review draft on current version**. No test clicks **Use current values**; the reader's second run of task 3 did |
| Links and identities | browser check, row 4 | — |
| Density and access | browser check, row 5, and the two dense-layout tables there | — |
| Themes, motion and meter | browser check, row 6, and its palette table | — |

## Items without evidence

| Item | What exists |
|---|---|
| Cover card | No shipped counterpart. |
| Field card: **Clear container** and **Clear web link** disable their fields | Source only, `actions.js:564–570`. |
| **Use current values** | No automated test. The reader's walkthrough, task 3, second run. |
| The edit dialog's title after a refused save | No automated test. The reader's walkthrough, task 3 (defect 4). |
| Apps: a socket's process name never establishes app membership | Source only: `app.js` `projectMembership` joins `/apps` entries to rows by key and project. |
| Summary: each drift control fits beside its headline value | No test; an open `BACKLOG.md` row records the layout. |
| Visual treatment: system sans and monospace stacks | Source only, `style.css:2–3`; the installation test asserts no font request. |

## `BACKLOG.md` reconciliation

| Row | Decision | Reason |
|---|---|---|
| 2026-12-04, console redesign | open | This record traces the build and the plan's tables to the candidate, with the gaps above. The row stays open until the redesign milestone review rules. |
| 2026-12-04, batch E mechanical review (palette parser) | done 2026-12-06 | `test_palettes.py` measures computed colours in the browser. `crates/troll/src/serve/web.rs` `parse_palettes` walks every rule and `palette_parser_rejects_bad_declarations` asserts refusals of a protected token outside a palette, a duplicate palette and a repeated token. |
| 2026-12-04, batch E deep review (source-string tests) | done 2026-12-06 | The browser suite checks the behaviours the named source-string tests stand for: drift ink (`test_zero_counts_are_neutral_and_positive_counts_warn`), field hint weight (`test_shipped_palettes`), the listener filter, refresh, theme and layout controls (`SearchTests`, `ThemeTests`, `test_density_toggle_keeps_nodes_and_makes_no_requests`). The source-string tests remain in `web.rs`. |
| 2026-11-30, task 3.2 re-review (one-`<script>` source check) | done 2026-12-06 | `LiveInstallationTests.test_both_screens_load_once_with_production_headers_and_no_violations` asserts each startup read happens once. |
| 2026-12-05, batch R1 re-review Ri1 (release race end to end) | done 2026-12-06 | `test_mutations.py` `LiveConcurrencyTests` holds a confirmed release in the browser, changes the target, and asserts `412`. Four tests then assert a required review: `test_shared_service_release_refuses_a_dependent_added_after_review`, `test_app_release_refuses_a_changed_member_set`, and, added by task R3-F, `test_stack_release_refuses_a_membership_changed_after_review` (a member released from the command line) and `test_lease_release_refuses_a_purpose_edited_after_review` (the purpose edited from the command line). `test_a_replaced_lease_is_not_released_by_the_reviewed_identity` asserts the `The target is gone. Your draft is still in the form.` status and a disabled **Release lease** button. |
| 2026-12-04, batch D focused review (drift join; guide embedding test) | left open, status annotated | The browser half is covered by `test_listener_states_and_unregistered_drift_join`. The guide embedding test half is outside the redesign. |
| 2026-12-06, task 10.4 (README "Web page" row) | left open; done 2026-12-06 by task R3-F | `README.md` is outside this task's files. The row already reads "Claim, edit and release permanent ports and apps, manage leases and stacks, set red zones and run a sweep." Batch R3a m20 closed the BACKLOG row on that reading. |
| 2026-12-06, task 10.4 screenshots (summary row polish) | left open | Nothing changed. |
| 2026-12-05, batch R2b, R2c and R2d informational rows (shared port and bind, Release app dependents preview, two binds on one port, sweep re-review) | left open | Nothing changed. |
| 2026-12-05, batch F sixth review, console edit walkthroughs not bound to the reader's inspection | left open | The guide fixes did not address it. |

## Verification

| Check | Result |
|---|---|
| Relative Markdown link check over `git ls-files '*.md'`: every relative target exists, and every fragment on a Markdown target matches a heading | `files 119 · relative links checked 246 · broken 0` (118 tracked files and this record) |
| The same check, rerun by task R3-F over the tracked files and the untracked R3a and R3b review records | `files 121 · relative links checked 250 · broken 0` |
| The Cover card's preview (`docs/design/console-design-system/project/components/Cover/preview.html`), rendered once in Chromium from a file URL by task R3-F | Its `var()` fills computed to black and its strokes to none, because `bundle.css` defines no palette (the host supplies it, as for every preview). With the Daylight palette's values supplied, every `var()` resolved. |
