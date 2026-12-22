---
title: Commands
description: Every islet command, grouped.
---

`<dir>` is a project folder. `[vN]` is an optional major such as `/v2`. Anything not listed here is not built. Planned: `publish`, `audit`, `search` (see [What is built](../status.md)).

## Dependencies

| Command | Effect |
| --- | --- |
| `islet add <dir> <name>[/vN][@<version>] [--from-monorepo] [--index <dir>]` | Add or change a dependency in `<dir>/islet.yaml`. With no version, the newest in `--index`. |
| `islet remove <dir> <name>[/vN]` | Remove a dependency. |
| `islet lock <dir> [--index <dir>] [--check] [--require-signed]` | Resolve and write `islet.lock`, pinning each package's signer. |
| `islet lock <dir> --registry <dir-or-address>` | The same, with packages from a registry, every one checked against its log. |
| `islet update <dir> [<name>[/vN]] [--index <dir>] [--registry <dir-or-address>] [--dry-run] [--breaking]` | Raise requirements to newer releases of the same major whose public interface only grew. |
| `islet regen <dir> [--check] [--force]` | Run the generators of `<dir>/islet.yaml` and pin what they wrote. |
| `islet lock fmt <file>` | Rewrite a lock in canonical form. |
| `islet install <dir> [--index <dir>] [--registry <dir-or-address>] [--target <name>]` | Store and link the locked packages under `deps/` for a target (default: this system), write `deps/map.yaml`. |
| `islet tree <dir>` | Print each member's dependencies from the lock. |
| `islet check <file-or-dir>` | Check `islet.yaml`, `monorepo.yaml` and `islet.lock`, with line numbers. |

## Store

| Command | Effect |
| --- | --- |
| `islet store put <dir>` | Copy a folder into the store; print its hash. |
| `islet store path <hash>` | Print where a tree lives. |
| `islet store info` | Store location, tree count, bytes. |
| `islet store verify [<hash>]` | Recompute one hash, or all. |
| `islet store link <hash> <dest>` | Link a tree at `<dest>`. |
| `islet hash <dir>` | Hash a folder without storing it. |

## Keys and signatures

See [Signing and trust](../concepts/signing.md): `key gen|list|show`, `sign`, `verify`, `trust`, `rotate`.

## Registries

See [Registries](../concepts/registries.md): `registry serve|init|publish|yank|revoke|cosign|add|check`.

## Package source

Packages come from the folder given by `--index` or `ISLET_INDEX`: `<index>/<name>[/vN]/<version>/` holds one package. See [Environment](./environment.md).
