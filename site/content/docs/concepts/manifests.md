---
title: Manifests
description: Which file owns which key, and the one YAML subset every Islet file is written in.
---

| File | Owner | Holds |
| --- | --- | --- |
| `islet.yaml` | Islet | A package's identity and dependencies, plus workspace-only and root-only keys. |
| `pelago.yaml` | the Pelago compiler | Build settings. Islet never writes it. |
| `monorepo.yaml` | Islet | A workspace's member list, a shared dependency table and its exceptions. |
| `islet.lock` | Islet | What was resolved. Written by Islet, committed by you. |

**One owner per key.** A setting lives in exactly one file, so the two tools never disagree and neither needs to rewrite the other's file.

## One YAML subset

Every file is YAML in a strict block-style subset: no anchors, no flow collections written to surprise you, no implicit typing traps. The subset is small enough to implement once and read the same everywhere. `islet check <file-or-dir>` reports problems with a line and column.

The JSON Schemas for [`islet.yaml`](https://pelagolang.github.io/schema/islet/1.json) and [`monorepo.yaml`](https://pelagolang.github.io/schema/monorepo/1.json) are published, so editors can validate while you type. See the file references: [`islet.yaml`](../reference/islet-yaml.md) and [`monorepo.yaml`](../reference/monorepo-yaml.md).

## Workspaces

A repository with several packages puts a `monorepo.yaml` at its root. Its `dependencies` table is a shared list of minimum versions. A member writes `from: monorepo` to use the shared entry, so a version is chosen once for the whole workspace. A deliberate split needs a visible `exception` with a stated reason, which shows up in review.
