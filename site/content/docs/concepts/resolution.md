---
title: Versions and resolution
description: Minimal version selection and majors in the import path.
---

## Minimal version selection

Every requirement in a manifest names a **minimum** version. The version Islet selects for a package is the highest minimum that anyone in the graph asks for, and never a newer release that nobody asked for.

The result depends only on the manifests, never on what happens to be published today. So the lock is reproducible without a solver, and adding a release to a registry cannot change anyone's build. This idea is taken from Go modules.

## Majors in the import path

A package key is its name plus an optional major path: `json` covers majors 0 and 1, and `json/v2` is the second major. Different keys are different packages and **coexist** in one build. In Pelago code a second major is a module below the first:

```pelago
import json.decode        /// major 1 of json
import json.v2.decode     /// major 2 of json
```

Each key has exactly one selected version per workspace, unless an `exception` in `monorepo.yaml` lets a member differ.

## Where packages come from

Resolution reads packages through an index. Today an index is a folder (`--index <dir>` or `ISLET_INDEX`) holding `<name>[/vN]/<version>/`, or a [registry](./registries.md) given with `--registry`.

## Updating

`islet update` looks for a newer release of the same major and asks the compiler for the public interface of both (`pelago api`). If every declaration of the old release is still there unchanged, the requirement is raised. If not, the update is held back and the differences are shown; `--breaking` takes it anyway. The comparison is of declarations as text, so it can report a change that would not break you. In a workspace it raises the shared table of `monorepo.yaml`. Set `PELAGO` if `pelago` is not on `PATH`.
