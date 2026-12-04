# Console design system — saved copy

The troll console's design system, as published to the maintainer's Claude
artifact on 2026-12-04, saved here so it lives in version control rather than
only in an artifact.

- **Artifact:** `https://claude.ai/code/artifact/5defd271-9ebb-44b7-b4f4-fb731aa47d8c`
  (private to the maintainer; the short link `claude.ai/artifact/CbnT1cCNk6z855tjypWZGo`
  resolves to the same one)
- **Built from:** `crates/troll/web/style.css`, `index.html` and `app.js` at
  v0.0.53, and verified against the console running on this machine
- **Companion:** the 4.11 design brief in `../2026-12-04-console-design.md` and
  its mockup. That brief is the *intent*; this is the *record of what shipped*.

## This describes the current console — it is not a redesign

Everything here documents the console as built in task 4.12 and ruled in batch D.
It contains no new visual direction. The modern/card/3D redesign the maintainer
asked for on 2026-12-04 is a separate, later phase and is not in these files.

## What is here

`project/` is the artifact's exact file layout, so this folder can be restored
to a Design System artifact unchanged.

| Path | What |
|---|---|
| `project/README.md` | the brand book: principles, voice, foundations, iconography, usage rules, open questions |
| `project/accessibility.md` | measured WCAG contrast for every pair the console uses, in both themes |
| `project/tokens.json` | the tokens — 22 colours × 2 themes, type scale, spacing, radius, each with a usage note |
| `project/components/bundle.css` | the component stylesheet |
| `project/components/<Name>/` | eleven component cards: guidelines plus a live preview |
| `project/design-system.json` | the artifact's own index |

## Relationship to `crates/troll/web/style.css`

**The shipped stylesheet is the source of truth. These files are derived from
it, and must not be fed back into the binary unchanged.**

`project/components/bundle.css` is `style.css` from its first component rule
(line 56) onward, byte for byte — verified by diff on 2026-12-04. The `:root`
blocks that open `style.css` are not in it, because the design system holds
those values in `tokens.json` instead.

That split is the one real difference, and it matters:

- `style.css` carries its two themes as a light `:root` plus an
  `@media (prefers-color-scheme: dark)` override. The console has no theme
  switch and follows the operating system.
- A design system compiles `tokens.json` into a `tokens.css` keyed on
  `[data-theme="…"]`, so the artifact's theme toggle can work.

So `bundle.css` plus a generated `tokens.css` **would not theme the console
correctly** — the dark theme would never apply. `bundle.css` also carries three
bridge lines at the top (`--mono`, the root font, and per-theme
`color-scheme`) that exist only to replace what `style.css`'s `:root` blocks
also carried.

To change a colour, edit `crates/troll/web/style.css` and update
`project/tokens.json` to match. Nothing generates one from the other today; if
that drift becomes a problem, generating `style.css` from `tokens.json` at
build time is the fix, and it is a backlog item, not a thing this folder does.

## Known issues recorded here

`project/README.md` ends with five open questions found while building this.
Three are defects with fixes agreed on 2026-12-04:

1. `--control` measures 2.84:1 against `--canvas` in the light theme, below the
   3:1 minimum for a non-text boundary.
2. `.field .small` matches no element on the live page, so dialog field hints
   render at label weight in full ink.
3. A drift count of `0` still takes its warning or danger ink.

The other two are open: `radius-md` and `radius-button` differ by 0.01rem, and
`accent` and `accent-fill` hold the same value in both themes.
