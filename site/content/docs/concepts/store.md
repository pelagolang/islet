---
title: The store
description: One content-addressed copy of every package version, per volume, linked into projects.
---

Every package version Islet has ever installed lives once in the **store**, in a folder named by its hash. Projects do not copy packages; they link to the store. Ten projects using `json 1.5.0` share one copy on disk, in the style of pnpm.

## Layout

```text
store/<64 hex>/   one folder per stored tree, files read-only
tmp/              staging area; a tree is built here and renamed into place
```

A tree is staged in `tmp/` and renamed into place, so a crash never leaves a half-written package under a real name.

## The address

A tree's address is the BLAKE3 hash of its manifest: one line per regular file, sorted by path, written `<file hash> <length> <path>`, with `/` as the separator on every platform.

- Empty folders, timestamps and permission bits are not part of the address.
- Text files are hashed with line endings normalised to LF, so one package has one hash on every system.
- Symlinks inside a package are refused.

Because the address covers every file, its length and its path, the hash is also what gets signed (see [Signing and trust](./signing.md)). There is no archive format to attack: what is signed is what is stored and what the compiler reads.

## Commands

| Command | Effect |
| --- | --- |
| `islet store put <dir>` | Copy a folder into the store and print its hash. |
| `islet store path <hash>` | Print where a stored tree lives. |
| `islet store info` | Where the store is, how many trees, how many bytes. |
| `islet store verify [<hash>]` | Recompute the hash of one tree, or of every tree. |
| `islet store link <hash> <dest>` | Link a stored tree at `<dest>`: a symlink, or a junction on Windows. |
| `islet hash <dir>` | Print a folder's hash without storing it. |

## One store per volume

The store is `.islet` at the drive root on Windows and `~/.islet` elsewhere, or the folder named by `ISLET_STORE`. A link cannot cross volumes, so each volume has its own store.
