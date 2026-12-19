---
title: Safety model
description: No install scripts, hashes everywhere, and generators confined to the root project.
---

- **No build scripts.** Installing a package runs nothing. A package is source that the compiler reads, so adding a dependency cannot execute code on your machine.
- **Hashes everywhere.** `islet install` checks each tree against the hash in the lock before linking it. `islet store verify` rechecks what is already stored.
- **No dependency on a name.** The lock pins a publisher key, not an account name, and a changed signer is an error you must resolve (see [Signing and trust](./signing.md)).
- **Generators are root-only.** A package may declare generators (for example, a tool that produces a source file from a schema). They run only through `islet regen`, only for the root project, and their output is hashed, stored and shipped with the package. Dependencies' generators never run on your machine. `islet regen` itself is [planned](../status.md).
- **C inputs are declared, not scripted.** A package that binds C lists its sources and system libraries in `islet.yaml`; the tool resolves them. No script decides.
- **Static registries.** A registry is plain files and a log, so a mirror or CDN can serve it and the client still verifies every release.
