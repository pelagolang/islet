---
title: Quick start
description: Make a project, add a dependency, lock it and install it, using a local folder of packages.
---

This walks through the whole loop with a folder as the package source, since there is no public registry yet. Every command here is built.

## 1. A folder of packages

An index folder holds one package per `<name>/<version>/` (and `<name>/vN/<version>/` for a later major). Each package folder has its own `islet.yaml`:

```text
index/
  json/
    1.5.0/
      islet.yaml
      json.pel
```

with `index/json/1.5.0/islet.yaml`:

```yaml
format: 1

package:
  name: json
  version: 1.5.0
```

## 2. A project

```yaml
# app/islet.yaml
format: 1

package:
  name: app
  version: 0.1.0
  license: MIT OR Apache-2.0
```

Add a dependency. With no version, Islet picks the newest in the index:

```sh
islet add app json --index index
```

This edits `app/islet.yaml` in place and keeps your comments and order.

## 3. Lock and install

```sh
islet lock app --index index
islet install app --index index
```

`islet lock` resolves the project and writes `app/islet.lock`. Commit that file. `islet install` puts every locked package into the store, links it under `app/deps/` as `deps/json@1.5.0`, and writes `deps/map.yaml` for the compiler.

Then build as usual:

```sh
pelago build app
```

## 4. Look around

```sh
islet tree app          # each member's dependencies from the lock
islet check app         # validate the manifests and the lock, with line numbers
islet store verify      # recompute the hash of everything in the store
```

`deps/` is only a cache of the lock. It has its own `.gitignore`, and deleting it loses nothing: `islet install` rebuilds it.

If `deps/` no longer matches `islet.lock`, the compiler refuses to build and tells you to run `islet install`.

## Signing a package

```sh
islet key gen                      # prints the key id
islet sign index/json/1.5.0 --key <id>
islet lock app --index index --require-signed
```

With `--require-signed`, locking fails on any package nobody signed. The first signer Islet sees for a package is recorded in the lock. See [Signing and trust](../concepts/signing.md).
