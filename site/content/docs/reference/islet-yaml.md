---
title: islet.yaml
description: A package's identity, dependencies, generators and C inputs.
---

The schema is published at <https://pelagolang.github.io/schema/islet/1.json>. `format` and `package` are required; everything else is optional.

```yaml
format: 1

package:
  name: demo
  version: 0.1.0
  license: MIT OR Apache-2.0
  description: A short line, at most 200 characters.
  authors:
    - Ada Example
  repository: https://example.com/demo
  publisher: "key:<64 hex digits>"

dependencies:
  json: 1.2.0
  json/v2:
    version: 2.0.1
  units:
    from: monorepo
```

## `package`

| Key | Meaning |
| --- | --- |
| `name` | Lowercase letters, digits and hyphens, starting with a letter, at most 64 characters. |
| `version` | Semantic version, `MAJOR.MINOR.PATCH` with an optional `-pre` part. |
| `license` | An SPDX expression, such as `MIT OR Apache-2.0`. |
| `description`, `authors`, `repository` | Descriptive. |
| `publisher` | The key that signs this package's releases. The first release fixes it; a later release naming another key must be reached by a signed rotation. |
| `publish` | `false` keeps the package out of the index. Default `true`. |

## `dependencies`

A key is a package name with an optional major path (`json`, `json/v2`). The value is a minimum version, or a mapping:

| Key | Meaning |
| --- | --- |
| `version` | The minimum version, resolved by [minimal version selection](../concepts/resolution.md). |
| `from: monorepo` | Take the version from the workspace's shared table. See [`monorepo.yaml`](./monorepo-yaml.md). |
| `package` | The real package name, when the key is a local alias. |
| `target` | Only fetch and build for this target name. |
| `git` | A private or unpublished source. Hashed on fetch. |

## `generate` (root project only)

Generators run only through `islet regen`, which is [planned](../status.md), and never for a dependency. Each has `tool`, optional `args`, and non-empty `inputs` and `outputs`.

## `c`

C inputs for bindings, resolved by the tool and never by a script: `sources` (files) and `system` (system libraries).
