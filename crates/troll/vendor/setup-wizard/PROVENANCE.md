# Setup wizard provenance

- Source URL: https://github.com/michelabboud/rust-setup-wizard
- Tag: `v0.1.4`
- Commit: `34f929fcb2994c237601dda0218f04819a7a0619`
- Vendored: 2026-11-30
- Licence: MIT under this repository's licence and the grant in ADR 0003.

Michel, the sole copyright holder of the library, on 2026-11-29: "the setup
wizard is mine and I approve the use of it, just copy the code you need to
troll repo".

## Files and adjustments

`src/display.rs` supplies the card renderer. The upstream line references
below are for the pinned tag.

- Lines 1–3: removed `FromStr` and history imports used by removed items.
- Lines 5–73: removed progress defaults, `StatusWindowMode` (including
  its parsing implementation), and `WizardDisplayOptions`.
- Lines 85–122: removed unused `WizardTheme` methods `plain`, `ascii`,
  `primary`, `dim`, `bold`, `success`, `warning`, and `danger`.
- Lines 144–146, 156–158, and 172–174: removed the unused `branch`, `step`,
  and `prompt` glyph fields and their initializers.
- Lines 177–394: removed the progress status, value, row, and panel types
  and implementations, and the progress panel, anchored screen, note
  block, and prompt header renderers.
- Lines 421–439: removed `right_align_block`.
- Lines 459–532: removed `render_progress_row`, `styled_progress_status`,
  `truncate_middle`, and `is_rendered_card`.
- Lines 577–582: removed `pad_right_visible`.
- Lines 4, 395, 440, 458, and 576: removed blank lines.

There are no compile-only code adjustments. Troll includes `display.rs`
via a path attribute in its own wizard module. The upstream `lib.rs`,
`history.rs`, and `step.rs` are unused. The four tests in `lib.rs`
exercise removed progress, history, or step code and cannot compile against
the retained module, so they were omitted.

Re-vendor from a named tag, never edit in place.
