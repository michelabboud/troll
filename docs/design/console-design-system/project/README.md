# Troll Console

The design system of the troll port-manager console: one page, served by one
Rust binary, that shows who is listening where on a single machine. It has two
screens, **Console** and **Apps and local ports**, and two layouts for the
entries on both, **Cards** and **List**.

This is a record of what ships, not a proposal. Every value here was read from
`crates/troll/web/` at revision `f4261ae` (`VERSION` 0.0.86) — the stylesheet,
`index.html` and the two scripts — and is checked against it as described in
the folder's top-level `README.md`. Where the shipped code and a prettier idea
disagreed, the shipped code won and the disagreement is written down under
*Open questions*.

## What this interface is for

Someone opens this page because a port is behaving unexpectedly. They are
mid-task, mildly annoyed, and want one fact: who holds 4760, and is anything
actually on it. The console answers with a summary row of four tiles, a search
box and filters, and then the registry itself: every claim, lease and listening
port as its own card in Cards, or as one row in List.

Three principles follow, and every rule further down is one of them applied.

**Silence is not a fault.** A claimed port with nothing listening is the normal
resting state of this machine, so it is drawn in `quiet` — a plain neutral, not
an amber. Only a real conflict earns `danger`. A system that cries wolf about
its own resting state gets ignored on the day it matters.

**The machine's words stay machine-shaped.** Ports, bind addresses, URLs and
PIDs are set in `mono` with tabular figures. A person scanning a column of
ports is pattern-matching digits, and proportional figures break that. It also
marks, without a word of explanation, which text can be copied into a shell.

**Nothing moves under the pointer.** The page refreshes on a five-second timer
and can be paused. A card's hover changes its shadow; the card and the controls
inside it keep their position. Under `prefers-reduced-motion: reduce` the
cards, tiles, cube and rack have no transform and no transition.

## Voice

Labels are nouns, buttons are verbs, and neither is cute. *Reserve app*,
*Claim port*, *Take lease*, *Release app*. The product is called troll, and the
temptation to name things after the joke was resisted everywhere — there is no
"bridge", no "toll". Sentences in hints and empty states are complete and end
in a full stop: *No red zones. Add a zone to block allocation in its ranges.*
An empty state always says what the thing is and how to make one.

Numbers are never softened. A count is a count; "Leases expiring within 2 h"
says the window rather than "soon".

## Visual foundations

### Colour

Thirty-seven tokens in six palettes: three dark (Slate, Graphite, Harbor) and
three light (Daylight, Meridian, Parchment). No token exists in one palette
only. With no explicit choice the console follows the operating system, which
gives Daylight in a light scheme and Slate in a dark one; the theme picker in
the masthead sets one of the six by name.

The tokens group by job:

- **Grounds.** `canvas` holds the page. `surface` holds cards, the masthead,
  the dialog, inputs and banners. `band` is one step off surface, for groups,
  insets and the lease meter's track. `soft` is the neutral hover and disabled
  ground, and `button` the resting ground of a secondary button. `highlight` is
  the bright top edge of a card's shadow.
- **Text and lines.** `text` and `muted` are the two text ranks. `rule` is the
  decorative divider; `control` is the boundary of anything you can operate.
- **Accent.** `accent` is the link and brand colour; `accent-text`,
  `accent-fill`, `accent-hover` and `accent-soft` are the primary action and the
  pressed and matched states; `focus` is the outline.
- **States.** `live` means a socket is genuinely listening; `quiet` means
  claimed but silent, or a listener troll cannot identify; `warning` means
  something will lapse; `danger` means a conflict or an error. Each is an ink
  with a ground, used together as a pill.
- **Destructive fill.** `dFill` and `dFillInk`, used only by the committing
  button of a destructive dialog.
- **Decoration.** `chip-*` colour the port chips and project marks; `mark-top`,
  `mark-front` and `mark-side` colour the cube wordmark and the claims rack.

Depth is a shadow and a tilt. Each card in Cards sits on a shared
`perspective: 1600px`, is turned by `rotateX(2deg)`, and carries a `box-shadow`
made of a `highlight` inset edge and a soft drop shadow; hover changes the
shadow. List removes the shadow, the tilt and the transition.

Each pill carries a dot in `currentColor` beside its words.

`danger` is ink on the ordinary button: *Release*, *Remove* and *Release app*
are red lettering on the button ground. The one filled red button is the dialog's
committing button of a destructive action.

### Type

Two system stacks: `system-ui` for everything, `ui-monospace` for machine text.
No font files ship.

The one thing to know: **the root font-size is 14px, not 16px**, set by
`font: 14px/1.45` on `:root`. Every `rem` in this system is therefore 14px —
`.85rem` of group-header padding is 11.9px, and the `1.4rem` cube is 19.6px.
Read every spacing and radius token with that in mind.

Weights are variable-font values rather than the usual 400/700: 550 on a
summary button's label, 650 on buttons, field labels and tile headings, 690
inside a state pill, 700 on a port number, 720 on a count. The ladder is
deliberate: small text has to get heavier to hold its rank against large text.

### Space

The stylesheet publishes no spacing variables, so the thirteen tokens here are
a record of what is in use rather than a scale that was designed up front. They
are not a geometric series and do not pretend to be. `space-085` (11.9px) is
the one to reach for first: it is the inline padding of a group header and the
block padding of a card.

### Shape

Eleven radii, from the 2px face of the cube to the 999px lease meter, with the
card at 10.5px and the dialog at 7.7px. Borders are 1px `rule` for structure
and 1px `control` for anything you can operate. The heavy edges are the 3px
`accent` line across the top of the masthead, and the `.23rem` leading rules on
a success banner and an error inset.

## Iconography

**The console ships no icon file and no logo file.** This is worth stating
plainly rather than leaving someone to search for an asset folder that does not
exist.

The mark is the **cube wordmark**: `.cube`, three `<i>` faces filled from
`mark-top`, `mark-front` and `mark-side`, turned with `rotateX(-22deg)
rotateY(-34deg)` and `aria-hidden`. The claims rack on the first summary tile
is eight `<i>` slabs in the same way. Both are CSS, scale with the root font
size and cost no request. Under `prefers-reduced-motion: reduce` the cube
shows its front face only and the rack's slabs sit side by side.

The glyphs on buttons are fixed inline SVG paths in the `ICONS` map in
`app.js`, 16 by 16, drawn with `stroke: currentColor` and built with
`createElementNS`; the **Button** card lists them. Registry text never reaches
an SVG attribute.

## Using the tokens

- A pair of text over a ground is held to 4.5:1 when it appears in
  `accessibility.md`, in all six palettes. A pair that is not in that table is
  not checked.
- Secondary text is `muted`, never `text` at reduced opacity. The stylesheet
  sets `opacity` once, on the search placeholder, and it is `1`.
- A border you can operate is `control`. A border that only divides is `rule`,
  and `rule` is not contrast-checked. Never swap them.
- A state on a port or a lease is a pill: ink, ground and dot together. No row
  is tinted by state; the one entry-level tint is `.match`, which means "matches
  your search".
- Focus is the `focus` colour, 2px, offset 3px, on every `:focus-visible`
  element, and the stylesheet never sets `outline` to nothing.
- A destructive action is `danger` ink on a normal button. The dialog's
  committing button for a destructive action is filled with `dFill`; no other
  button is.

## Open questions

Things the shipped stylesheet has not settled. They are recorded here because a
design system that hides its own loose ends is just a screenshot.

1. **`radius-md` is 0.35rem and `radius-button` is 0.36rem.** A 0.14px
   difference nobody chose. One of them should go.
2. **Several tokens hold the same value in all six palettes.** `accent`,
   `accent-text` and `focus`; `accent-fill` and `accent-soft`; `press` and
   `accent-hover`; `muted` and `quiet`; `band`, `soft`, `quiet-bg` and
   `warning-bg`. They are separate names in the stylesheet and in the
   `tokens.json` list, and none has been merged.
3. **Five tokens are defined in every palette and read by no rule:** `press`,
   `accent-line`, `live-line`, `danger-line` and `chip-b`. They come from the
   approved canvas.

### Settled

Three defects found when this system was first written, fixed in 0.0.55:

- `control` measured below the 3:1 non-text minimum against the page in the
  original single palette. The `control` pairs are in `accessibility.md` now,
  and `palette_meets_contrast_minimums` fails the build if one drops below its
  minimum.
- Field hints rendered at label weight, because `.field .small` matched no
  element. The selector is `.field :is(.small, small)`.
- A zero count took its state ink. The ink is applied by script, only when the
  count is above zero.

## How to read the rest of this system

The **Colors**, **Typography**, **Spacing** and **Shape** sections hold the
tokens with a usage note on each. The **Components** section has eleven cards,
each one live and themed — `Masthead`, `MetricTile`, `RegistryPanel`,
`StateBadge`, `Button`, `ActionsMenu`, `Banner`, `Inset`, `Field`,
`ActionDialog` and `Cover`. Ten have a guideline and a preview; `Cover` is a
preview only. Their stylesheet is `components/bundle.css`, whose component rules
are the shipped ones, byte for byte; the file's header comment says what else it
holds.

The sample data in every preview is invented.
