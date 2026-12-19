---
title: Signing and trust
description: Ed25519 signatures over a package's tree hash, signer pins in the lock, and signed key rotation.
---

Islet never trusts a name. A package's publisher is a **key**, and the lock remembers which one.

## What is signed

A signature covers a short canonical statement, never an archive:

```text
islet-sign-v1
package: json/v2
version: 2.0.1
tree: <64 hex, the tree hash>
```

The first line keeps this use of a key apart from every other. The tree hash already pins every file, length and path, so the statement pins the whole package.

Keys are Ed25519. A key's identity is `key:` followed by the BLAKE3 hash of its public key, so there is no name registry to trust or squat on. Private keys live in the operating system's key store, with a key file as the fallback (`ISLET_KEY_BACKEND=file`).

## The pin

1. **First use pins.** A package signed by exactly one valid key is pinned to it in `islet.lock`. Islet shows the key id so you can compare it with the one the publisher announced.
2. **A different signer is an error.** A release signed by another key is refused until `islet trust` records the new key, and the lock diff shows that change in review. A hijacked account does not hold the old key.
3. **Rotation is signed by the old key.** A statement from the pinned key naming a new key is followed without a prompt, through any chain of them. The new key co-signs it too.
4. **Offline is the normal case.** Only signature files and the lock are needed, never a network.

A signature file that does not parse, names another package or tree, or does not verify is ignored, never trusted.

## Commands

| Command | Effect |
| --- | --- |
| `islet key gen`, `key list`, `key show <id>` | Make and inspect signing keys. |
| `islet sign <dir> --key <id> [--out <file>]` | Sign a package folder. Kept in the store's `sigs/` unless `--out`. |
| `islet verify <dir> [--sig <file>] [--signer <id>]` | Check the signatures for a package folder. |
| `islet trust <dir> <name>[/vN] <key id>` | Pin a package to another signer by hand. Run `islet lock` after. |
| `islet rotate <name>[/vN] --old <id> --new <id> [--out <file>]` | The old key signs that the new key now publishes the package. |
| `islet rotate --cosign <file> --key <id>` | Add the new key's co-signature. A rotation without it is not followed. |
| `islet lock <dir> --require-signed` | Fail on a package nobody signed. |
