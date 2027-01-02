# Reading Troll's early plans and handoffs

Use these corrections when consulting the original records. Those records
describe earlier releases. The [runbook](../../RUNBOOK.md) and
[command-line guide](command-line.md) apply to current installations.

## Which roles share a view

Read decision D12 in the [founding plan](../plans/2026-11-29-troll-plan.md)
as **Apps and services share one registry. Each view chooses its grouping.**
The `role` field distinguishes an app from a service. The terminal list
separates the two roles. The detailed console groups permanent entries by
project and component, so a service can appear inside an app. A single
unlabelled claim of either role can appear under **Services and single claims**.

## Historical canvas

The [December 5 design snapshot](../design/console-redesign/canvas-2026-12-05/Main.dc.html)
contains illustrative owner names. They identify no real allocation and
grant no permission to edit one. Preserve the captured bytes for comparison.
For new examples, use fictional owner names such as `demo-owner`.

## Integrating and building

The [redesign plan](../plans/2026-12-04-console-redesign-plan.md) describes
a release that already shipped. Its instruction to rebase prepared work
has expired. For new work, identify the branch owner, local and remote tips,
common base and exact commits unique to that branch. Preserve the source
tip. Integrate reviewed changes by merging into the intended target, then
run the repository checks on the result before pushing. Leave conflicting
or unreviewed work on its original branch.

The [console handoff](../handoffs/2026-12-01-console-phase-start.md) gives
an incomplete cleanup inventory. First identify the effective Cargo target
from the original build command, environment and Cargo configuration.
`cargo metadata --no-deps --format-version 1` reports the current default,
which can differ from a previous build's explicit target.
Resolve the directory and inspect its contents directly, including hidden
files, links and mount points. For a target in a checkout, also use
`git ls-files` for tracked paths and `git status --short --ignored --untracked-files=all`
for other changes. Confirm ownership and check open files, working directories,
builds and users of the resulting executable. Leave mixed or uncertain
directories in place. Remove only verified idle, regenerable output, one
explicit directory at a time. Keep evidence and backups where they are.

## Reviewing installation changes

The original phase 5 release gate records earlier installation commands.
Follow the [installation guide](../../README.md#quick-start) for the intended
account and platform. Resolve the executable that would be replaced and the
one the shell and service will actually use. Check configuration and registry
identity, preserve local files and review the
[service destination](json-output.md#setup-service) before running init.
Use the [startup preflight](../../RUNBOOK.md#startup-preflight) before activation.

Carry these checks into every review of a rewritten service procedure.

- Confirm that the loaded unit, drop-ins and effective environment match the
  installation record. Check every requested property against actual
  output. An unknown property can produce no value without a failing exit.
- Get `EnvironmentFile=` directives from the unit and drop-ins shown by
  `systemctl --user cat troll.service`. Do not rely on a filter for an
  unreported property to establish an empty environment.
- Review manager-wide reload effects even for a single generated unit.
  Record read-only checks separately from an
  [isolated lifecycle rehearsal](../../RUNBOOK.md#rehearse-the-user-service-in-isolation).
