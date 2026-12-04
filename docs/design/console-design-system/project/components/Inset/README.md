A boxed notice inside a dialog — the error a submission came back with, the
state of the request in flight, or the values a record holds right now.

The dialog is where every write happens, so it needs its own place to say what
went wrong without the reader looking back at the page behind it.

## Variants

**Plain** — `band` ground, `rule` border. Status (*Reserving…*) and the
current-values block.

**Error** — `danger-bg`, and instead of a border a 0.23rem `danger` rule down
the leading edge. Its paragraph takes `.error-copy`: `danger` ink at weight
700. This is the heaviest text in the system, and it is correct here, because
it is the one message that stops a person committing a change.

**Warning** — `warning-bg` with `warning` ink, shared with the banner's warning
so the colour means the same thing wherever it appears. Used for lost page
access, with its *Reload* button inside the box.

## The pairs list

`.pairs` is a two-column `<dl>`: term in the first column, value right-aligned
in the second. It shows what a record currently holds before you change it — so
*Use current values* fills the form from something visible, not from memory.
Terms wrap anywhere (project names are user input); values are end-aligned so a
column of ports lines up on its last digit.

## Rules

- An inset belongs to a dialog. Page-level messages are **Banner**s.
- The error inset replaces nothing — it appears above the fields and the fields
  keep what the person typed. Never clear a form to show an error.
- `#dialog-current p` and the action result use `white-space: pre-line`, so a
  multi-line message from the server keeps its line breaks instead of being
  reflowed into a paragraph.
- Only one error inset at a time. If several fields are wrong, the message says
  so in one sentence.
- Keep `.error-copy`'s weight 700 for errors alone. It is the system's loudest
  text and loses its force if it is reused for emphasis.
