---
title: islet.lock
description: The format of the lock file.
---

See [The lock file](../concepts/lock.md) for what it is for. The format, version 1:

| Section | Holds |
| --- | --- |
| `format` | Always `1`. |
| `catalog` | What the shared table of `monorepo.yaml` resolved to, as `name: version`. |
| `members` | For each member path, each dependency key and what it resolved to. An entry has `version`, `package`, `from`, `target` and `exception` in that order, or just `path` for a local member. |
| `generated` | For each generator, the `key` of what it was made from and the hash of each output. Written by `islet regen`. |
| `packages` | Every package in the closure, keyed `name@version` (a second major is `json/v2@2.0.1`), with `hash`, an optional `signer` and `git` address, and `needs`. Under `as` are the names a package imports some of its `needs` by, and under `only` the targets some of them are for. |

Everything is sorted: catalog and dependency keys, members by path, packages by name and version, `needs` as text. Use `islet lock fmt <file>` to rewrite a lock into this form, and `islet check` to validate one.

`deps/map.yaml`, written by `islet install`, is a different file: the compiler reads it to find source, and it is not committed.
