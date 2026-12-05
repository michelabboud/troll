The one piece of persistent chrome: the cube wordmark, the address the page was
served from, the theme picker, and the refresh controls.

It is a `<header class="masthead">` wrapping a `.wrap.masthead-inner` flex row
that puts `.brand` on the left and `.header-tools` on the right, and wraps to
two lines when the window is narrow. The preview shows three states of it:
running, paused with a named palette, and before the first successful read.

## The parts

**The cube wordmark** is CSS, not a file. `.cube` is a 1.4rem (19.6px) square
holding three `<i>` faces, `.top`, `.front` and `.side`, each placed with
`translateZ(.7rem)` and filled from `mark-top`, `mark-front` and `mark-side`.
`.cube` itself is turned with `rotateX(-22deg) rotateY(-34deg)`. It carries
`aria-hidden="true"` because the `<strong>troll</strong>` beside it already
says the name. Under `prefers-reduced-motion: reduce` the transform is removed
and `.top` and `.side` are hidden, leaving the front face flat. In
forced-colors mode each face gets a 1px `CanvasText` border.

**The address** is `127.0.0.1:` followed by the port the service was started
on. `index.html` holds a `{{TROLL_PORT}}` placeholder and the service replaces
it when it serves the page. It is `#listening-address`, set in `mono`, muted,
and separated from the wordmark by a 1px `rule` border on its start side.

**The theme picker** is a labelled native `<select>` (`#theme-picker`) offering
System, Slate, Graphite, Harbor, Daylight, Meridian and Parchment, in that
order. A named palette is applied by setting `data-theme` on `<html>`. System
removes the attribute, and the stylesheet then gives Daylight in light mode and
Slate in dark mode. An explicit choice is stored in browser `localStorage`
under `troll.console.theme`; choosing System removes the stored value. A stored
value that is not one of the six names is read as System. If storage refuses a
read or a write, the choice still applies to the open page (`readTheme`,
`saveTheme` in `app.js`; `tests/browser/test_theme.py`). The decision is ADR
0015.

**The last-refreshed time** is a `<time id="last-refresh">` inside a muted
label. It reads `Never` until the first refresh succeeds. Each successful
refresh writes the local time with seconds as its text and an ISO instant in
its `datetime` attribute. A failed refresh leaves both as they were. The value
is `text`-coloured and the words around it are muted.

**Refresh now** (`#refresh-now`) starts a fresh read of the registry at once,
and works while the automatic refresh is paused.

**Pause refresh** (`#refresh-toggle`) swaps its own label between *Pause
refresh* and *Resume refresh*. While paused, the five-second timer and a tab
becoming visible again start no read. Pausing aborts a pending read that the
timer or a tab becoming visible started; a read from *Refresh now*, *Retry*, the first load or an open
action dialog is not aborted. Resuming starts a read immediately
(`refreshToggle` handler in `actions.js`).

## Startup

`index.html` ships *Refresh now* and *Pause refresh* with the `disabled`
attribute. The last lines of `actions.js` enable both, register the
five-second timer and call `refresh()` once, in that order, in the same
script run. The first read is therefore started with both controls already
enabled. It requests `/api/v1/ports`, `/api/v1/drift`, `/api/v1/apps` and
`/api/v1/zones` together, and the time stays `Never` until all four arrive.
`test_both_screens_load_once_with_production_headers_and_no_violations` in
`tests/browser/test_console.py` pins one such read at startup and no timer read
before the first poll is due.

## Rules

- The 3px `accent` top border (`.masthead`) is the masthead's own edge.
- The address is machine text: `mono`, and the port is part of it.
- The refresh status and the two buttons stay on the right. The theme picker
  sits to their left, in the same `.header-tools` row.
- `min-height: 4rem` (56px) on `.masthead-inner` holds the bar at one height
  while the time changes width.
- The Cards / List switch is not in the masthead. It is in the toolbar under
  the summary; see the RegistryPanel card.
