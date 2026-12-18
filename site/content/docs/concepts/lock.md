---
title: The lock file
description: islet.lock records what was resolved, in one canonical form, so a diff shows only real changes.
---

`islet.lock` is the committed record of a resolution. It is written by `islet lock` and is never edited by hand. The same resolution always produces the same bytes, so a diff shows only real changes.

```yaml
# islet.lock: written by islet, do not edit.
format: 1

catalog:                      # what the shared table of monorepo.yaml resolved to
  json: 1.5.0

members:                      # what each member resolved to
  libs/core:
    json:
      version: 1.5.0
      from: monorepo
    units: 0.2.4

packages:                     # every package in the closure
  json@1.5.0:
    hash: "<64 hex digits: the store address of the package's source>"
    signer: "key:<64 hex digits>"
  json/v2@2.0.1:
    hash: "<64 hex digits>"
    needs:
      - units@0.2.4
```

A section is left out when it is empty, and everything is sorted. The `hash` is the package's [store address](./store.md); the `signer` is the pinned publisher key (see [Signing and trust](./signing.md)).

## Commands

| Command | Effect |
| --- | --- |
| `islet lock <dir>` | Resolve and write the lock. |
| `islet lock <dir> --check` | Fail if the lock on disk is not what resolving gives. Use it in CI. |
| `islet lock fmt <file>` | Rewrite a lock in its canonical form. |
| `islet install <dir>` | Store and link everything locked, checking each tree against its hash. |

Reviewing a lock diff is the point: a changed hash or a changed signer is exactly what a reviewer should look at.
