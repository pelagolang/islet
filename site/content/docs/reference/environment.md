---
title: Environment
description: The environment variables Islet reads.
---

| Variable | Meaning |
| --- | --- |
| `ISLET_STORE` | The store folder. Default: `.islet` at the drive root on Windows, `~/.islet` elsewhere. |
| `ISLET_INDEX` | The folder to resolve packages from when `--index` is not given. |
| `ISLET_KEY_BACKEND` | Set to `file` to keep new private keys in a file instead of the operating system's key store. |
| `ISLET_UPDATE_API` | Where `self update` and the install scripts read the release list. Default: the GitHub releases of `pelagolang/islet`. |

In PowerShell, set one for the session with `$env:ISLET_STORE = "D:\islet-store"`.
