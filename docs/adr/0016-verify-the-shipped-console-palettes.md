# 0016 — Check every shipped console palette and its rendered states

## Context

The Rust test in `crates/troll/src/serve/web.rs` splits the embedded `STYLE` string at the first light root and the first dark media block. A later redefinition can win in the browser without being measured. Batch E also found missing pairs on pressed tiles and hovered buttons. The design canvas measures ten pairs per theme. The working console adds forms, status banners, focus rings and destructive confirmations. A passing canvas measurement does not establish their contrast.

## Decision

Keep `palette_meets_contrast_minimums` inside the offline Rust gate. Replace its first-block splitter with a **restricted palette format checked across the whole shipped stylesheet**. Keep the existing luminance calculation. No runtime preprocessing or CSS parsing crate is required.

1. Define the six complete sets of semantic colours in six named root rules. The Daylight selector also supplies the default root. A dark media rule for a root without a theme supplies the System dark fallback. Require its checked values to equal Slate's. Explicit selectors always take effect under either operating-system scheme. Components consume the colours with custom properties.
2. Make the permitted selector forms and checked colour names explicit. Read declarations across balanced blocks, handling comments, whitespace, multiple declarations on a line and nested media rules. Require one literal sRGB hex value per checked name in every palette. Reject missing, repeated or unexpected palette rules, unsupported values and assignments to those names anywhere else, including later root, component, state and media overrides. Report the token and location. This is a constrained format for our own CSS. If a new CSS construct could redefine a checked colour outside that format, fail closed or change the format and its tests together.
3. Maintain **one inventory of foreground, background, use and threshold**, applied to all six palettes. Carry forward the shipped text, muted, link, badge, hover, pressed, boundary and focus combinations where used. Add the ten artboard pairs and combinations introduced by real components, including destructive text on its own fill, hover and focus. Text must reach 4.5:1. Operable edges, meaningful graphical indicators and focus against the adjacent surface must reach 3:1. A decorative card divider is a separate token. Compare the unrounded ratio and report theme, state, tokens, result and minimum. Round only for publication.
4. Derive the six-column table in the design system's `project/accessibility.md` from this same inventory and measured values. Verify its row set and rounded figures, and the six colour maps in `project/tokens.json`, against the embedded CSS. The archived canvas table retains its original scope. If a new placement needs another ink or boundary, record the measured adjustment.
5. A host browser check applies every named theme and both System schemes to the **served** page. Read computed styles on representative elements in default, hover, pressed, focus, warning and destructive states, including the backgrounds behind controls. Check native scheme selection, actual token use and all added pairs. Inspect text over a flat surface or measure its worst actual background. Keep decorative gradients off text and operable edges. The static check proves palette values and declared pairs. The browser check catches a component using a different colour or inheriting an unexpected background.

Regression evidence includes a failing later override, a missing palette/token, a wrong automatic fallback, a text pair below 4.5, an operable edge below 3 and a stale published ratio. Keep failing variations in test inputs, separate from the shipped CSS.

**Format note (2026-12-05).** The palette guard rejects unquoted `url()` tokens and reports the line where the token opens.

## Alternatives rejected

- **Extend the two splits to six and copy the pair list six times.** Simple to write, but later rules still escape the test and the six lists can diverge.
- **Use only `getComputedStyle` in a browser.** This gives the real cascade, including component overrides. As the sole gate it would trade the ordinary offline Cargo check for browser provisioning and limit coverage to states exercised in a fixture.
- **Use a full CSS parser or generate CSS from design-token JSON.** A parser still needs selector matching and cascade evaluation. A generator would introduce a second source path or a build step for small, static palettes. The current binary already embeds the authoritative stylesheet directly.

## Consequences

A colour change may require refreshing the saved token values and measurement table in the same change. Component spacing, responsive layout and motion remain ordinary CSS. A contributor adding a coloured state owns its entry in the inventory and a rendered example. The gate can name exactly which surface failed.

## Status

Accepted 2026-12-05 with the [console redesign plan](../plans/2026-12-04-console-redesign-plan.md), which the maintainer approved that day.
