---
title: Install
description: Download a release, or build Islet from source.
---

Tagged releases on [GitHub](https://github.com/pelagolang/islet/releases) carry binaries for Linux, Windows and macOS on x86-64 and ARM64, with a `SHA256SUMS` file. Unpack the archive and put `islet` on your `PATH`. The Windows binaries are not Authenticode-signed. **No version has been tagged yet**, so until the first one, build from source.

## Build from source

Islet is a Rust program with two small dependencies (`ed25519-dalek` for signatures and `getrandom`), so you need a Rust toolchain.

```sh
git clone https://github.com/pelagolang/islet
cd islet
cargo install --path .
islet
```

Running `islet` with no arguments prints the usage text. PowerShell works the same way: run the same commands in a PowerShell window.

## Where things live

| Thing | Location |
| --- | --- |
| The store | `~/.islet` on Linux and macOS, `.islet` at the drive root on Windows. Set `ISLET_STORE` to use another folder. |
| Packages to resolve from | The folder named by `--index <dir>` or `ISLET_INDEX`, or a registry (`--registry`). |
| Signing keys | The operating system's key store. `ISLET_KEY_BACKEND=file` keeps new private keys in a file instead. |

The store is **one per volume**, because Islet links packages into projects instead of copying them, and a link cannot cross volumes. A project on a second drive uses that drive's store.

## Check it works

```sh
islet store info
```

prints where the store is, how many trees it holds and how many bytes. A fresh store reports zero trees.
