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
| Sources | An index folder, a registry or a git repository; renamed packages; dependencies for one target only. |
| Dependencies | `islet add`, `remove`, `lock`, `install`, `tree`, with comment-preserving edits to `islet.yaml`. |
| Signing | Ed25519 keys (OS key store or key file), `sign`, `verify`, signer pins, `trust`, signed `rotate`. |
| Registry | A folder of static files with a transparency log, signed tree heads and witness cosignatures. Run with `islet registry ...`, served over HTTP from your machine. Clients check inclusion and consistency proofs. |
| Release control | `registry yank` and `registry revoke`, honoured by clients. |

## Planned

- Building the C sources listed in `islet.yaml`. The compiler first needs a way to be told where a built library is.
- A public registry. Hosting is undecided; until it exists, packages come from a folder or a registry you run yourself.
- `islet update`, with a compiler-checked comparison of a package's public API between versions.
- `islet regen`, the only way generators run (root project only).
- `islet publish`, `audit` and `search` at the top level. Publishing to a registry folder already works through `islet registry publish`.
- A lookup of yanks and revocations that scales to a very large registry without reading every log entry.
- Prebuilt downloads of `islet`. Build it from source for now (see [Install](./getting-started/install.md)).
