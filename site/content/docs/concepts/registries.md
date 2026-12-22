---
title: Registries
description: A registry is a folder of static files with an append-only transparency log that clients check.
---

A registry is a **folder of static files**, the same files a CDN would serve. You can run one on your machine today; a public one does not exist yet (see [What is built](../status.md)).

```text
registry.yaml                 format: 2, origin: <log name>
head.yaml                     the signed tree head (log signature, witness cosignatures)
tile/<level>/<n>              hash tiles
tile/entries/<n>              entry tiles: release entries
revocations/tile/...          a second log of the same shape: yank and revoke entries only
lookup/<key>/<version>        where the release entry is in the log
pkg/<key>/<version>/          the package files
pkg/<key>/<version>.sigs/     the publisher's signature
```

## Trust

The client trusts nothing in the folder. What it trusts is on its own machine, in the store: the log's key id, the witnesses' key ids and how many must cosign (`islet registry add`). From that it checks the signed head, checks that the log has **only grown** since the head it saw last, and, for every locked package, checks that the log holds exactly this release (tree hash and signer) with an inclusion proof that leads to the head's root.

It also refuses a yanked release, a revoked key, two releases of one version, and a pin that disagrees with the log.

## Commands

| Command | Effect |
| --- | --- |
| `islet registry init <dir> --origin <name> --log-key <id>` | Make an empty registry whose log is signed by that key. |
| `islet registry publish <dir> <package-dir> --key <id> --log-key <id>` | Copy a package in, sign it, add a release entry. |
| `islet registry yank <dir> <name>[/vN]@<version> --key <id> --log-key <id>` | Withdraw a release. A new log entry; nothing is deleted. |
| `islet registry revoke <dir> <key id> --log-key <id>` | Record that a key is compromised. A key holder can ask for their own key to be revoked. |
| `islet registry cosign <dir> --key <id> --log-key <id>` | A witness checks the log only grew, then cosigns the head. |
| `islet registry add <dir> --log-key <id> [--witness <id>]... [--need <n>]` | Trust this registry on this machine. |
| `islet registry check <dir>` | Check the head and log as a client would. |
| `islet registry serve <dir> [--port <n>]` | Serve the folder read-only over `http://127.0.0.1`. |
| `islet lock <dir> --registry <dir-or-address>` | Lock against a registry, checking every proof. |
| `islet install <dir> --registry <dir-or-address>` | Fetch and install the locked packages. |

## Audits

Releases are in one log and yanks and revocations in another. The signed head covers both, so a registry cannot show one without the other.

What a client reads depends on whether you require witnesses:

- **With witnesses** (`--need 1` or more), an audit reads the yank and revoke log, plus a proof for each package your lock uses. Its cost follows what was withdrawn, not what was published. That no version was released twice is checked by the witnesses: `registry cosign` reads both logs and refuses to sign if one was.
- **Without witnesses**, nobody else checks that, so the client reads both logs itself.

The first audit reads every entry it needs. Later audits fetch only entries added since, continuing from a summary saved in the store. `islet update`, `islet search` and `islet registry check` need the list of releases, so they read both logs.

A registry made before the second log (`format: 1`) is refused with a message. Make it again with `islet registry init` and publish its packages again.
