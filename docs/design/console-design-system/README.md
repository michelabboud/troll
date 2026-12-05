# Console design system — saved copy

The troll console's design system, saved in this repository so it lives in
version control. **This folder is the record.** A Design System artifact on the
design tool was first published from these files on 2026-12-04; that artifact
is not part of the repository, its address is not in it, and nothing here checks
that the artifact matches this copy.

- **Source revision:** this copy describes `crates/troll/web/` (`style.css`,
  `index.html`, `app.js`, `actions.js`) at commit `f4261ae`, `VERSION` 0.0.86 —
  the redesigned console, with the component cards written for it.
- **Companions:** the 4.11 design brief in `../2026-12-04-console-design.md` and
  its mockup are the intent of the first console. `../console-redesign/README.md`
  holds the approved direction of the redesign, its canvas files and the measured
  palettes, and says where the implementation is. This folder is the **record of
  what ships**.

## What it describes

The console as redesigned: two screens (Console, and Apps and local ports), six
named colour palettes behind a theme picker, a Cards / List switch, summary
tiles, entries with named icon actions, and one action dialog.

## What is here

`project/` is the artifact's file layout, so this folder can be restored to a
Design System artifact.

| Path | What |
|---|---|
| `project/README.md` | the brand book: principles, voice, foundations, iconography, usage rules, open questions |
| `project/accessibility.md` | measured WCAG contrast for every pair the console uses, in the six palettes |
| `project/tokens.json` | the tokens — 37 colours in six palettes, the type styles, spacing and radius, each with a usage note |
| `project/components/bundle.css` | the component stylesheet for the previews, with a header comment that says what is shipped and what is bridge |
| `project/components/<Name>/` | eleven component cards: guidelines plus a live preview |
| `project/design-system.json` | the artifact's own index |

### The eleven component cards

Each card folder has a `preview.html`; every folder except `Cover` also has a
`README.md`. The *Shows* column is the subtitle in the preview's first line.

| Card | Group | Shows |
|---|---|---|
| `Masthead` | Shell | Cube wordmark, address, theme, refresh and pause |
| `MetricTile` | Data | Real summary counts, drift filters, claims rack |
| `RegistryPanel` | Data | Entries and groups, in Cards and in List, with the same content |
| `StateBadge` | Data | State pills, lease urgency text and the lease meter |
| `Button` | Controls | Primary, secondary, danger, link, icon action, disabled, pressed |
| `ActionsMenu` | Controls | Entry actions: Cards with labels, List icon-only |
| `Banner` | Feedback | Page-level: loading, stale, scan, access, action result |
| `Inset` | Feedback | Dialog notices: error, access, status, current values, changes |
| `Field` | Forms | Label, control, hint; read-only, disabled, checkbox, repeating rows |
| `ActionDialog` | Overlays | Release app: the effect, the targets, the typed confirmation |
| `Cover` | none | The product cover: the cube wordmark and a slab of numbered slots, drawn as SVG. Preview only |

`ActionsMenu` keeps its name from the first console. There is no menu in the
shipped page; the card describes the named buttons that replaced it.

## Relationship to `crates/troll/web/style.css`

**The shipped stylesheet is the source of truth. These files are derived from
it, and must not be fed back into the binary unchanged.**

`project/components/bundle.css` is `style.css` from the universal-selector
`box-sizing` rule to the end of the file, byte for byte. Everything above that
rule in `bundle.css` is a preview bridge, and its header comment lists it: the
root font and `--mono`, and a `color-scheme` per palette. The palette blocks
that open `style.css` are not in `bundle.css`, because the design system holds
those values in `tokens.json`.

So `bundle.css` plus palettes generated from `tokens.json` **would not theme
the console correctly** as shipped. `style.css` follows the operating system's
colour scheme when no theme is chosen (a light `:root` that is Daylight, and a
dark `@media (prefers-color-scheme: dark)` block that is Slate), and the
bridge has no such rule.

To change a colour, edit `crates/troll/web/style.css` and update
`project/tokens.json` and the table in `project/accessibility.md` to match.
Nothing generates one from the other today; generating `style.css` from
`tokens.json` at build time is a backlog item, not something this folder does.

## What is checked, and what is not

The offline Rust tests in `crates/troll/src/serve/web.rs` read three of these
files and compare them with the embedded stylesheet:

- `palette_meets_contrast_minimums` reads the six palettes out of the
  stylesheet and fails if any pair in its inventory is below its minimum. Run
  with `--nocapture`, it prints the table.
- `published_palette_record_matches_stylesheet` fails if the table in
  `project/accessibility.md` differs from that printed table, if any of the 37
  colours in `project/tokens.json` differs from the stylesheet's value in any of
  the six palettes, or if `project/components/bundle.css` differs from
  `style.css` from the `box-sizing` rule onward.
- `tests/browser/test_palettes.py` reads computed colours from the served page.

Nothing checks the type, spacing and radius tokens, the card guidelines, the
previews or the prose. When a colour, a radius or a component rule changes in
`crates/troll/web/`, update the matching file here in the same commit.

## Open items

The brand book's *Open questions* lists what the stylesheet has not settled:
`radius-md` against `radius-button`, tokens that hold the same value in every
palette, and five tokens that no rule reads.
