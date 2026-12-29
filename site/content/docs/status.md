---
title: What is built
description: Which parts of Islet work today and which are planned.
---

This page is the one place that says what is real. Anywhere else, a feature without a "planned" label is built and tested.

## Built

| Area | State |
| --- | --- |
| The store | Content-addressed, per volume, files read-only, `store put/path/info/verify/link`. |
| `islet.yaml`, `monorepo.yaml`, `islet.lock` | Parsed in one strict YAML subset, checked with line and column errors by `islet check`. |
| Resolution | Minimal version selection, majors in the import path, workspaces with a shared table and visible exceptions. |
| Updating | `islet update`, comparing public interfaces with `pelago api`. |
| Generators | `islet regen`, with outputs pinned in the lock. |
| Publishing | `islet publish`, `audit` and `search` against a folder or a registry. |
| Sources | An index folder, a registry or a git repository; renamed packages; dependencies for one target only. |
| Dependencies | `islet add`, `remove`, `lock`, `install`, `tree`, with comment-preserving edits to `islet.yaml`. |
| Signing | Ed25519 keys (OS key store or key file), `sign`, `verify`, signer pins, `trust`, signed `rotate`. |
| Registry | A folder of static files with a transparency log, signed tree heads and witness cosignatures. Run with `islet registry ...`, served over HTTP from your machine. Clients check inclusion and consistency proofs. |
| Self update | `islet self update` installs the newest signed release of its channel. |
| C sources | `install` builds a package's `c.sources` into a static library that the compiler links into the program (a shared one if it lists `system` libraries). Needs a compiler that links static libraries. |
| Monorepos | One lock and `deps/`, `run` with a local and shared task cache, `affected`, and a check of every member after `install`. |
| Release control | `registry yank` and `registry revoke`, honoured by clients. |

## Planned

- A public registry. Hosting is undecided; until it exists, packages come from a folder or a registry you run yourself.
- A first tagged release of `islet`. Nightly builds are published (see [Install](./getting-started/install.md)).
