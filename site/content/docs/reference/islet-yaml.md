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
| `package` | The real package name, when the key is a local alias. You then import it by the key. |
| `target` | Only fetch and build for this target name. `islet install --target <name>` picks the target; the default is the system you are on (`linux`, `windows`, `macos`). |
| `git` | A repository to take the package from, instead of an index. See below. |

```yaml
dependencies:
  fast-json:
    package: json
    version: 1.0.0
  tool:
    version: 0.3.0
    git: "https://example.com/tool.git"
  epoll:
    version: 1.0.0
    target: linux
```

## Git sources

The version names a tag: `v0.3.0`, or `0.3.0`. The repository's root holds the package's `islet.yaml`. `islet` runs your system's `git` (over `https`, `ssh`, `git` or `file`), and `islet.lock` records the hash of the files, so a tag that is moved later makes `islet install` fail. Submodules are not fetched. Git packages are not signed, and a package published to a registry cannot depend on one. A package name comes from one place in a workspace: either an index or one repository.

## `generate` (root project only)

Generators run only through `islet regen`, and never for a dependency: a package ships the files its generators wrote. Each has `tool`, optional `args`, and non-empty `inputs` and `outputs` (paths inside the project).

```yaml
generate:
  table:
    tool: tools/table.pel
    inputs:
      - table.def
    outputs:
      - src/table.pel
```

A `tool` ending in `.pel` runs with `pelago run`; one containing `/` is a program in the project; a bare name is found on `PATH`. `islet.lock` pins a hash of the tool, arguments, inputs and outputs, and the store keeps the outputs, so unchanged inputs are not generated twice. A tool from `PATH` is known by name only, so use `--force` after upgrading it. `islet regen --check` runs nothing and fails if an input or output has changed, which is the form for CI.

## `c`

C inputs for bindings: `sources` (files) and `system` (system libraries). `islet check` reads them, but **building them is [planned](../status.md)**. A system library can be used today by naming it in the source with `@link("name")`.
