# Console density baseline: the shipped table layout, 120 entries

Task 9.2 of the [console redesign plan](../plans/2026-12-04-console-redesign-plan.md). Task 9.1's List view and Cards view are compared with these numbers in the plan's "Density and access" acceptance row.

| | |
|---|---|
| Date | 2026-12-05 |
| troll commit | `d77494e2351b7746e19e24aeeb85aae5e22c7b51` (`git rev-parse HEAD`), `VERSION` 0.0.86 |
| Layout measured | The console as shipped at that commit: one `<table>` per section, no card renderer |
| Viewport | 1280 × 900 CSS pixels, device scale factor 1 |
| Font size | The page's own root size, 14 px; no zoom and no user font setting |
| Browser | Playwright's Chromium headless shell, version 159.0.8154.6 (`tests/browser/requirements.txt` pins Playwright 1.65.3) |
| Fixture | `tests/browser/scale_fixture.py`, case `dense`, 120 port entries |
| Area | 600 CSS pixels |

## What was loaded

The dense case is seeded through the troll CLI into an isolated registry (see [`tests/browser/README.md`](../../tests/browser/README.md)). Its listener data is the fixture's controlled overlay of `/api/v1/ports` and `/api/v1/drift`, so the host's own sockets do not appear.

| Section in the shipped page | Entries | Made of |
|---|---|---|
| Apps | 28 | 8 apps, 2 to 5 components each, 8 of the 28 components with the service role |
| Services and single claims | 33 | 21 single claims without a component (one is the fixture's base claim), 12 service claims, 3 of them with `used_by` lists of 6, 2 and 12 projects |
| Leases and temporary stacks | 31 | 14 standalone leases and 7 stacks with 17 members: five stacks of 3, 3, 3, 4 and 2 members and two stacks of one member |
| Unregistered listeners | 28 | Sockets on 127.0.0.1, `::1` and `0.0.0.0`, some sharing a port across binds |
| Red zones | 4 | Three enabled and one disabled; the ranges overlap; 26 allocations conflict with an enabled zone |

Across the 92 registered entries the controlled listener status is 18 Listening, 46 Silent and 28 Listener unknown (a missing status, `unknown`, or a status the console does not recognise). 29 entries carry hostile-looking literal text, 13 carry bidirectional text and 9 carry long text.

## Method

`scale_fixture.measure_density(page, section, rows, area)` runs in the page after the first render. The polling loop is paused, so no re-render happens during the measurement. For one section it takes the entry elements in document order (`tbody tr` inside the section's element) and reports:

- **`fit_from_section_top`** is the number of entries whose bottom edge is within 600 px below the top of the section element. Section headings, group headers and table headings take their real share of the area.
- **`fit_rows_only`** is the largest *n* such that the heights of the first *n* entries add up to at most 600 px. Everything between entries is ignored.
- **`fit_at_median_height`** is 600 divided by the median entry height, rounded down. A few tall entries do not decide it.
- The minimum, median and maximum entry height, the section height, and the median height divided by the computed line height (`median_row_lines`).

The plan's acceptance row speaks of two-line entries. The shipped table rows are taller than two lines (see `median_row_lines`). The numbers below are for the entries the shipped page renders for this fixture. A later layout is measured with the same function, on the same fixture and viewport, with its own section and entry selectors.

To reproduce, run from the repository root, with the venv and built binary from the [README](../../tests/browser/README.md):

```sh
tests/browser/.venv/bin/python -B tests/browser/scale_fixture.py
```

It prints the figures below as JSON. Two consecutive runs on this commit printed identical output.

## Results

Heights are CSS pixels. Fit counts are whole entries in the 600 px area.

| Section | Entries | Fit from section top | Fit, rows only | Fit at median height | Row height min / median / max | Median in lines | Section height |
|---|---|---|---|---|---|---|---|
| Apps | 28 | 5 | 7 | 8 | 70.4 / 71.7 / 89.6 | 3.5 | 2860 |
| Services and single claims | 33 | 3 | 4 | 4 | 105.2 / 143.4 / 352.0 | 7.1 | 5966 |
| Leases and temporary stacks | 31 | 4 | 7 | 6 | 70.4 / 88.3 / 105.7 | 4.3 | 3329 |
| Unregistered listeners | 28 | 10 | 11 | 11 | 51.8 / 52.3 / 52.3 | 2.6 | 1527 |
| Red zones | 4 | 0 | 1 | 1 | 120.0 / 529.4 / 830.0 | 26.1 | 1781 |

The computed line height is 20.3 px. A red zone row lists a link for each allocation in conflict (`zoneRow` in `crates/troll/web/app.js`); the first zone row is taller than the area.

## Use

Task 9.1 repeats the measurement for Cards and List on the same dense case at the same viewport and area, for comparison with the table above. Which columns the comparison uses, and whether the new sections map one-to-one onto the five table sections, is that task's call; the fixture's `expected["entries"]` gives each entry's section and kind, so a mapping can be stated per entry.
