# 0024 — Keep the console marks shipped in 0.5

## Context

The original design cards depict a cube. The detailed registry now uses
a bridge and the application dashboard uses a troll face. The cards and
the instructions for checking them had diverged from the product.

## Decision

Keep the inline bridge in the detailed masthead and the troll face in
the dashboard sidebar. Both appear beside the product name. The bridge
is decorative and uses the active palette. Show the binary version beside
the detailed wordmark. Keep historical artboards as design history.

## Alternatives rejected

Restoring the cube would change a shipped interface solely to match an
earlier mockup. Switching both views to a new logo would mix a branding
change into reliability work.

## Consequences

The detailed design cards and theme checks must use the bridge, including
the reduced-motion and forced-color cases. Neither mark needs a network request.

## Status

Accepted 2026-12-26 for the console milestone.
