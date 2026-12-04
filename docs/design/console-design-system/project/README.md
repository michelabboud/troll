# Troll Console

The design system of the troll port-manager console: one page, served by one
Rust binary, that shows who is listening where on a single machine.

This is a record of what ships, not a proposal. Every value here was read from
`crates/troll/web/style.css` at v0.0.53 and then verified against the console
running on the maintainer's machine — the palette, the root font size and the
rendered weights were all read back out of the live page, not estimated. Where
the shipped code and a prettier idea disagreed, the shipped code won and the
disagreement is written down under *Open questions*.

## What this interface is for

Someone opens this page because a port is behaving unexpectedly. They are
mid-task, mildly annoyed, and want one fact: who holds 4760, and is anything
actually on it. The console is a reference table, not a dashboard — so it is
dense, it refreshes itself, and it never animates.

Three principles follow, and every rule further down is one of them applied.

**Silence is not a fault.** A claimed port with nothing listening is the normal
resting state of this machine, so it is drawn in `quiet` — a plain neutral, not
an amber. Only a real conflict earns `danger`. A system that cries wolf about
its own resting state gets ignored on the day it matters.

**The machine's words stay machine-shaped.** Ports, bind addresses, URLs and
PIDs are set in `mono` with tabular figures. A person scanning a column of
ports is pattern-matching digits, and proportional figures break that. It also
marks, without a word of explanation, which text can be copied into a shell.

**Nothing moves on its own.** The page refreshes on a timer and can be paused,
but no row slides, fades or animates. There is no transition anywhere in the
stylesheet, and that is deliberate: a table that re-sorts under the cursor is
worse than a stale one.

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

Twenty-two tokens, in two themes that are complete mirrors of each other — no
token exists in one theme only. The structure is four grounds, two text ranks,
two line weights, five accents and four states.

The four grounds step quietly: `canvas` holds the page, `surface` holds
everything you read, `band` is one step off surface for table heads and panel
headers, and `soft` is the hover fill. The steps are small on purpose. Depth
here comes from a 1px border, never from a shadow — the system defines no
shadow at all.

The four states are the heart of it. `live` means a socket is genuinely
listening; `quiet` means claimed but silent, or a listener Troll cannot
identify; `warning` means something will lapse; `danger` means a conflict.
Each is an ink and a ground used together as a pill, and each pill carries a
dot in `currentColor` — so the four states differ in lightness and shape
position, not hue alone, and survive being printed or read by someone who does
not separate red from green.

`danger` is ink only. A destructive button is red lettering on the ordinary
surface, never a red fill, so *Release app* can sit in every panel header
without the page looking alarmed.

### Type

Two system stacks: `system-ui` for everything, `ui-monospace` for machine text.
No font files ship, and that is the right call for a tool that must start
instantly off localhost.

The one thing to know: **the root font-size is 14px, not 16px**, set by
`font: 14px/1.45` on `:root`. Every `rem` in this system is therefore 14px —
`0.85rem` of cell padding is 11.9px, and a `1.6rem` brand mark is 22.4px. Read
every spacing and radius token with that in mind.

Weights are variable-font values rather than the usual 400/700: 550 on a tile
label, 650 on buttons and field labels, 690 inside a state pill, 700 on a port
number, 720 on a tile count. The ladder is deliberate — small text has to get
heavier to hold its rank against large text.

### Space

The stylesheet publishes no spacing variables, so the ten tokens here are a
record of what is in use rather than a scale that was designed up front. They
are not a geometric series and do not pretend to be. `space-085` (11.9px) is
the one to reach for first: it is the inline padding of a table cell and of a
panel header, and it sets the page's horizontal rhythm.

### Shape

Seven radii for seven roles, from the 4.2px state pill to the 7.7px dialog —
larger container, larger radius, consistently. Borders are 1px `rule` for
structure and 1px `control` for anything you can operate. The only heavy edge
in the system is the 3px `accent` line across the top of the masthead, and the
0.23rem leading rules on a success banner and an error inset.

## Iconography

**There are no icon files, and no logo file.** This is worth stating plainly
rather than leaving someone to search for an asset folder that does not exist.

The mark is geometry: a 22.4px rounded tile in `accent-soft` holding an 8px
square rotated 45°, drawn as a 2px `accent` border on a `::before`
pseudo-element. A diamond — a port on a map. It scales with the root font size
and costs no request.

The only other glyphs are two literal characters in the markup: `↗` on a link
that opens a new tab, and `▾` on an actions menu. Both are text, both inherit
colour, neither needs a file. If a third symbol is ever needed, the first
question is whether a word would do.

## Using the tokens

- Text goes on `surface`, `band`, `canvas` or `accent-soft`. Those four grounds
  are contrast-checked against `text` and `muted` in both themes; nothing else
  is.
- Secondary text is `muted`, never `text` at reduced opacity. The system has no
  opacity scale, and faking one breaks the contrast guarantees.
- A border you can operate is `control`. A border that only divides is `rule`.
  Never swap them: `rule` is a 1.3:1 hairline and is invisible as an affordance.
- A state is always a pill — ink, ground and dot together. Never colour a row,
  and never use a state ink as body text.
- Focus is `focus`, 2px, offset 3px, and it is never removed. The console is
  used by people who arrive by keyboard from a terminal.
- A destructive action is `danger` ink on a normal button. It never gets a
  fill, and it is never the primary button in a dialog unless the dialog exists
  only to destroy something.

## Open questions

Things the shipped stylesheet has not settled. They are recorded here because a
design system that hides its own loose ends is just a screenshot.

1. **`radius-md` is 0.35rem and `radius-button` is 0.36rem.** A 0.14px
   difference nobody chose. One of them should go.
2. **A zero count still takes its state ink.** On the live console, "Leases
   expiring within 2 h: 0" renders the `0` in `warning`, and "Zone conflicts: 0"
   renders it in `danger`. The two calmest numbers on the page are drawn as the
   two loudest. The ink should follow the value, not the column.
3. **Field hints render at label weight.** The stylesheet has
   `.field .small { font-weight: 400; color: var(--muted) }`, but the dialog
   builds its hints as bare `<small>` elements, so that rule matches nothing and
   the hints inherit `.field`'s 650 weight in full `text` ink. Measured on the
   running console: the hint under *App name* computes to weight 650 in
   `#edf1f8`, while the fieldset's own hint computes to 400 in `#a8b5c9`. Two
   rules for one role; only one fires.
4. **`control` is below the non-text minimum on `canvas`.** 2.84:1 where 3:1 is
   required. See the Accessibility section.
5. **`accent` and `accent-fill` are the same value in both themes.** Either the
   split is real and they should diverge, or it is not and one should go.

## How to read the rest of this system

The **Colors**, **Typography**, **Spacing** and **Shape** sections hold the
tokens with a usage note on each. The **Components** section has eleven cards,
each one live and themed — `Masthead`, `MetricTile`, `RegistryPanel`,
`StateBadge`, `Button`, `ActionsMenu`, `Banner`, `Inset`, `Field` and
`ActionDialog`. Their stylesheet is the shipped one, loaded unmodified, so what
you see on a card is what the console does.

The sample data in every preview is invented. The real registry on the
maintainer's machine names real projects and real process IDs, and none of that
belongs in a page that can be shared.
