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

C code the package needs: `sources` (files inside the package) and `system` (libraries to link them with).

```yaml
c:
  sources:
    - fast.c
  system:
    - m
```

`islet install` builds the sources of each package into one static library in `deps/lib`, named after the package (`json/v2` becomes `json-v2`). The package's code declares `@link("json-v2")`, and you build the program with `--lib-path=deps/lib`. The compiler links the library into the program, so the program is one file.

A package that lists `system` libraries is built as a shared library instead, which must stay beside the program. The compiler cannot yet link C that uses thread-local storage or constructors: set `ISLET_C_SHARED=1` when installing to build shared libraries for every package. The static build needs `ar` as well as the C compiler (set `AR` to choose another).

The compiler is `CC`, or `cc` (`gcc` on Windows). `islet` chooses the arguments, so a package cannot add flags or run a script. The library is built only for the machine you are on, not for another `--target`. On Windows with a compiler that does not export every function, mark yours `__declspec(dllexport)`.
