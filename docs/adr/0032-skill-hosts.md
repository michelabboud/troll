# 0032. Shared and runtime-specific skills

## Context

Several clients discover the same user file installed by [0028](0028-local-skill-installation.md).
Other clients use a private home, a workspace or a remote runtime.

## Decision

Keep the existing Codex marker for the shared agents file. Manage it once per
command and report each selected client. Give private locations their own
identity. For runtimes without a stable user folder, require a named target
and explicit absolute skills directory. Keep file protection and offline use.

## Alternatives rejected

Installing separate copies for every alias invites conflicting versions.
Guessing a workspace or starting clients could modify unrelated projects.

## Consequences

A shared installation can be visible to other clients. Detection only checks
launcher names. An operator must verify discovery in the intended runtime.

## Status

Accepted 2026-12-30.
