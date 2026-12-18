---
title: monorepo.yaml
description: A workspace's members, shared dependency table and visible exceptions.
---

The schema is published at <https://pelagolang.github.io/schema/monorepo/1.json>.

```yaml
format: 1

workspace:
  members:
    - libs/core
    - apps/*
  exclude:
    - apps/scratch

dependencies:
  json: 1.5.0
  units: 0.2.4

exception:
  - package: json
    version: 1.2.0
    members:
      - apps/legacy
    reason: legacy still needs the old decoder
```

| Key | Meaning |
| --- | --- |
| `workspace.members` | Directories or globs of member packages. Each holds an `islet.yaml`. |
| `workspace.exclude` | Paths to leave out. |
| `dependencies` | The shared table: minimum versions that members take with `from: monorepo`. The workspace resolves one version per package and major. |
| `exception` | A deliberate split from one version per package and major: `package`, the exact `version` those `members` keep, and a `reason` of at most 200 characters, shown in review. |
| `cache.remote` | A shared cache location (a URI). Entries are content-addressed and signed. |

`islet check` finds the `monorepo.yaml` above a member and reports an error when `from: monorepo` has none to read.
