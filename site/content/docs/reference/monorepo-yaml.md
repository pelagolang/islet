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
| `cache.remote` | A shared task cache: a `file://`, `http://` or `https://` address. See [Tasks](#tasks). |

`islet check` finds the `monorepo.yaml` above a member and reports an error when `from: monorepo` has none to read.

## Tasks

`islet run check|test|build <dir> [<member>...]` runs the compiler for every member and skips what is already known to pass. `test` covers members with a `tests/` folder, and `build` members with a `fn main`, whose programs are put in `.islet/out/`. Only successes are kept. `--force` runs everything again. `check` hands every member that needs it to the compiler at once, so what they share is read once. When a member's tests run again, a test that passed is skipped if the code it reaches, and the files beside it that are not code, are unchanged. The compiler is `pelago`, or the one named by `PELAGO`.

| Task | Runs again when |
| --- | --- |
| `check` | The member's own files change, or the public interface of a member it uses changes. |
| `test`, `build` | The files of the member, or of any member it uses, change. |

A member's files include those in hidden folders, since a program may embed them. The folders of version control, editors and Islet (`.git`, `.hg`, `.svn`, `.jj`, `.islet`, `.idea`, `.vscode`, `.zed`) do not count.

Both also run again when the locked packages, the root `pelago.yaml`, the compiler or the system change. So changing only a function body does not check the dependents again.

`islet affected <dir> --base <git revision>` prints `check <member>` and `test <member>` for what a change since that revision can affect.

`islet install` in a workspace ends by checking every member against the versions it installed, and fails naming those that do not build. Lower the shared version or add an `exception`. `--no-check` skips this.

### Shared cache

With `cache.remote` set, results are also looked up there. An entry is used only if a key you trust signed it: list key ids in `ISLET_CACHE_TRUST`, separated by commas. To fill a `file://` cache, set `ISLET_CACHE_KEY` to the id of a key on this machine (see `islet key gen`). Web addresses are read only.
