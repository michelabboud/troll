# Canvas snapshot, 2026-12-05

The maintainer's live design canvas as it stood on 2026-12-05, taken from the
artifact with the coordinator's read. It is the implementation input for
phases 8–10 of the console redesign plan.

The approved 2026-12-04 copies in `../canvas/` are preserved unchanged, as the
plan's task 10.3 requires.

**The design did not change between the two snapshots.** Every difference is
the editor's serialisation: self-closing SVG tags gained explicit end tags,
`&` in the font URL became `&amp;`, and `canvas.json` had its keys
alphabetised and gained `attachments`, `noteOrder` and a `w` on the title
note. No colour, token, layout, control or wording differs.

Two elements in these artboards do not ship, by the plan's own decisions: the
**Rescan sockets** button, because **Refresh now** already performs that read,
and **Open** on an unclaimed listener, because observing a socket establishes
neither HTTP intent nor a path (ADR 0012).
