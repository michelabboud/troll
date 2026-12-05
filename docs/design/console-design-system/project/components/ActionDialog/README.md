A native `<dialog>`, and the only place in the console where anything is
written.

The registry page itself is read-only: every claim, release, renewal and zone
change goes through this one component, built from a description of the action
rather than hand-written per action. That is why there is exactly one dialog
element in the markup and the fields are generated into it.

## Order of contents

Fixed, top to bottom, each part hidden until it has something to say:

1. **Title** — the action, as a verb phrase. *Reserve app*, *Release stack*.
2. **Description** — muted, one or two sentences of the rule that governs the
   action: which range it allocates from, what happens to existing claims.
3. **Error inset** — what the last attempt came back with.
4. **Access inset** — a warning when the page's write token has gone, with its
   own *Reload*.
5. **Status inset** — the request in flight.
6. **Scope** — a summary of what the action affects, with a list of entries
   when applicable.
7. **Current values** — a `.pairs` list of what the record holds now.
8. **Fields** — in a `<fieldset>` with its border and padding removed.
9. **Actions** — `.form-actions`, right-aligned.

A reader meets the stakes before the inputs. *Release stack* names the stack
by group ID and lists every lease it will remove from the registry.

## The buttons

*Cancel* first, then the recovery paths, then the committing button last and
primary. Two recovery buttons exist because reads can fail independently of
writes: *Retry read* when the current values could not be fetched, and *Use
current values* to fill the form from what the record holds. On a destructive
action `#dialog-submit` takes `.danger` — `danger` ink **and** a `danger`
border, the one place the border is tinted too.

`.form-actions .button` grows to `min-height: 2.45rem` so the buttons match the
inputs above them.

## Construction

`width: min(38rem, calc(100% - 2rem))` — 532px at this root size, with a 1rem
margin floor on small screens. `max-height: calc(100% - 2rem)` with
`overflow: auto`, so a long scope list scrolls inside the dialog instead of
pushing the buttons off-screen. The border is `control` rather than `rule`: the
dialog is something you operate. The backdrop is `rgb(12 19 34 / 55%)`, a fixed
near-black at 55% — the one colour in the system that is not a token, because
it must read the same over either theme.

## Rules

- One dialog, one action. No tabs, no steps.
- Never clear the form to show an error. The error inset appears above the
  fields and everything typed stays.
- The description states the rule, not the obvious. *Zones govern Troll
  allocation. Existing claims and leases stay allocated.* — not *Add a zone.*
- A destructive dialog names its targets in the scope list. "Are you sure?" is
  not a confirmation; a list of what you are about to lose is.
- Claim, component, shared service, app, lease and stack releases name the
  target in the scope summary and say what the registry removes. The summary
  says that processes listening on the affected ports keep running. A shared
  service lists its dependent projects, and app release requires typing the
  app name.
- Being native buys Escape-to-close, focus trapping and the backdrop for free.
  Do not rebuild it as a positioned div.
