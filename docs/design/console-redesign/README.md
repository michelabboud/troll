# The console redesign — approved direction, 2026-12-04

The maintainer approved the direction of this redesign on 2026-12-04. It is the
intended look and behaviour of the web console. When it was approved it had not
been applied to `crates/troll/web/`; the *Implementation reference* below, dated
2026-12-06, says where it is now.

The source of truth is a canvas in Claude Design. Its artboards are copied here
so the direction survives in version control and can be read without the
design tool. The canvas's own address is in the maintainer's local notes, not
in this repository.

Two snapshots are kept, and both matter: `canvas/` is the copy the maintainer
**approved** on 2026-12-04 and is preserved unchanged, as task 10.3 of the
redesign plan requires; `canvas-2026-12-05/` is the **current** canvas and is
the implementation input for phases 8–10. The design itself did not change
between them — every difference is the editor's serialisation, listed in that
folder's own README.

| File | What it is |
|---|---|
| `canvas-2026-12-05/Main.dc.html` | current — the console: registry, filters, actions, the release confirmation |
| `canvas-2026-12-05/Apps.dc.html` | current — apps and local ports, one section per app |
| `canvas-2026-12-05/canvas.json` | current — the canvas index: frames, titles and the notes on each |
| `canvas-2026-12-05/README.md` | what that snapshot is, and the two elements in it that do not ship |
| `canvas/Main.dc.html` | approved 2026-12-04, preserved |
| `canvas/Apps.dc.html` | approved 2026-12-04, preserved |
| `canvas/canvas.json` | approved 2026-12-04, preserved |

The 2026-12-05 snapshot was re-read from the live canvas on 2026-12-05 and is
byte-identical to the committed copy, so it is current rather than stale.

## Implementation reference — 2026-12-06

The redesign is implemented in the shipped console. This section was written on
2026-12-06 against commit `f4261ae` (`VERSION` 0.0.86); the files named here are
the ones to read, and they win over this document where they differ.

| What | Where |
|---|---|
| The page | `crates/troll/web/index.html` (markup, the theme picker `#theme-picker`, the Cards / List buttons in `#density`, the listener filter `#listener-filter`, the action dialog) |
| The six palettes and every component rule | `crates/troll/web/style.css` |
| Reads, rendering, theme and layout persistence | `crates/troll/web/app.js` |
| The action dialog, the refresh controls and the release confirmation text | `crates/troll/web/actions.js` |
| The decisions that fixed the open questions | `docs/adr/0015-console-display-preferences.md` and `docs/adr/0016-verify-the-shipped-console-palettes.md` |
| The plan that applied the design | `docs/plans/2026-12-04-console-redesign-plan.md` |
| The saved design system for the shipped console | `docs/design/console-design-system/` |
| The palette guard and the saved-record checks | `palette_meets_contrast_minimums` and `published_palette_record_matches_stylesheet` in `crates/troll/src/serve/web.rs` |
| The browser tests | `tests/browser/` |

The review records that cover the implementation are the
`docs/reviews/2026-12-05-console-redesign-*` files:

| Record | Covers |
|---|---|
| [`2026-12-05-console-redesign-R1.md`](../../reviews/2026-12-05-console-redesign-R1.md) | batch R1: tasks 8.1 to 8.5 |
| [`2026-12-05-console-redesign-R2a.md`](../../reviews/2026-12-05-console-redesign-R2a.md) | batch R2a: tasks 9.1 and 9.2 |
| [`2026-12-05-console-redesign-R2b.md`](../../reviews/2026-12-05-console-redesign-R2b.md) | batch R2b: task 9.3 and the R2a fixes |
| [`2026-12-05-console-redesign-R2c.md`](../../reviews/2026-12-05-console-redesign-R2c.md) | batch R2c: task 9.4 |
| [`2026-12-05-console-redesign-R2d.md`](../../reviews/2026-12-05-console-redesign-R2d.md) | batch R2d: task 9.5 |
| [`2026-12-05-console-redesign-browser-check.md`](../../reviews/2026-12-05-console-redesign-browser-check.md) | the browser check of the integrated binary |

Two elements of the canvas do not ship, as
[`canvas-2026-12-05/README.md`](canvas-2026-12-05/README.md) records: the
**Rescan sockets** button and **Open** on an unclaimed listener. The two details
under *Two details that are plan conformance* are in the shipped page: the
release confirmation sentences are the constants `SINGLE_PORT_RELEASE_EFFECT`
and `LISTED_PORTS_RELEASE_EFFECT` in `actions.js`, and the listener filter has
the three states Listening, Silent and Listener unknown.

## What the redesign is

- **Cards, not a table.** Every port is its own card. Cards are grouped into
  sections: on the console by how the port is held (Claims, Leases, Listening
  with no claim), on the apps screen by the app that owns it.
- **A Cards / List switch** on both screens. Cards for a machine with a handful
  of ports, the list for one with a hundred. In the shipped page this must be
  one set of nodes and a class on the container, not two copies of the markup.
- **Depth from CSS 3D.** Cards sit on a shared `perspective` and lift flat on
  hover; the wordmark is a three-face cube built with `preserve-3d`; the claims
  tile carries an isometric rack of slabs. All decorative, all `aria-hidden`.
- **Actions are icons**, labelled for assistive technology, with release the
  only red one. A port with no claim offers **Claim** and no release at all,
  which a single action column could not express.
- **Lease cards carry a countdown meter** that turns warm under five minutes, so
  what is urgent is visible without reading a column of timestamps.
- **Six colour themes** behind a picker, three dark and three light.

## Two details that are plan conformance, not taste

Both must survive any revision of this design.

- **The release confirmation says, in words, that the process keeps running.**
  Decision 7 forbids troll from stopping or signalling a process, and the word
  "Release" implies otherwise to a reader who does not know that.
- **The listener filter has three states**, not two: Listening, Silent and
  Listener unknown. The socket scan reports `unknown` when a row cannot be read
  (`commands/inspect.rs`, `bind_status`), and folding that into "not listening"
  was a blocking finding of the batch E deep review.

## The themes, measured

Every palette was checked with the WCAG 2.x relative-luminance formula before
it was drawn. Text pairs clear 4.5:1; `control` — the operable boundary on a
button, input or select — clears 3:1 against both the page and a card, the same
rule the shipped console's `--control` token follows.

| Theme | Kind | ink/card | muted/card | accent/card | accent/aSoft | ok/okBg | warn/card | danger/card | fill ink/fill | control/page | control/card |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Slate | dark | 13.98 | 6.42 | 6.81 | 6.64 | 8.23 | 8.59 | 6.71 | 5.61 | 5.55 | 4.69 |
| Graphite | dark | 14.54 | 6.90 | 7.47 | 6.84 | 8.65 | 9.01 | 7.09 | 5.44 | 5.82 | 5.12 |
| Harbor | dark | 13.73 | 7.16 | 8.00 | 7.31 | 8.54 | 8.35 | 6.80 | 5.65 | 6.79 | 5.67 |
| Daylight | light | 15.85 | 6.58 | 7.47 | 6.49 | 4.77 | 5.93 | 6.54 | 6.54 | 3.38 | 3.66 |
| Meridian | light | 17.46 | 7.36 | 6.16 | 5.20 | 5.15 | 6.75 | 7.31 | 7.31 | 3.47 | 3.90 |
| Parchment | light | 16.09 | 7.53 | 5.88 | 4.95 | 5.66 | 6.26 | 6.57 | 6.57 | 3.48 | 3.82 |

Lowest text ratio across all six: **4.77:1**. Lowest operable boundary:
**3.38:1**.

Two notes on how those numbers were reached, because both are easy to get
wrong:

- A card's 1px edge is **not** held to 3:1. WCAG 1.4.11 covers boundaries a
  person operates, not every divider. The first check treated the card edge as
  a control boundary, failed all six themes at around 1.3:1, and was wrong to
  do so — the token held to 3:1 is `control`, as in the shipped stylesheet.
- The three light themes did fail the real check, at **2.85–2.95:1**, and were
  darkened. That is the same defect the shipped console fixed in 0.0.55, which
  measured 2.84:1.

A filled destructive button needs its own pair. `danger` is a light red on a
dark theme, so a button filled with it would carry pale text on a pale ground;
each theme therefore carries `dFill` and its own `dFillInk`.

## Translating it: what cannot be copied

The artboards are a mockup in the Design canvas format. Four things in them are
impossible in the shipped page, which is plain HTML, CSS and JavaScript embedded
in the binary (decision 9) and served under a strict Content-Security-Policy:

| In the mockup | In the page |
|---|---|
| a Google Fonts `<link>` | the existing system font stack; `font-src` is not granted |
| a `<style>` block and inline `style=` attributes | classes in `style.css`; the CSP grants `'self'` styles only |
| `onClick` attribute bindings | listeners in `actions.js` |
| `{{hole}}` template bindings | the existing DOM-building helpers — `innerHTML` is forbidden by the asset-safety test |

Icons become inline `<svg>` in the markup for the same reason. The theme
palettes translate directly, because they are already custom properties: the
mockup sets them on one root element, and the page can set them in `style.css`
under a `data-theme` attribute.

## Open when approved, decided 2026-12-05

Choosing a theme was a new kind of state for this page: the console followed
`prefers-color-scheme` and stored nothing. The decision is
[ADR 0015](../../adr/0015-console-display-preferences.md): the choice and the
layout are kept in the browser's `localStorage`. How
`palette_meets_contrast_minimums` grows to cover six palettes is
[ADR 0016](../../adr/0016-verify-the-shipped-console-palettes.md).
